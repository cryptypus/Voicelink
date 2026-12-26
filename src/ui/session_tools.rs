use super::*;

#[derive(Default)]
pub(super) struct SessionTools {
    pub profile_name: String,
    monitor: String,
    previous: [u64; 4],
    history: VecDeque<(Instant, [u64; 4])>,
    last_sample: Option<Instant>,
    pub(super) call_active: bool,
    audition: Option<std::thread::JoinHandle<Result<(), String>>>,
}

impl SessionTools {
    pub(super) fn clear_call(&mut self) {
        self.call_active = false;
    }
}

impl VoiceLinkApp {
    pub(super) fn prepare_call(&mut self) {
        let ptt = if self.config.peer_call {
            self.config.call_push_to_talk
        } else {
            self.config.ptt_enabled
        };
        self.dsp_state.ptt_pressed.store(false, Ordering::Relaxed);
        self.dsp_state.ptt_enabled.store(ptt, Ordering::Relaxed);
        self.tools.call_active = self.config.peer_call;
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
    }

    pub(super) fn update_call_ptt(&self, ctx: &egui::Context) {
        if self.tools.call_active {
            let held =
                ctx.input(|i| i.focused && (self.talk_button_held || i.key_down(egui::Key::F8)));
            self.dsp_state.ptt_pressed.store(held, Ordering::Relaxed);
            self.dsp_state
                .ptt_enabled
                .store(self.config.call_push_to_talk, Ordering::Relaxed);
        }
    }

    pub(super) fn render_call_controls(&mut self, ui: &mut egui::Ui) {
        let running = self.session.is_running();
        let receiver = self.config.mode == AppMode::Client;
        let active_call = running && self.tools.call_active;
        ui.horizontal_wrapped(|ui| {
            if active_call {
                if ui.button("End call").clicked() {
                    self.stop_session();
                }
            } else {
                let action = if receiver {
                    if self.config.call_push_to_talk {
                        "Listen for call (PTT)"
                    } else {
                        "Listen for call (open mic)"
                    }
                } else {
                    "Start call"
                };
                if ui
                    .add_enabled(!running, egui::Button::new(action))
                    .clicked()
                {
                    self.config.peer_call = true;
                    self.start_session();
                }
            }

            ui.separator();
            let mic_muted = self.dsp_state.input_muted.load(Ordering::Relaxed);
            if ui
                .button(if mic_muted { "Unmute mic" } else { "Mute mic" })
                .clicked()
            {
                self.dsp_state
                    .input_muted
                    .store(!mic_muted, Ordering::Relaxed);
            }
            let speaker_off = self.dsp_state.output_muted.load(Ordering::Relaxed);
            if ui
                .button(if speaker_off {
                    "Turn speaker on"
                } else {
                    "Turn speaker off"
                })
                .clicked()
            {
                self.dsp_state
                    .output_muted
                    .store(!speaker_off, Ordering::Relaxed);
            }
            if ui
                .checkbox(&mut self.config.call_push_to_talk, "Push to talk")
                .changed()
            {
                if active_call {
                    self.dsp_state.ptt_pressed.store(false, Ordering::Relaxed);
                    self.dsp_state
                        .ptt_enabled
                        .store(self.config.call_push_to_talk, Ordering::Relaxed);
                }
                self.save_config_quiet();
            }
            if self.config.call_push_to_talk {
                self.talk_button_held = ui
                    .add_enabled(active_call && !mic_muted, egui::Button::new("Hold to talk"))
                    .is_pointer_button_down_on();
            }
        });
    }

    pub(super) fn render_session_tools(&mut self, ui: &mut egui::Ui) {
        let live = matches!(self.session.state(), ConnectionState::EncryptedLive { .. });
        if live && self.tools.call_active {
            let t = &self.session.telemetry;
            if t.packets_sent.load(Ordering::Relaxed) > 0
                && t.packets_received.load(Ordering::Relaxed) > 0
            {
                ui.label("Two-way audio connected");
            } else {
                ui.label("Waiting for return audio. Enable Call on both peers and use the same app version.");
            }
            if !self.call_panel_open && self.config.call_push_to_talk {
                self.talk_button_held = ui
                    .button("Hold to talk back (or hold F8)")
                    .is_pointer_button_down_on();
            }
        }
        ui.collapsing("Peer calls & session profiles", |ui| {
            ui.add_enabled_ui(!self.session.is_running(), |ui| {
                ui.checkbox(&mut self.config.peer_call, "Two-way P2P call");
                if self.config.peer_call {
                    ui.label(
                        "Enable on both peers. Select headphones as the output on each computer.",
                    );
                    ui.checkbox(
                        &mut self.config.call_push_to_talk,
                        "Require push to talk for this microphone",
                    );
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
