mod lobby;
mod stage;
mod theme;
mod widgets;

use crate::{
    audio::{self, LiveStream},
    config::{self, Settings},
    dsp::Controls,
    hotkeys::Hotkeys,
    network::Request,
    p2p_call::{Call, Command, Event},
};
use egui::{Button, Color32, Context, RichText, Slider, Ui};
use std::{
    collections::VecDeque,
    sync::{atomic::Ordering::Relaxed, Arc},
    time::{Duration, Instant},
};
use theme::*;
use zeroize::Zeroizing;

pub struct App {
    cfg: Settings,
    controls: Arc<Controls>,
    keys: Hotkeys,
    recording: Option<bool>,
    creator: bool,
    target: String,
    copied: Option<Instant>,
    password: Zeroizing<String>,
    show: bool,
    addresses: Vec<(String, String)>,
    room: u64,
    inputs: Vec<String>,
    outputs: Vec<String>,
    mic: Option<LiveStream>,
    speakers: Option<LiveStream>,
    test: bool,
    call: Option<Call>,
    since: Option<Instant>,
    name: String,
    ping: u32,
    loss: f32,
    flags: u8,
    chat: bool,
    draft: String,
    messages: VecDeque<(bool, String)>,
    error: String,
    previous: (bool, bool, bool),
    dirty: Option<Instant>,
}
impl App {
    pub fn new(ctx: &Context) -> Self {
        apply(ctx);
        let cfg = Settings::load();
        let controls = Arc::new(Controls::default());
        let keys = Hotkeys::new(controls.clone());
        let mut app = Self {
            cfg,
            keys,
            controls,
            recording: None,
            creator: true,
            target: String::new(),
            copied: None,
            password: Default::default(),
            show: false,
            room: rand::random(),
            addresses: vec![],
            inputs: vec![],
            outputs: vec![],
            mic: None,
            speakers: None,
            test: false,
            call: None,
            since: None,
            name: String::new(),
            ping: 0,
            loss: 0.,
            flags: 0,
            chat: false,
            draft: String::new(),
            messages: VecDeque::new(),
            error: String::new(),
            previous: (false, false, false),
            dirty: None,
        };
        if app.cfg.remember_password {
            match config::load_saved_password() {
                Ok(Some(password)) => app.password = Zeroizing::new(password),
                Err(e) => app.error = e,
                _ => {}
            }
        }
        app.refresh();
        app.apply_settings();
        app
    }
    fn refresh(&mut self) {
        match audio::names(true) {
            Ok(list) => self.inputs = list,
            Err(e) => self.error = e,
        }
        match audio::names(false) {
            Ok(list) => self.outputs = list,
            Err(e) => self.error = e,
        }
        self.addresses.clear();
        if let Ok(interfaces) = local_ip_address::list_afinet_netifas() {
            for (_, ip) in interfaces {
                if ip.is_loopback() || ip.is_unspecified() {
                    continue;
                }
                let kind = match ip {
                    std::net::IpAddr::V4(v) if u32::from(v) >> 22 == 0x191 => "Tailscale",
                    std::net::IpAddr::V4(_) => "LAN",
                    std::net::IpAddr::V6(v) if v.is_unicast_link_local() => continue,
                    _ => "IPv6",
                };
                self.addresses.push((kind.into(), ip.to_string()));
            }
        }
    }
    fn apply_settings(&self) {
        let s = &self.cfg;
        let c = &self.controls;
        c.mic.set(s.mic.clamp(0., 2.));
        c.peer.set(s.peer.clamp(0., 2.));
        c.threshold.set(10f32.powf(s.threshold / 20.));
        c.auto.store(s.automatic, Relaxed);
        c.ptt.store(s.push_to_talk, Relaxed);
        c.hpf.store(s.hpf, Relaxed);
        c.gate.store(s.gate, Relaxed);
        c.compress.store(s.compressor, Relaxed);
        if self.recording.is_none() {
            self.keys.configure(
                s.talk.as_ref().filter(|_| s.push_to_talk),
                s.toggle_mute.as_ref(),
                s.delay_ms,
            );
        }
    }
    fn changed(&mut self) {
        self.apply_settings();
        self.dirty = Some(Instant::now());
    }
    fn save(&mut self) {
        if let Err(e) = self.cfg.save() {
            self.error = e;
        }
        self.dirty = None;
    }
    fn cue(&self, hz: u32) {
        if self.cfg.chimes {
            self.controls.cue.store(hz, Relaxed);
        }
    }
    fn switch(&mut self, input: bool, name: Option<String>) -> bool {
        match audio::start(input, name.as_deref(), self.controls.clone()) {
            Ok((stream, pipe)) => {
                if let Some(call) = &self.call {
                    if call.commands.send(Command::Replace(pipe)).is_err() {
                        self.error = "The call has ended".into();
                        return false;
                    }
                }
                if input {
                    self.mic = Some(stream);
                    self.cfg.input_device = name;
                } else {
                    self.speakers = Some(stream);
                    self.cfg.output_device = name;
                }
                self.changed();
                true
            }
            Err(e) => {
                self.error = e;
                false
            }
        }
    }
    fn start(&mut self) {
        self.error.clear();
        if self.password.trim().len() < 4 || self.cfg.display_name.trim().is_empty() {
            self.error = "Enter a display name and at least four passphrase characters.".into();
            return;
        }
        if self.cfg.push_to_talk && self.cfg.talk.is_none() {
            self.error = "Bind a push-to-talk key in Settings or switch to voice activity.".into();
            return;
        }
        if self.cfg.remember_password {
            if let Err(e) = config::save_password(&self.password) {
                self.error = e;
                return;
            }
        }
        let request = Request {
            name: self.cfg.display_name.chars().take(32).collect(),
            port: self.cfg.port,
            target: (!self.creator).then(|| self.target.clone()),
            room: self.room,
            password: self.password.clone(),
        };
        self.test = false;
        self.mic = None;
        self.speakers = None;
        match Call::start(request, self.controls.clone()) {
            Ok(call) => self.call = Some(call),
            Err(e) => {
                self.error = e;
                return;
            }
        }
        if !self.switch(true, self.cfg.input_device.clone())
            || !self.switch(false, self.cfg.output_device.clone())
        {
            self.leave();
            return;
        }
        self.show = false;
        self.save();
    }
    fn leave(&mut self) {
        self.controls.joined.store(false, Relaxed);
        self.call = None;
        self.mic = None;
        self.controls.input.set(0.);
        self.controls.output.set(0.);
        if self.since.take().is_some() {
            self.cue(330);
        }
        if !self.cfg.remember_password {
            self.password = Default::default();
        }
        self.controls.deaf.store(false, Relaxed);
        self.controls.muted.store(false, Relaxed);
        self.previous = (false, false, false);
        self.chat = false;
        self.messages.clear();
        self.draft.clear();
        self.flags = 0;
        self.ping = 0;
        self.loss = 0.;
        self.room = rand::random();
        self.recording = None;
        self.apply_settings();
    }
    fn tick(&mut self) {
        if self
            .dirty
            .is_some_and(|t| t.elapsed() > Duration::from_millis(450))
        {
            self.save();
        }
        if let Ok(result) = self.keys.events.try_recv() {
            if let Some(talk) = self.recording.take() {
                match result {
                    Ok(binding) => {
                        let other = if talk {
                            &self.cfg.toggle_mute
                        } else {
                            &self.cfg.talk
                        };
                        if other.as_ref().is_some_and(|k| k.code == binding.code) {
                            self.error = "Choose different shortcuts for talk and mute.".into();
                        } else if talk {
                            self.cfg.talk = Some(binding);
                        } else {
                            self.cfg.toggle_mute = Some(binding);
                        }
                    }
                    Err(e) => self.error = e,
                }
                self.changed();
            }
        }
        while let Some(event) = self
            .call
            .as_ref()
            .and_then(|call| call.events.try_recv().ok())
        {
            match event {
                Event::Joined(name) => {
                    self.since = Some(Instant::now());
                    self.name = name;
                    self.controls.joined.store(true, Relaxed);
                    self.cue(880);
                }
                Event::Health { ping, loss, flags } => {
                    self.ping = ping;
                    self.loss = loss;
                    self.flags = flags;
                }
                Event::Message(text) => self.message(false, text),
                Event::End(message) => {
                    self.leave();
                    self.error = message;
                }
            }
        }
        for input in [true, false] {
            let stream = if input {
                &mut self.mic
            } else {
                &mut self.speakers
            };
            if stream.as_ref().is_some_and(LiveStream::failed) {
                *stream = None;
                self.refresh();
                if self.switch(input, None) {
                    self.error = "Device disconnected. Switched to the system default.".into();
                }
            }
        }
        let c = &self.controls;
        let state = (
            c.muted.load(Relaxed),
            c.deaf.load(Relaxed),
            c.ptt.load(Relaxed) && c.held.load(Relaxed),
        );
        if self.since.is_some() {
            if state.1 != self.previous.1 {
                self.cue(if state.1 { 245 } else { 540 });
            } else if state.0 != self.previous.0 {
                self.cue(if state.0 { 410 } else { 700 });
            } else if state.2 && !self.previous.2 {
                self.cue(1050);
            }
        }
        self.previous = state;
    }
    fn message(&mut self, local: bool, text: String) {
        if self.messages.len() >= 200 {
            self.messages.pop_front();
        }
        self.messages.push_back((local, text));
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.recording.is_some() && !ctx.input(|i| i.focused) {
            self.recording = None;
            self.apply_settings();
        }
        self.tick();
        if self.recording.is_some() {
            egui::TopBottomPanel::top("record").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Press any key or mouse side button…");
                    if ui.button("Cancel").clicked() {
                        self.recording = None;
                        self.apply_settings();
                    }
                });
            });
        }
        if !self.error.is_empty() {
            egui::TopBottomPanel::top("error").show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Dismiss").clicked() {
                        self.error.clear();
                    }
                    ui.colored_label(ROSE, &self.error);
                });
            });
        }
        if self.since.is_some() {
            self.stage(ctx);
        } else {
            self.lobby(ctx);
        }
        ctx.request_repaint_after(Duration::from_millis(
            if self.call.is_some() || self.test || self.recording.is_some() {
                25
            } else {
                120
            },
        ));
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.leave();
        self.save();
    }
}
