use super::*;
use crate::dsp::{DEAF, MUTED, PTT, TALKING};
use egui::{pos2, vec2, Align2, FontId, Rect, Sense, Stroke};

pub fn volume(ui: &mut Ui, label: &str, value: &mut f32) -> bool {
    ui.label(label);
    ui.add(
        Slider::new(value, 0.0..=2.0)
            .custom_formatter(|n, _| format!("{:.0}%", n * 100.0))
            .custom_parser(|s| {
                s.trim_end_matches('%')
                    .parse::<f64>()
                    .ok()
                    .map(|n| n / 100.0)
            }),
    )
    .changed()
}
fn fraction(amplitude: f32) -> f32 {
    ((20. * amplitude.max(0.0001).log10() + 70.) / 70.).clamp(0., 1.)
}
pub fn meter(ui: &mut Ui, level: f32, width: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 7.), Sense::hover());
    ui.painter().rect_filled(rect, 4, LINE);
    let mut bar = rect;
    bar.set_width(width * fraction(level));
    ui.painter().rect_filled(bar, 4, GREEN);
    rect
}
pub fn participant(ui: &mut Ui, name: &str, role: &str, flags: u8, amplitude: f32) {
    let talking = flags & TALKING != 0 && flags & (MUTED | DEAF) == 0;
    ui.add_space(10.);
    ui.label(RichText::new(role).small().color(SOFT));
    ui.add_space(12.);
    let (r, _) = ui.allocate_exact_size(vec2(132., 132.), Sense::hover());
    let painter = ui.painter();
    if talking {
        for (radius, alpha) in [(62., 16), (58., 32), (55., 52)] {
            painter.circle_filled(
                r.center(),
                radius,
                Color32::from_rgba_unmultiplied(16, 185, 129, alpha),
            );
        }
    }
    painter.circle_filled(r.center(), 51., Color32::from_rgb(27, 36, 51));
    painter.circle_stroke(
        r.center(),
        53.,
        Stroke::new(2.5_f32, if talking { GREEN } else { LINE }),
    );
    let initials: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|s| s.chars().next())
        .collect();
    painter.text(
        r.center(),
        Align2::CENTER_CENTER,
        initials.to_uppercase(),
        FontId::proportional(36.),
        Color32::WHITE,
    );
    ui.add_space(8.);
    ui.add(egui::Label::new(RichText::new(name).size(21.).strong()).truncate());
    let (mut text, color) = if flags & DEAF != 0 {
        ("Deafened".to_owned(), ROSE)
    } else if flags & MUTED != 0 {
        ("Muted".to_owned(), ROSE)
    } else if talking {
        ("Speaking".to_owned(), GREEN)
    } else {
        ("Connected".to_owned(), SOFT)
    };
    if flags & PTT != 0 {
        text.push_str(" · PTT");
    }
    ui.colored_label(color, text);
    ui.add_space(6.);
    meter(ui, amplitude, ui.available_width().min(160.));
}
impl App {
    pub(super) fn picker(&mut self, ui: &mut Ui, input: bool) {
        let selected = if input {
            &self.cfg.input_device
        } else {
            &self.cfg.output_device
        };
        let devices = if input { &self.inputs } else { &self.outputs };
        let mut next = selected.clone();
        let label = if input {
            "Microphone"
        } else {
            "Headphones / speakers"
        };
        ui.label(RichText::new(label).color(SOFT));
        egui::ComboBox::from_id_salt(label)
            .width(ui.available_width().min(300.))
            .selected_text(selected.as_deref().unwrap_or("System default"))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut next, None, "System default");
                for name in devices {
                    ui.selectable_value(&mut next, Some(name.clone()), name);
                }
            });
        if next != *selected {
            if self.call.is_none() && input && !self.test {
                self.cfg.input_device = next;
                self.changed();
            } else {
                self.switch(input, next);
            }
        }
    }
    pub(super) fn bind(&mut self, ui: &mut Ui, talk: bool) {
        let current = if talk {
            self.cfg.talk.clone()
        } else {
            self.cfg.toggle_mute.clone()
        };
        ui.horizontal(|ui| {
            ui.label(if talk { "Push to talk" } else { "Toggle mute" });
            if self.recording == Some(talk) {
                if ui.button("Press any key…  ×").clicked() {
                    self.recording = None;
                    self.apply_settings();
                }
            } else if ui
                .button(
                    current
                        .as_ref()
                        .map_or("Set shortcut", |b| b.label.as_str()),
                )
                .clicked()
            {
                self.recording = Some(talk);
                self.keys.record();
            }
        });
    }
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        ui.set_width(300.);
        ui.heading("Voice settings");
        self.bind(ui, true);
        self.bind(ui, false);
        let mut changed = ui
            .checkbox(&mut self.cfg.push_to_talk, "Push to talk")
            .changed();
        changed |= ui
            .add(
                Slider::new(&mut self.cfg.delay_ms, 0..=500)
                    .text("Release")
                    .suffix(" ms"),
            )
            .changed();
        ui.separator();
        changed |= volume(ui, "My mic volume", &mut self.cfg.mic);
        changed |= volume(ui, "Peer volume", &mut self.cfg.peer);
        ui.horizontal(|ui| {
            ui.label("Voice sensitivity");
            changed |= ui.checkbox(&mut self.cfg.automatic, "Auto").changed();
        });
        let db = if self.cfg.automatic {
            20. * self.controls.effective.get().max(0.0001).log10()
        } else {
            self.cfg.threshold
        };
        let rect = meter(ui, self.controls.input.get(), ui.available_width());
        let x = rect.left() + rect.width() * ((db + 70.) / 70.).clamp(0., 1.);
        ui.painter().line_segment(
            [pos2(x, rect.top() - 5.), pos2(x, rect.bottom() + 5.)],
            Stroke::new(3.0_f32, Color32::WHITE),
        );
        let drag = ui.interact(
            rect.expand(5.),
            ui.id().with("threshold"),
            Sense::click_and_drag(),
        );
        if let Some(pos) = drag.interact_pointer_pos() {
            self.cfg.automatic = false;
            self.cfg.threshold =
                (-70. + 70. * (pos.x - rect.left()) / rect.width()).clamp(-70., 0.);
            changed = true;
        }
        ui.small(format!("{db:.0} dB"));
        ui.separator();
        changed |= ui
            .checkbox(&mut self.cfg.hpf, "High-pass filter · 80 Hz")
            .changed();
        changed |= ui.checkbox(&mut self.cfg.gate, "Noise gate").changed();
        changed |= ui
            .checkbox(&mut self.cfg.compressor, "Compressor and soft limiter")
            .changed();
        changed |= ui.checkbox(&mut self.cfg.chimes, "Call sounds").changed();
        if changed {
            self.changed();
        }
        if ui.button("Refresh devices").clicked() {
            self.refresh();
        }
    }
}
