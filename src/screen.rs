//! Opt-in screen sharing inside an encrypted P2P call (view only, no remote control).
//! Frames are JPEG images split into chunks; a lost chunk drops that frame.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CHUNK: usize = 1100;
const MAX_CHUNKS: usize = 400; // 440 KB per frame
const HEADER: usize = 8; // frame id u32 | index u16 | count u16

#[derive(Default)]
struct Assembler {
    id: u32,
    parts: Vec<Vec<u8>>,
    have: usize,
    done: u32,
}

impl Assembler {
    fn push(&mut self, p: &[u8]) -> Option<(u32, Vec<u8>)> {
        if p.len() <= HEADER || p.len() > HEADER + CHUNK {
            return None;
        }
        let id = u32::from_le_bytes(p[0..4].try_into().ok()?);
        let index = u16::from_le_bytes(p[4..6].try_into().ok()?) as usize;
        let count = u16::from_le_bytes(p[6..8].try_into().ok()?) as usize;
        if count == 0 || count > MAX_CHUNKS || index >= count || id <= self.done || id < self.id {
            return None;
        }
        if id != self.id || self.parts.len() != count {
            self.id = id;
            self.parts = vec![Vec::new(); count];
            self.have = 0;
        }
        if self.parts[index].is_empty() {
            self.parts[index] = p[HEADER..].to_vec();
            self.have += 1;
        }
        if self.have < count {
            return None;
        }
        self.done = id;
        self.have = 0;
        Some((id, std::mem::take(&mut self.parts).concat()))
    }
}

pub fn split(id: u32, frame: &[u8]) -> Vec<Vec<u8>> {
    let count = frame.len().div_ceil(CHUNK);
    if count == 0 || count > MAX_CHUNKS {
        return Vec::new();
    }
    frame
        .chunks(CHUNK)
        .enumerate()
        .map(|(i, c)| {
            [
                &id.to_le_bytes()[..],
                &(i as u16).to_le_bytes(),
                &(count as u16).to_le_bytes(),
                c,
            ]
            .concat()
        })
        .collect()
}

#[derive(Default)]
pub struct ScreenShare {
    sharing: AtomicBool,
    in_call: AtomicBool,
    generation: AtomicU64,
    outgoing: Mutex<Option<Vec<u8>>>,
    incoming: Mutex<Option<(u32, Vec<u8>, Instant)>>,
    assembler: Mutex<Assembler>,
    error: Mutex<Option<String>>,
}

impl ScreenShare {
    /// Called when a call starts and ends. Sharing never resumes on its own.
    pub fn set_in_call(&self, on: bool) {
        self.in_call.store(on, Ordering::SeqCst);
        self.sharing.store(false, Ordering::SeqCst);
        *self.outgoing.lock().unwrap() = None;
        *self.incoming.lock().unwrap() = None;
        *self.assembler.lock().unwrap() = Assembler::default();
        *self.error.lock().unwrap() = None;
    }

    pub fn is_sharing(&self) -> bool {
        self.sharing.load(Ordering::SeqCst)
    }

    pub fn take_outgoing(&self) -> Option<Vec<u8>> {
        self.outgoing
            .lock()
            .unwrap()
            .take()
            .filter(|_| self.is_sharing())
    }

    /// Feed one authenticated, decrypted chunk from the peer.
    pub fn receive(&self, chunk: &[u8]) {
        if let Some((id, frame)) = self.assembler.lock().unwrap().push(chunk) {
            *self.incoming.lock().unwrap() = Some((id, frame, Instant::now()));
        }
    }

    fn start(self: &Arc<Self>) {
        *self.error.lock().unwrap() = None;
        if self.sharing.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = Arc::clone(self);
        // Ensures a quick stop and restart never leaves two capture threads running.
        let mine = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            while me.is_sharing() && me.generation.load(Ordering::SeqCst) == mine {
                let began = Instant::now();
                match capture_jpeg() {
                    Ok(frame) => *me.outgoing.lock().unwrap() = Some(frame),
                    Err(e) => {
                        me.sharing.store(false, Ordering::SeqCst);
                        *me.error.lock().unwrap() = Some(e);
                    }
                }
                std::thread::sleep(Duration::from_millis(200).saturating_sub(began.elapsed()));
            }
        });
    }
}

#[cfg(windows)]
fn capture_jpeg() -> Result<Vec<u8>, String> {
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

    // SAFETY: every GDI handle is checked and released; `bgra` holds exactly w*h 32-bit pixels.
    let (bgra, w, h) = unsafe {
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        if sw <= 0 || sh <= 0 {
            return Err("No screen found.".into());
        }
        let w = sw.min(1280);
        let h = (sh as i64 * w as i64 / sw as i64).max(1) as i32;
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return Err("Cannot read the screen.".into());
        }
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let mut bgra = vec![0u8; w as usize * h as usize * 4];
        let mut ok = !mem.is_null() && !bmp.is_null();
        if ok {
            let old = SelectObject(mem, bmp);
            SetStretchBltMode(mem, HALFTONE);
            ok = StretchBlt(mem, 0, 0, w, h, screen, 0, 0, sw, sh, SRCCOPY) != 0;
            SelectObject(mem, old);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h; // top-down rows
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            ok = ok
                && GetDIBits(
                    mem,
                    bmp,
                    0,
                    h as u32,
                    bgra.as_mut_ptr().cast(),
                    &mut info,
                    DIB_RGB_COLORS,
                ) == h;
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        if !mem.is_null() {
            DeleteDC(mem);
        }
        ReleaseDC(std::ptr::null_mut(), screen);
        if !ok {
            return Err("Screen capture failed.".into());
        }
        (bgra, w as u32, h as u32)
    };
    let rgb: Vec<u8> = bgra
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 50)
        .encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(not(windows))]
fn capture_jpeg() -> Result<Vec<u8>, String> {
    Err("Sharing your screen is only supported on Windows for now.".into())
}

/// Floating window with the share button and the peer's screen. Shown only during a call.
pub fn window(ctx: &egui::Context, share: &Arc<ScreenShare>) {
    if !share.in_call.load(Ordering::SeqCst) {
        return;
    }
    ctx.request_repaint_after(Duration::from_millis(100));
    egui::Window::new("Screen share")
        .default_width(520.0)
        .show(ctx, |ui| {
            if share.is_sharing() {
                ui.colored_label(
                    egui::Color32::RED,
                    "● Your screen is visible to the other person",
                );
                if ui.button("Stop sharing").clicked() {
                    share.sharing.store(false, Ordering::SeqCst);
                }
            } else if ui.button("Share my screen").clicked() {
                share.start();
            }
            if let Some(e) = share.error.lock().unwrap().as_ref() {
                ui.label(e);
            }

            let key = egui::Id::new("peer-screen");
            let mut shown: Option<(u32, egui::TextureHandle)> = ui.data(|d| d.get_temp(key));
            let incoming = share.incoming.lock().unwrap();
            match incoming
                .as_ref()
                .filter(|f| f.2.elapsed() < Duration::from_secs(3))
            {
                Some((id, jpeg, _)) => {
                    if shown.as_ref().map(|s| s.0) != Some(*id) {
                        if let Some(img) = decode(jpeg) {
                            let tex = ui
                                .ctx()
                                .load_texture("peer-screen", img, Default::default());
                            shown = Some((*id, tex));
                        }
                    }
                }
                None => shown = None,
            }
            drop(incoming);
            match shown {
                Some(s) => {
                    ui.add(egui::Image::new(&s.1).max_width(ui.available_width()));
                    ui.data_mut(|d| d.insert_temp(key, s));
                }
                None => ui.data_mut(|d| d.remove::<(u32, egui::TextureHandle)>(key)),
            }
        });
}

fn decode(jpeg: &[u8]) -> Option<egui::ColorImage> {
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(jpeg), image::ImageFormat::Jpeg);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1920);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    let img = reader.decode().ok()?.to_rgb8();
    let size = [img.width() as usize, img.height() as usize];
    Some(egui::ColorImage::from_rgb(size, img.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_reassemble_in_any_order_and_old_frames_are_ignored() {
        let frame: Vec<u8> = (0..5000u32).map(|i| i as u8).collect();
        let mut chunks = split(2, &frame);
        chunks.reverse();
        let mut a = Assembler::default();
        let got = chunks.iter().filter_map(|c| a.push(c)).next().unwrap();
        assert_eq!(got, (2, frame.clone()));
        assert!(chunks.iter().all(|c| a.push(c).is_none()));
        assert!(split(1, &frame).iter().all(|c| a.push(c).is_none()));
    }

    #[test]
    fn oversized_and_malformed_input_is_rejected() {
        assert!(split(1, &vec![0; CHUNK * MAX_CHUNKS + 1]).is_empty());
        let mut a = Assembler::default();
        assert!(a.push(&[1, 0, 0, 0, 0, 0, 255, 255, 9]).is_none());
        assert!(a.push(&[1, 2, 3]).is_none());
    }
}
