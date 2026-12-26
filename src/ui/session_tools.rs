use super::*;
use std::net::SocketAddr;

#[derive(Default)]
pub(super) struct SessionTools {
    pub profile_name: String,
    monitor: String,
    previous: [u64; 4],
    history: VecDeque<(Instant, [u64; 4])>,
    last_sample: Option<Instant>,
    call: Option<AppConfig>,
    peer: Option<String>,
    audition: Option<std::thread::JoinHandle<Result<(), String>>>,
}

impl SessionTools {
    pub(super) fn clear_call(&mut self) {
        self.call = None;
        self.peer = None;
    }
}

impl VoiceLinkApp {
    pub(super) fn prepare_call(&mut self) {
        self.return_audio.stop();
        self.tools.peer = None;
        self.tools.call = self.config.peer_call.then(|| self.config.clone());
    }

    pub(super) fn tick_session_tools(&mut self) {
        let now = Instant::now();
        if self
            .tools
            .last_sample
            .is_none_or(|t| now.duration_since(t) >= Duration::from_secs(1))
        {
            let t = &self.session.telemetry;
            let totals = [&t.packets_lost, &t.late, &t.underruns, &t.device_events]
                .map(|v| v.load(Ordering::Relaxed));
            let delta = std::array::from_fn(|i| {
                totals[i]
                    .checked_sub(self.tools.previous[i])
                    .unwrap_or(totals[i])
            });
            self.tools.previous = totals;
            self.tools
                .history
                .retain(|(t, _)| now.duration_since(*t) < Duration::from_secs(60));
            self.tools.history.push_back((now, delta));
            self.tools.last_sample = Some(now);
        }
        if self
            .tools
            .audition
            .as_ref()
            .is_some_and(|job| job.is_finished())
        {
            if let Some(Err(message)) = self.tools.audition.take().and_then(|job| job.join().ok()) {
                self.session.set_banner(BannerLevel::Error, message);
            }
        }

        let Some(cfg) = self.tools.call.as_ref() else {
            return;
        };
        let open = cfg.open_return_mic;
        let receiver = cfg.mode == AppMode::Client;
        let ConnectionState::EncryptedLive {
            peer, fingerprint, ..
        } = self.session.state()
        else {
            if self.tools.peer.take().is_some() {
                self.return_audio.stop();
            }
            return;
        };
        let identity = format!("{peer}/{fingerprint}");
        if self.tools.peer.as_ref() != Some(&identity) {
            let Ok(address) = peer.parse::<SocketAddr>() else {
                return;
            };
            let mut leg = cfg.clone();
            let base = if receiver { cfg.port } else { address.port() };
            let Some(port) = base.checked_add(1) else {
                self.session.set_banner(
                    BannerLevel::Error,
                    "Peer calls require a base port below 65535.",
                );
                self.tools.call = None;
                return;
            };
            leg.port = port;
            leg.return_peer = Some(address.ip());
            leg.mode = if receiver {
                AppMode::Host
            } else {
                AppMode::Client
            };
            leg.target_host = address.ip().to_string();
            self.return_audio.dsp_state.sync_from_config(&leg);
            self.return_audio
                .dsp_state
                .ptt_enabled
                .store(receiver && !open, Ordering::Relaxed);
            self.return_audio
                .dsp_state
                .ptt_pressed
                .store(false, Ordering::Relaxed);
            self.return_audio.dsp_state.muted.store(
                self.dsp_state.muted.load(Ordering::Relaxed),
                Ordering::Relaxed,
            );
            self.return_audio.start(leg, self.call_password.to_string());
            self.tools.peer = Some(identity);
        }
        self.return_audio.dsp_state.muted.store(
            self.dsp_state.muted.load(Ordering::Relaxed),
            Ordering::Relaxed,
        );
    }

    pub(super) fn render_session_tools(&mut self, ui: &mut egui::Ui) {
        let live = matches!(self.session.state(), ConnectionState::EncryptedLive { .. });
        if self.tools.peer.is_some() {
            let status = match self.return_audio.state() {
                ConnectionState::Starting => "Starting",
                ConnectionState::Listening { .. } => "Waiting for peer",
                ConnectionState::Handshaking { .. } => "Connecting",
                ConnectionState::EncryptedLive { .. } => "Connected",
                ConnectionState::Disconnected => "Disconnected",
            };
            ui.label(format!("Return audio · {status}"));
            if let Some(banner) = self.return_audio.banner() {
                ui.label(banner.message);
            }
            if self
                .tools
                .call
                .as_ref()
                .is_some_and(|cfg| cfg.mode == AppMode::Client && !cfg.open_return_mic)
            {
                let pressed = ui
                    .button("Hold to talk back (or hold F8)")
                    .is_pointer_button_down_on();
                let held = ui.input(|i| i.focused && (pressed || i.key_down(egui::Key::F8)));
                self.return_audio
                    .dsp_state
                    .ptt_pressed
                    .store(held, Ordering::Relaxed);
            }
            if !self.return_audio.is_running() && ui.button("Retry return audio").clicked() {
                self.tools.peer = None;
            }
        }
        ui.collapsing("Peer calls & session profiles", |ui| {
            ui.add_enabled_ui(!self.session.is_running(), |ui| {
                ui.checkbox(&mut self.config.peer_call, "Two-way P2P call");
                if self.config.peer_call {
                    ui.label(
                        "Enable on both peers. Select headphones as the output on each computer.",
                    );
                    if self.config.mode == AppMode::Client {
                        ui.checkbox(
                            &mut self.config.open_return_mic,
                            "Open receiver microphone (otherwise hold to talk)",
                        );
                    }
                }
                ui.checkbox(
                    &mut self.config.adaptive_jitter,
                    "Adapt receiver jitter buffer",
                );
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.tools.profile_name);
                    if ui
                        .add_enabled(
                            !self.tools.profile_name.trim().is_empty(),
                            egui::Button::new("Save profile"),
                        )
                        .clicked()
                    {
                        let profiles = std::mem::take(&mut self.config.profiles);
                        let snapshot = self.config.clone();
                        self.config.profiles = profiles;
                        self.config
                            .profiles
                            .insert(self.tools.profile_name.trim().to_owned(), snapshot);
                        if let Err(e) = self.config.save() {
                            self.session.set_banner(BannerLevel::Error, e);
                        }
                    }
                });
                let names: Vec<_> = self.config.profiles.keys().cloned().collect();
                ui.horizontal_wrapped(|ui| {
                    for name in names {
                        if ui.button(&name).clicked() {
                            let mut snapshot = self.config.profiles[&name].clone();
                            snapshot.profiles = std::mem::take(&mut self.config.profiles);
                            self.config = snapshot;
                            self.tools.profile_name = name;
                            self.dsp_state.sync_from_config(&self.config);
                            self.sync_discovery_state();
                            self.save_config_quiet();
                        }
                    }
                });
            });
        });
        ui.collapsing("Audio path & last minute", |ui| {
            let t = &self.session.telemetry;
            let remote = t.remote_path.load(Ordering::Relaxed);
            let host = self.config.mode == AppMode::Host;
            let local = if host {
                [self.dsp_state.input_active(), t.bitrate_kbps() > 0.0]
            } else {
                [t.bitrate_kbps() > 0.0, self.dsp_state.output_active()]
            };
            let peer = [remote & 1 != 0, remote & 2 != 0];
            let signals = if host { [local, peer] } else { [peer, local] };
            ui.horizontal_wrapped(|ui| {
                for (i, label) in ["Microphone", "Send", "Receive", "Playback"]
                    .iter()
                    .enumerate()
                {
                    let unknown = !live || ((i >= 2) == host && remote & 4 == 0);
                    let status = if unknown {
                        "unknown"
                    } else if signals[i / 2][i % 2] {
                        "active"
                    } else {
                        "quiet"
                    };
                    ui.label(format!("{label} · {status}"));
                }
            });
            if live && ((host && remote & 7 == 7) || (!host && local == [true, true])) {
                ui.label("Playback has signal. If the destination app is silent, check its selected microphone.");
            }
            if let ConnectionState::EncryptedLive {
                sample_rate,
                frame_samples,
                ..
            } = self.session.state()
            {
                if !host {
                    let packets = t.jitter_target_packets.load(Ordering::Relaxed);
                    ui.label(format!(
                        "Buffer target · {packets} packets ({:.1} ms)",
                        1000.0 * packets as f32 * frame_samples as f32 / sample_rate as f32
                    ));
                }
            }
            ui.label("Previous 60 seconds · newest at right");
            for (index, label) in [
                "Sequence gaps",
                "Late arrivals",
                "Underruns",
                "Device changes",
            ]
            .iter()
            .enumerate()
            {
                ui.horizontal(|ui| {
                    ui.add_sized([105.0, 18.0], egui::Label::new(*label));
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(240.0, 18.0), egui::Sense::hover());
                    let painter = ui.painter();
                    painter.hline(
                        rect.x_range(),
                        rect.bottom(),
                        ui.visuals().widgets.noninteractive.bg_stroke,
                    );
                    for (at, values) in &self.tools.history {
                        let n = values[index];
                        if n > 0 {
                            let x = rect.right() - 4.0 * at.elapsed().as_secs_f32();
                            let height = (3.0 + 3.0 * (n as f32).log2()).min(18.0);
                            painter.line_segment(
                                [
                                    egui::pos2(x, rect.bottom()),
                                    egui::pos2(x, rect.bottom() - height),
                                ],
                                egui::Stroke::new(2.0_f32, ui.visuals().text_color()),
                            );
                        }
                    }
                });
            }
            let t = if host && self.tools.peer.is_some() { &self.return_audio.telemetry } else { t };
            let rate = t.playback_rate.load(Ordering::Relaxed);
            let snapshot = t.preview.lock().ok().map(|clip| (clip.rate,clip.samples.len(),clip.ready()));
            if let Some((clip_rate, recorded, ready)) = snapshot {
                if ui
                    .add_enabled(
                        rate > 0,
                        egui::Button::new("Record 5 seconds of receiver output"),
                    )
                    .clicked()
                {
                    if let Ok(mut clip) = t.preview.lock() { clip.arm(rate); }
                }
                if clip_rate > 0 {
                    ui.label(format!(
                        "Recorded {:.1} / 5 s",
                        recorded as f32 / clip_rate as f32
                    ));
                }
                egui::ComboBox::from_id_salt("preview_output")
                    .selected_text(if self.tools.monitor.is_empty() {
                        "Select headphones"
                    } else {
                        &self.tools.monitor
                    })
                    .show_ui(ui, |ui| {
                        for device in &self.output_devices {
                            ui.selectable_value(
                                &mut self.tools.monitor,
                                device.name.clone(),
                                &device.name,
                            );
                        }
                    });
                if ui
                    .add_enabled(
                        ready
                            && !self.tools.monitor.is_empty()
                            && self.tools.audition.is_none(),
                        egui::Button::new("Play on headphones"),
                    )
                    .clicked()
                {
                    let Ok(clip) = t.preview.lock() else { return };
                    let preview = clip.clone();
                    drop(clip);
                    let output = self.tools.monitor.clone();
                    self.tools.audition = Some(std::thread::spawn(move || {
                        crate::audio::play_monitor_audio(
                            Some(&output),
                            Arc::new(SharedDspState::default()),
                            Some(preview),
                        )
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                    }));
                }
            }
        });
    }
}
