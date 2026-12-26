use super::*;
use egui::{vec2, Align, Frame, Layout, Margin, Stroke, TextEdit};
impl App {
    pub(super) fn stage(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("room")
            .exact_height(60.)
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(20, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.heading("Direct call");
                    ui.separator();
                    let secs = self.since.map_or(0, |t| t.elapsed().as_secs());
                    ui.monospace(format!("{:02}:{:02}", secs / 60, secs % 60));
                    ui.colored_label(GREEN, "🔒 Encrypted");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.toggle_value(&mut self.chat, "Chat");
                        let (count, quality, color) = if self.loss >= 5. || self.ping >= 220 {
                            (1, "Poor", ROSE)
                        } else if self.loss >= 1. || self.ping >= 100 {
                            (2, "Fair", Color32::GOLD)
                        } else {
                            (3, "Good", GREEN)
                        };
                        ui.label(format!(
                            "{quality}   {} ms   {:.1}% loss",
                            self.ping, self.loss
                        ));
                        let (r, _) = ui.allocate_exact_size(vec2(20., 18.), egui::Sense::hover());
                        for i in 0..3 {
                            let x = r.left() + i as f32 * 6.;
                            ui.painter().line_segment(
                                [
                                    egui::pos2(x, r.bottom()),
                                    egui::pos2(x, r.bottom() - 5. * (i + 1) as f32),
                                ],
                                Stroke::new(3.0_f32, if i < count { color } else { LINE }),
                            );
                        }
                    });
                });
            });
        egui::TopBottomPanel::bottom("dock")
            .exact_height(80.)
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(18, 16)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let muted = self.controls.muted.load(Relaxed);
                    let deaf = self.controls.deaf.load(Relaxed);
                    if ui
                        .add_enabled(
                            !deaf,
                            Button::new(if muted || deaf { "Unmute" } else { "Mute" })
                                .fill(if muted || deaf { ROSE } else { LINE }),
                        )
                        .clicked()
                    {
                        self.controls.muted.fetch_xor(true, Relaxed);
                    }
                    ui.menu_button("⌄", |ui| {
                        ui.set_width(260.);
                        self.picker(ui, true);
                        self.bind(ui, false);
                    });
                    if ui
                        .add(
                            Button::new(if deaf { "Undeafen" } else { "Deafen" }).fill(if deaf {
                                ROSE
                            } else {
                                LINE
                            }),
                        )
                        .clicked()
                    {
                        self.controls.deaf.fetch_xor(true, Relaxed);
                    }
                    ui.push_id("speaker", |ui| {
                        ui.menu_button("⌄", |ui| {
                            ui.set_width(260.);
                            self.picker(ui, false);
                            if widgets::volume(ui, "Peer volume", &mut self.cfg.peer) {
                                self.changed();
                            }
                        })
                    });
                    let label = if self.cfg.push_to_talk {
                        format!(
                            "PTT · {}",
                            self.cfg.talk.as_ref().map_or("Set key", |b| &b.label)
                        )
                    } else {
                        "Voice activity".into()
                    };
                    if ui.toggle_value(&mut self.cfg.push_to_talk, label).clicked() {
                        if self.cfg.push_to_talk && self.cfg.talk.is_none() {
                            self.error = "Assign a push-to-talk shortcut in Settings.".into();
                        }
                        self.changed();
                    }
                    ui.menu_button("⚙ Settings", |ui| self.settings(ui));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                Button::new(RichText::new("Leave call").color(Color32::WHITE))
                                    .fill(ROSE),
                            )
                            .clicked()
                        {
                            self.leave();
                        }
                    });
                });
            });
        if self.chat {
            egui::SidePanel::right("chat")
                .exact_width(272.)
                .show(ctx, |ui| {
                    ui.heading("Chat");
                    let scroll = egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .max_height((ui.available_height() - 90.).max(60.));
                    scroll.show(ui, |ui| {
                        for (local, text) in &self.messages {
                            ui.colored_label(SOFT, if *local { "You" } else { self.name.as_str() });
                            ui.horizontal_wrapped(|ui| {
                                for word in text.split_whitespace() {
                                    if word.starts_with("https://") || word.starts_with("http://") {
                                        ui.hyperlink(word);
                                    } else {
                                        ui.label(word);
                                    }
                                }
                            });
                        }
                    });
                    let edit = ui.add(
                        TextEdit::singleline(&mut self.draft)
                            .char_limit(256)
                            .hint_text("Message"),
                    );
                    let submit = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.button("Send").clicked() || submit) && !self.draft.trim().is_empty() {
                        let text = std::mem::take(&mut self.draft);
                        if self.call.as_ref().is_some_and(|call| {
                            call.commands.send(Command::Message(text.clone())).is_ok()
                        }) {
                            self.message(true, text);
                        }
                        edit.request_focus();
                    }
                });
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(((ui.available_height() - 390.) * 0.5).max(0.));
            ui.columns(2, |cols| {
                for (idx, col) in cols.iter_mut().enumerate() {
                    card().show(col, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.set_min_height(338.);
                        ui.vertical_centered(|ui| {
                            if idx == 0 {
                                widgets::participant(
                                    ui,
                                    &self.cfg.display_name,
                                    "You",
                                    self.controls.flags(),
                                    self.controls.input.get(),
                                );
                                if widgets::volume(ui, "My mic volume", &mut self.cfg.mic) {
                                    self.changed();
                                }
                            } else {
                                widgets::participant(
                                    ui,
                                    &self.name,
                                    "Peer",
                                    self.flags,
                                    self.controls.output.get(),
                                );
                                if widgets::volume(ui, "Peer volume", &mut self.cfg.peer) {
                                    self.changed();
                                }
                            }
                        });
                    });
                }
            });
        });
    }
}
