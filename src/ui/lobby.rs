use super::*;
use crate::network::invite;
use egui::{vec2, DragValue, TextEdit};
impl App {
    pub(super) fn lobby(&mut self, ctx: &Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(((ui.available_height() - 570.) * 0.45).max(10.));
                ui.vertical_centered(|ui| {
                    ui.set_max_width(532.);
                    card().show(ui, |ui| {
                        ui.set_width(480.);
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("VoiceLink").size(28.).strong());
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.menu_button("⚙ Settings", |ui| self.settings(ui));
                                    },
                                );
                            });
                            ui.add_space(6.);
                            let pending = self.call.is_some();
                            ui.add_enabled_ui(!pending, |ui| {
                                ui.horizontal(|ui| {
                                    for (create, label) in
                                        [(true, "Create call"), (false, "Join call")]
                                    {
                                        if ui
                                            .add_sized(
                                                [235., 36.],
                                                Button::new(label).selected(self.creator == create),
                                            )
                                            .clicked()
                                        {
                                            self.creator = create;
                                            self.error.clear();
                                        }
                                    }
                                });
                                ui.columns(2, |cols| {
                                    cols[0].label("Display name");
                                    if cols[0]
                                        .add(
                                            TextEdit::singleline(&mut self.cfg.display_name)
                                                .char_limit(32),
                                        )
                                        .changed()
                                    {
                                        self.changed();
                                    }
                                    cols[1].label("UDP port");
                                    if cols[1]
                                        .add(DragValue::new(&mut self.cfg.port).range(1..=65535))
                                        .changed()
                                    {
                                        self.changed();
                                    }
                                });
                                if !self.creator {
                                    ui.label("Peer address or invite code");
                                    ui.horizontal(|ui| {
                                        let field = ui.add(
                                            TextEdit::singleline(&mut self.target)
                                                .hint_text(
                                                    "IP, Tailscale, hostname or voicelink://…",
                                                )
                                                .desired_width(355.),
                                        );
                                        if ui.button("Paste invite").clicked() {
                                            field.request_focus();
                                            self.target.clear();
                                            ctx.send_viewport_cmd(
                                                egui::ViewportCommand::RequestPaste,
                                            );
                                        }
                                    });
                                }
                                ui.label("Room passphrase");
                                ui.horizontal(|ui| {
                                    ui.add(
                                        TextEdit::singleline(&mut *self.password)
                                            .password(!self.show)
                                            .desired_width(390.),
                                    );
                                    ui.toggle_value(&mut self.show, "Show");
                                });
                                if ui
                                    .checkbox(
                                        &mut self.cfg.remember_password,
                                        "Remember in system keyring",
                                    )
                                    .changed()
                                {
                                    if !self.cfg.remember_password {
                                        if let Err(e) = config::delete_saved_password() {
                                            self.error = e;
                                        }
                                    }
                                    self.changed();
                                }
                            });
                            if self.creator {
                                ui.label(RichText::new("Copy my address as an invite").color(SOFT));
                                ui.horizontal_wrapped(|ui| {
                                    for (label, address) in &self.addresses {
                                        if ui
                                            .button(format!("{label}  ⧉"))
                                            .on_hover_text(address)
                                            .clicked()
                                        {
                                            self.copied = Some(Instant::now());
                                            ctx.copy_text(invite(
                                                address,
                                                self.cfg.port,
                                                self.room,
                                            ));
                                        }
                                    }
                                    if self
                                        .copied
                                        .is_some_and(|at| at.elapsed() < Duration::from_secs(2))
                                    {
                                        ui.colored_label(GREEN, "Copied");
                                    }
                                    if self.addresses.is_empty() {
                                        ui.label("No local address available");
                                    }
                                });
                            }
                            ui.separator();
                            ui.columns(2, |cols| {
                                self.picker(&mut cols[0], true);
                                self.picker(&mut cols[1], false);
                            });
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(
                                        !pending,
                                        Button::new(if self.test {
                                            "Stop test"
                                        } else {
                                            "Mic test"
                                        }),
                                    )
                                    .clicked()
                                {
                                    if self.test {
                                        self.test = false;
                                        self.mic = None;
                                        self.controls.input.set(0.);
                                    } else {
                                        self.test =
                                            self.switch(true, self.cfg.input_device.clone());
                                    }
                                }
                                widgets::meter(ui, self.controls.input.get(), 116.);
                                if ui.button("Test sound").clicked()
                                    && (self.speakers.is_some()
                                        || self.switch(false, self.cfg.output_device.clone()))
                                {
                                    self.controls.cue.store(660, Relaxed);
                                }
                                if ui.button("Refresh devices").clicked() {
                                    self.refresh();
                                }
                            });
                            ui.add_space(5.);
                            if pending {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(if self.creator {
                                        "Waiting for a peer…"
                                    } else {
                                        "Connecting…"
                                    });
                                    if ui.button("Cancel").clicked() {
                                        self.leave();
                                    }
                                });
                            } else {
                                let label = if self.creator {
                                    "Create call"
                                } else {
                                    "Join call"
                                };
                                if ui
                                    .add_sized(
                                        vec2(480., 44.),
                                        Button::new(
                                            RichText::new(label).strong().color(Color32::WHITE),
                                        )
                                        .fill(BLUE),
                                    )
                                    .clicked()
                                {
                                    self.start();
                                }
                            }
                        });
                    });
                });
            });
        });
    }
}
