use crate::{config::Binding, dsp::Controls};
use std::{
    sync::{
        atomic::{AtomicU32, Ordering::Relaxed},
        mpsc::{self, Receiver},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

pub fn default_talk() -> Binding {
    #[cfg(windows)]
    let code = 120;
    #[cfg(target_os = "macos")]
    let code = 101;
    #[cfg(target_os = "linux")]
    let code = 75;
    Binding {
        code,
        label: "F9".into(),
    }
}

const NONE: u32 = 999;
const RECORD: u32 = 1000;
const STOP: u32 = 1001;
const BACK: u32 = 256;
const FORWARD: u32 = 257;
pub struct Hotkeys {
    talk: Arc<AtomicU32>,
    toggle: Arc<AtomicU32>,
    delay: Arc<AtomicU32>,
    pub events: Receiver<Result<Binding, String>>,
}
impl Hotkeys {
    pub fn new(controls: Arc<Controls>) -> Self {
        let talk = Arc::new(AtomicU32::new(NONE));
        let toggle = Arc::new(AtomicU32::new(NONE));
        let delay = Arc::new(AtomicU32::new(0));
        let (tx, events) = mpsc::channel();
        let keys = Self {
            talk: talk.clone(),
            toggle: toggle.clone(),
            delay: delay.clone(),
            events,
        };
        thread::spawn(move || {
            let mut last_down = false;
            let mut release = Instant::now();
            let mut ready = false;
            let keyboard = platform::Keyboard::new();
            while talk.load(Relaxed) != STOP {
                let key = talk.load(Relaxed);
                let mute = toggle.load(Relaxed);
                if key == RECORD {
                    let recorded = match keyboard.record() {
                        Ok(None) => {
                            ready = true;
                            None
                        }
                        Ok(Some(binding)) if ready => Some(Ok(binding)),
                        Err(e) => Some(Err(e)),
                        _ => None,
                    };
                    if let Some(result) = recorded {
                        if talk
                            .compare_exchange(RECORD, NONE, Relaxed, Relaxed)
                            .is_ok()
                        {
                            let _ = tx.send(result);
                        }
                    }
                    controls.held.store(false, Relaxed);
                    release = Instant::now();
                    last_down = true;
                } else {
                    ready = false;
                    let down = mute < NONE && keyboard.pressed(mute);
                    if down && !last_down && controls.joined.load(Relaxed) {
                        controls.muted.fetch_xor(true, Relaxed);
                    }
                    last_down = down;
                    let pressed = key < NONE && keyboard.pressed(key);
                    if pressed {
                        release = Instant::now()
                            + Duration::from_millis(delay.load(Relaxed).min(500) as u64);
                    }
                    controls
                        .held
                        .store(pressed || Instant::now() < release, Relaxed);
                }
                thread::sleep(Duration::from_millis(8));
            }
        });
        keys
    }
    pub fn configure(&self, talk: Option<&Binding>, mute: Option<&Binding>, delay: u32) {
        self.delay.store(delay, Relaxed);
        self.toggle.store(mute.map_or(NONE, |k| k.code), Relaxed);
        self.talk.store(talk.map_or(NONE, |k| k.code), Relaxed);
    }
    pub fn record(&self) {
        self.talk.store(RECORD, Relaxed);
    }
}
impl Drop for Hotkeys {
    fn drop(&mut self) {
        self.talk.store(STOP, Relaxed);
    }
}

fn binding(code: u32) -> Binding {
    let label = match code {
        BACK => "Mouse4".into(),
        FORWARD => "Mouse5".into(),
        _ => platform::label(code),
    };
    Binding { code, label }
}
#[cfg(windows)]
mod platform {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, GetKeyNameTextW, MapVirtualKeyW,
    };
    pub struct Keyboard;
    impl Keyboard {
        pub fn new() -> Self {
            Self
        }
        pub fn pressed(&self, code: u32) -> bool {
            let vk = match code {
                BACK => 5,
                FORWARD => 6,
                _ => code,
            };
            unsafe { GetAsyncKeyState(vk as i32) < 0 }
        }
        pub fn record(&self) -> Result<Option<Binding>, String> {
            Ok([BACK, FORWARD]
                .into_iter()
                .chain(8..=254)
                .find(|&v| !matches!(v, 16..=18) && self.pressed(v))
                .map(binding))
        }
    }
    pub fn label(code: u32) -> String {
        let mut buf = [0u16; 80];
        let n = unsafe {
            GetKeyNameTextW((MapVirtualKeyW(code, 0) << 16) as i32, buf.as_mut_ptr(), 80)
        };
        if n > 0 {
            String::from_utf16_lossy(&buf[..n as usize])
        } else {
            format!("Key {code}")
        }
    }
}
#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
        fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
        fn CGPreflightListenEventAccess() -> bool;
        fn CGRequestListenEventAccess() -> bool;
    }
    pub struct Keyboard;
    impl Keyboard {
        pub fn new() -> Self {
            Self
        }
        pub fn pressed(&self, code: u32) -> bool {
            unsafe {
                match code {
                    BACK | FORWARD => CGEventSourceButtonState(0, code - BACK + 3),
                    _ => CGEventSourceKeyState(0, code as u16),
                }
            }
        }
        pub fn record(&self) -> Result<Option<Binding>, String> {
            if !unsafe { CGPreflightListenEventAccess() || CGRequestListenEventAccess() } {
                return Err(
                    "Allow VoiceLink in System Settings → Privacy & Security → Input Monitoring."
                        .into(),
                );
            }
            Ok([BACK, FORWARD]
                .into_iter()
                .chain(0..128)
                .find(|&v| self.pressed(v))
                .map(binding))
        }
    }
    pub fn label(code: u32) -> String {
        let names = [
            "A", "S", "D", "F", "H", "G", "Z", "X", "C", "V", "§", "B", "Q", "W", "E", "R", "Y",
            "T", "1", "2", "3", "4", "6", "5", "=", "9", "7", "-", "8", "0", "]", "O", "U", "[",
            "I", "P", "Return", "L", "J", "'", "K", ";", "\\", ",", "/", "N", "M", ".", "Tab",
            "Space", "`", "Delete",
        ];
        if let Some(name) = names.get(code as usize) {
            return (*name).into();
        }
        match code {
            53 => "Escape",
            54 => "Right Cmd",
            55 => "Left Cmd",
            56 => "Left Shift",
            57 => "Caps Lock",
            58 => "Left Alt",
            59 => "Left Ctrl",
            60 => "Right Shift",
            61 => "Right Alt",
            62 => "Right Ctrl",
            101 => "F9",
            _ => return format!("Key {code}"),
        }
        .into()
    }
}
#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use x11rb::{
        connection::Connection,
        protocol::{xinput::ConnectionExt as _, xproto::ConnectionExt as _},
        rust_connection::RustConnection,
    };
    pub struct Keyboard(Option<(RustConnection, usize)>);
    impl Keyboard {
        pub fn new() -> Self {
            let connection = x11rb::connect(None).ok();
            if let Some((display, _)) = &connection {
                let _ = display
                    .xinput_xi_query_version(2, 0)
                    .ok()
                    .and_then(|cookie| cookie.reply().ok());
            }
            Self(connection)
        }
        fn state(&self) -> Option<([u8; 32], u32)> {
            let (display, screen) = self.0.as_ref()?;
            let keys = display.query_keymap().ok()?.reply().ok()?.keys;
            let root = display.setup().roots.get(*screen)?.root;
            let buttons = display
                .xinput_xi_query_pointer(root, 2u16)
                .ok()
                .and_then(|c| c.reply().ok())
                .and_then(|r| r.buttons.first().copied())
                .unwrap_or_default();
            Some((keys, buttons))
        }
        pub fn pressed(&self, code: u32) -> bool {
            self.state()
                .is_some_and(|(keys, buttons)| down(&keys, buttons, code))
        }
        pub fn record(&self) -> Result<Option<Binding>, String> {
            if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                return Err(
                    "Use an Xorg session for system-wide keyboard and mouse shortcuts.".into(),
                );
            }
            let (keys, buttons) = self.state().ok_or("Cannot query X11 shortcuts")?;
            Ok((8..=FORWARD)
                .find(|&code| down(&keys, buttons, code))
                .map(binding))
        }
    }
    fn down(keys: &[u8; 32], buttons: u32, code: u32) -> bool {
        match code {
            BACK => buttons & 256 != 0,
            FORWARD => buttons & 512 != 0,
            0..=255 => keys[code as usize / 8] & (1 << (code % 8)) != 0,
            _ => false,
        }
    }
    pub fn label(code: u32) -> String {
        match code {
            55 => "V",
            64 => "Left Alt",
            65 => "Space",
            66 => "Caps Lock",
            75 => "F9",
            _ => return format!("Key {code}"),
        }
        .into()
    }
}
