use crate::ui::theme::StudioPalette;
use egui::{
    pos2, Color32, CornerRadius, Frame, Margin, Pos2, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};
use std::f32::consts::PI;
use std::ops::RangeInclusive;

/// Full-pill animated toggle switch.
pub fn toggle_switch(ui: &mut Ui, p: &StudioPalette, on: &mut bool) -> Response {
    let size = Vec2::new(38.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let anim = ui.ctx().animate_bool_responsive(resp.id, *on);
        let radius = rect.height() * 0.5;
        let bg = if *on {
            if resp.hovered() {
                p.accent_hover
            } else {
                p.accent
            }
        } else if resp.hovered() {
            p.hover_bg
        } else {
            p.surface_bg
        };
        let border = if *on {
            Stroke::NONE
        } else {
            Stroke::new(1.0_f32, p.border)
        };
        ui.painter()
            .rect(rect, radius, bg, border, StrokeKind::Inside);

        let cx = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), anim);
        let thumb_col = if *on { Color32::WHITE } else { p.text_muted };
        ui.painter()
            .circle_filled(pos2(cx, rect.center().y), 6.2, thumb_col);
    }
    resp
}

/// Full-pill semantic status badge with optional live pulse dot.
pub fn status_pill(ui: &mut Ui, p: &StudioPalette, color: Color32, text: &str, pulsing: bool) {
    let bg = color.gamma_multiply(if p.is_dark { 0.16 } else { 0.13 });
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                if pulsing {
                    let t = ui.input(|i| i.time) as f32;
                    let wave = (t * 2.8).sin() * 0.5 + 0.5;
                    ui.painter().circle_filled(
                        dot_rect.center(),
                        3.5 + wave * 3.0,
                        color.gamma_multiply(0.32 * (1.0 - wave * 0.55)),
                    );
                }
                ui.painter().circle_filled(dot_rect.center(), 3.4, color);
                ui.label(
                    RichText::new(text)
                        .size(11.6)
                        .strong()
                        .color(p.text_primary),
                );
            });
        });
}

/// Tactile studio vertical fader with tick marks, lit groove, machined cap,
/// double-click to reset to `default_val`, and tabular monospace readout.
#[allow(clippy::too_many_arguments)]
pub fn vertical_fader(
    ui: &mut Ui,
    p: &StudioPalette,
    value: &mut f32,
    range: RangeInclusive<f32>,
    default_val: f32,
    label: &str,
    unit: &str,
    height: f32,
) -> bool {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1e-4);
    let mut changed = false;

    let col_w = 58.0;
    ui.allocate_ui_with_layout(
        Vec2::new(col_w, height + 36.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            let track_w = 44.0;
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(track_w, height), Sense::click_and_drag());

            if resp.double_clicked() {
                *value = default_val;
                changed = true;
            } else if resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let top = rect.top() + 10.0;
                    let bot = rect.bottom() - 10.0;
                    let norm = 1.0 - ((pos.y - top) / (bot - top).max(1.0)).clamp(0.0, 1.0);
                    *value = (min + norm * span).clamp(min, max);
                    changed = true;
                }
            }

            if ui.is_rect_visible(rect) {
                let painter = ui.painter();
                let top = rect.top() + 10.0;
                let bot = rect.bottom() - 10.0;
                let cx = rect.center().x;

                // Side tick marks
                for i in 0..=8 {
                    let f = i as f32 / 8.0;
                    let y = egui::lerp(top..=bot, f);
                    let tick_len = if i % 4 == 0 { 6.0 } else { 3.5 };
                    let col = p.border.gamma_multiply(1.35);
                    painter.line_segment(
                        [pos2(cx - 12.0 - tick_len, y), pos2(cx - 12.0, y)],
                        Stroke::new(1.0_f32, col),
                    );
                    painter.line_segment(
                        [pos2(cx + 12.0, y), pos2(cx + 12.0 + tick_len, y)],
                        Stroke::new(1.0_f32, col),
                    );
                }

                // Recessed groove
                let groove = Rect::from_min_max(pos2(cx - 3.0, top), pos2(cx + 3.0, bot));
                painter.rect_filled(groove, CornerRadius::same(3), p.chrome_bg);
                painter.rect_stroke(
                    groove,
                    CornerRadius::same(3),
                    Stroke::new(1.0_f32, p.border),
                    StrokeKind::Inside,
                );

                let norm = ((*value - min) / span).clamp(0.0, 1.0);
                let thumb_y = egui::lerp(bot..=top, norm);

                // Lit fill from bottom to thumb
                let lit = Rect::from_min_max(pos2(cx - 2.5, thumb_y), pos2(cx + 2.5, bot));
                painter.rect_filled(lit, CornerRadius::same(2), p.accent);

                // Studio fader cap
                let cap = Rect::from_center_size(pos2(cx, thumb_y), Vec2::new(26.0, 13.0));
                let cap_fill = if resp.dragged() {
                    p.accent
                } else if resp.hovered() {
                    p.hover_bg
                } else {
                    p.surface_bg
                };
                painter.rect(
                    cap,
                    CornerRadius::same(4),
                    cap_fill,
                    Stroke::new(
                        1.0_f32,
                        if resp.hovered() || resp.dragged() {
                            p.accent
                        } else {
                            p.text_muted.gamma_multiply(0.5)
                        },
                    ),
                    StrokeKind::Inside,
                );
                // Center notch line on cap
                painter.line_segment(
                    [
                        pos2(cap.left() + 5.0, cap.center().y),
                        pos2(cap.right() - 5.0, cap.center().y),
                    ],
                    Stroke::new(
                        1.2_f32,
                        if resp.dragged() {
                            Color32::WHITE
                        } else {
                            p.text_primary
                        },
                    ),
                );
            }

            ui.add_space(4.0);
            let readout = if unit == "dB" {
                if *value <= min + 0.2 {
                    "-∞ dB".to_string()
                } else {
                    format!("{:+.1} dB", *value)
                }
            } else {
                format!("{:.1}{unit}", *value)
            };
            ui.label(
                RichText::new(readout)
                    .monospace()
                    .size(11.0)
                    .color(p.text_primary),
            );
            if !label.is_empty() {
                ui.label(RichText::new(label).size(10.5).color(p.text_muted));
            }
        },
    );

    changed
}

/// Studio vertical VU meter (`-60` to `0 dB`) with smooth Emerald/Amber/Rose zones,
/// peak-hold bar, dB scale ticks, and top Clip LED.
pub fn vertical_vu_meter(
    ui: &mut Ui,
    p: &StudioPalette,
    level_db: f32,
    peak_db: f32,
    clipping: bool,
    height: f32,
) {
    let norm = ((level_db.clamp(-60.0, 0.0) + 60.0) / 60.0).clamp(0.0, 1.0);
    let peak_norm = ((peak_db.clamp(-60.0, 0.0) + 60.0) / 60.0).clamp(0.0, 1.0);

    let total_w = 48.0;
    ui.allocate_ui_with_layout(
        Vec2::new(total_w, height),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());

            if ui.is_rect_visible(rect) {
                let painter = ui.painter();

                // Top Clip LED
                let led_rect =
                    Rect::from_min_size(pos2(rect.left() + 2.0, rect.top()), Vec2::new(14.0, 6.0));
                let led_col = if clipping {
                    p.rose
                } else {
                    p.rose.gamma_multiply(0.16)
                };
                painter.rect_filled(led_rect, CornerRadius::same(2), led_col);

                // Meter bar track
                let bar_rect = Rect::from_min_max(
                    pos2(rect.left() + 2.0, rect.top() + 10.0),
                    pos2(rect.left() + 16.0, rect.bottom()),
                );
                painter.rect(
                    bar_rect,
                    CornerRadius::same(3),
                    p.chrome_bg,
                    Stroke::new(1.0_f32, p.border),
                    StrokeKind::Inside,
                );

                let inner = bar_rect.shrink(2.0);
                let segs = 28usize;
                let gap = 1.5;
                let seg_h = ((inner.height() - gap * (segs - 1) as f32) / segs as f32).max(1.5);

                for i in 0..segs {
                    // i=0 is bottom (-60 dB), i=segs-1 is top (0 dB)
                    let frac = (i as f32 + 0.5) / segs as f32;
                    let y_bot = inner.bottom() - i as f32 * (seg_h + gap);
                    let sr = Rect::from_min_max(
                        pos2(inner.left(), y_bot - seg_h),
                        pos2(inner.right(), y_bot),
                    );
                    let seg_db = -60.0 + frac * 60.0;
                    let base_col = if seg_db > -3.0 {
                        p.rose
                    } else if seg_db > -12.0 {
                        p.amber
                    } else {
                        p.emerald
                    };
                    let lit = frac <= norm;
                    let fill = if lit {
                        base_col
                    } else {
                        base_col.gamma_multiply(if p.is_dark { 0.13 } else { 0.11 })
                    };
                    painter.rect_filled(sr, CornerRadius::same(1), fill);
                }

                // Peak-hold marker line
                if peak_norm > 0.02 {
                    let py = egui::lerp(inner.bottom()..=inner.top(), peak_norm);
                    let pcol = if peak_db > -3.0 {
                        p.rose
                    } else if peak_db > -12.0 {
                        p.amber
                    } else {
                        p.text_primary
                    };
                    painter.line_segment(
                        [pos2(inner.left(), py), pos2(inner.right(), py)],
                        Stroke::new(2.0_f32, pcol),
                    );
                }

                // Crisp right-side dB ticks (-60..0)
                for (db, txt) in [
                    (0.0f32, "0"),
                    (-6.0, "-6"),
                    (-12.0, "-12"),
                    (-24.0, "-24"),
                    (-48.0, "-48"),
                    (-60.0, "-60"),
                ] {
                    let f = (db + 60.0) / 60.0;
                    let y = egui::lerp(inner.bottom()..=inner.top(), f);
                    painter.text(
                        pos2(bar_rect.right() + 4.0, y),
                        egui::Align2::LEFT_CENTER,
                        txt,
                        egui::FontId::monospace(8.5),
                        p.text_muted.gamma_multiply(0.8),
                    );
                }
            }
        },
    );
}

/// Top-down Compressor Gain Reduction (GR) vertical bar (`0` to `-24 dB`).
pub fn gain_reduction_meter(ui: &mut Ui, p: &StudioPalette, gr_db: f32, height: f32) {
    let clamped = gr_db.clamp(0.0, 24.0);
    let norm = clamped / 24.0;

    let col_w = 34.0;
    ui.allocate_ui_with_layout(
        Vec2::new(col_w, height + 32.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, height), Sense::hover());
            if ui.is_rect_visible(rect) {
                let painter = ui.painter();
                painter.rect(
                    rect,
                    CornerRadius::same(3),
                    p.chrome_bg,
                    Stroke::new(1.0_f32, p.border),
                    StrokeKind::Inside,
                );
                let inner = rect.shrink(2.0);
                if norm > 0.01 {
                    let fill_h = inner.height() * norm;
                    let fill = Rect::from_min_size(inner.min, Vec2::new(inner.width(), fill_h));
                    painter.rect_filled(fill, CornerRadius::same(2), p.amber);
                }
            }
            ui.add_space(3.0);
            ui.label(
                RichText::new(if clamped < 0.1 {
                    "0.0".to_string()
                } else {
                    format!("-{clamped:.1}")
                })
                .monospace()
                .size(9.5)
                .color(if clamped >= 0.5 {
                    p.amber
                } else {
                    p.text_muted
                }),
            );
            ui.label(RichText::new("GR").size(9.0).color(p.text_muted));
        },
    );
}

/// Tactile drag-up/down rotary dial for Voice FX rack (double-click to reset).
#[allow(clippy::too_many_arguments)]
pub fn rotary_knob(
    ui: &mut Ui,
    p: &StudioPalette,
    value: &mut f32,
    range: RangeInclusive<f32>,
    default_val: f32,
    label: &str,
    unit: &str,
    size: f32,
) -> bool {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1e-4);
    let mut changed = false;

    let col_w = size.max(70.0);
    ui.allocate_ui_with_layout(
        Vec2::new(col_w, size + 36.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());

            if resp.double_clicked() {
                *value = default_val;
                changed = true;
            } else if resp.dragged() {
                let dy = -resp.drag_delta().y;
                if dy.abs() > 0.01 {
                    let speed = if ui.input(|i| i.modifiers.shift) {
                        0.0018
                    } else {
                        0.0055
                    };
                    let norm = ((*value - min) / span + dy * speed).clamp(0.0, 1.0);
                    *value = min + norm * span;
                    changed = true;
                }
            }

            if ui.is_rect_visible(rect) {
                let painter = ui.painter();
                let c = rect.center();
                let outer_r = size * 0.45;
                let cap_r = size * 0.33;

                // 270-degree sweep from bottom-left (135 deg) clockwise to bottom-right (405 deg)
                let start_ang = PI * 0.75;
                let sweep = PI * 1.5;
                let norm = ((*value - min) / span).clamp(0.0, 1.0);
                let cur_ang = start_ang + norm * sweep;

                // Background arc track
                let bg_pts: Vec<Pos2> = (0..=28)
                    .map(|i| {
                        let a = start_ang + (i as f32 / 28.0) * sweep;
                        pos2(c.x + outer_r * a.cos(), c.y + outer_r * a.sin())
                    })
                    .collect();
                painter.add(egui::Shape::line(bg_pts, Stroke::new(3.0_f32, p.border)));

                // Active glowing accent arc
                let active_segs = ((norm * 28.0).ceil() as usize).max(1);
                if norm > 0.005 {
                    let fg_pts: Vec<Pos2> = (0..=active_segs)
                        .map(|i| {
                            let a = start_ang + (i as f32 / active_segs as f32) * (norm * sweep);
                            pos2(c.x + outer_r * a.cos(), c.y + outer_r * a.sin())
                        })
                        .collect();
                    painter.add(egui::Shape::line(fg_pts, Stroke::new(3.0_f32, p.accent)));
                }

                // Inner machined dial cap
                let cap_fill = if resp.dragged() {
                    p.hover_bg
                } else if resp.hovered() {
                    p.surface_bg
                } else {
                    p.chrome_bg
                };
                painter.circle_filled(c, cap_r, cap_fill);
                painter.circle_stroke(
                    c,
                    cap_r,
                    Stroke::new(
                        1.0_f32,
                        if resp.hovered() || resp.dragged() {
                            p.accent
                        } else {
                            p.border
                        },
                    ),
                );

                // Indicator line from inner center to dial edge
                let p0 = pos2(
                    c.x + cap_r * 0.30 * cur_ang.cos(),
                    c.y + cap_r * 0.30 * cur_ang.sin(),
                );
                let p1 = pos2(
                    c.x + cap_r * 0.85 * cur_ang.cos(),
                    c.y + cap_r * 0.85 * cur_ang.sin(),
                );
                painter.line_segment(
                    [p0, p1],
                    Stroke::new(
                        2.0_f32,
                        if resp.dragged() {
                            p.accent_hover
                        } else {
                            p.text_primary
                        },
                    ),
                );
            }

            ui.add_space(2.0);
            let formatted = match unit {
                "dB" => format!("{:+.1} dB", *value),
                ":1" => format!("{:.1}:1", *value),
                "Hz" | "ms" => format!("{:.0} {unit}", *value),
                _ => format!("{:.1}{unit}", *value),
            };
            ui.label(
                RichText::new(formatted)
                    .monospace()
                    .size(11.0)
                    .color(p.text_primary),
            );
            ui.label(RichText::new(label).size(10.8).color(p.text_muted));
        },
    );

    changed
}

/// Real-time mirrored painter-based waveform / audio scope.
pub fn waveform_scope(ui: &mut Ui, p: &StudioPalette, samples: &[f32], muted: bool, height: f32) {
    let w = ui.available_width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());

    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(8),
        p.chrome_bg,
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );

    let inner = rect.shrink2(Vec2::new(10.0, 8.0));
    let mid_y = inner.center().y;

    // Subtle reference lines
    for frac in [-0.5f32, 0.0, 0.5] {
        let y = mid_y + frac * inner.height() * 0.5;
        let col = if frac == 0.0 {
            p.border
        } else {
            p.border_subtle
        };
        painter.line_segment(
            [pos2(inner.left(), y), pos2(inner.right(), y)],
            Stroke::new(1.0_f32, col),
        );
    }

    if samples.is_empty() {
        return;
    }

    let n = samples.len();
    let step = inner.width() / n as f32;
    let bar_w = (step * 0.62).clamp(2.0, 6.0);
    let max_half = inner.height() * 0.46;

    for (i, &raw) in samples.iter().enumerate() {
        let amp = if muted { 0.0 } else { raw.clamp(0.0, 1.0) };
        // Slight perceptual lift for quiet speech visibility
        let shaped = amp.powf(0.65);
        let half_h = (shaped * max_half).max(1.5);
        let x = inner.left() + (i as f32 + 0.5) * step;

        let col = if muted {
            p.text_muted.gamma_multiply(0.22)
        } else if amp > 0.85 {
            p.rose
        } else if amp > 0.55 {
            p.amber
        } else if amp > 0.02 {
            p.accent
        } else {
            p.border
        };

        let bar = Rect::from_min_max(
            pos2(x - bar_w * 0.5, mid_y - half_h),
            pos2(x + bar_w * 0.5, mid_y + half_h),
        );
        painter.rect_filled(bar, CornerRadius::same(2), col);
    }
}

/// Clickable mini-rack signal chain node (`[Mic] → [HPF] → [Gate] → [EQ] → ...`).
pub fn signal_chain_node(
    ui: &mut Ui,
    p: &StudioPalette,
    name: &str,
    enabled: &mut bool,
    active_led: bool,
    toggleable: bool,
) -> bool {
    let mut changed = false;
    let galley = ui.painter().layout_no_wrap(
        name.to_string(),
        egui::FontId::proportional(11.5),
        if *enabled {
            p.text_primary
        } else {
            p.text_muted
        },
    );
    let w = (galley.size().x + 28.0).max(58.0);
    let h = 28.0;
    let sense = if toggleable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), sense);

    if toggleable && resp.clicked() {
        *enabled = !*enabled;
        changed = true;
    }

    if ui.is_rect_visible(rect) {
        let fill = if *enabled {
            if resp.hovered() && toggleable {
                p.hover_bg
            } else {
                p.surface_bg
            }
        } else {
            p.chrome_bg
        };
        let border = if *enabled {
            if resp.hovered() && toggleable {
                p.accent
            } else {
                p.accent.gamma_multiply(0.45)
            }
        } else {
            p.border
        };

        ui.painter().rect(
            rect,
            CornerRadius::same(6),
            fill,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );

        let led_col = if !*enabled {
            p.border
        } else if active_led {
            p.emerald
        } else {
            p.accent
        };
        ui.painter()
            .circle_filled(pos2(rect.left() + 11.0, rect.center().y), 3.2, led_col);

        ui.painter().galley(
            pos2(rect.left() + 20.0, rect.center().y - galley.size().y * 0.5),
            galley,
            if *enabled {
                p.text_primary
            } else {
                p.text_muted
            },
        );
    }
    changed
}

/// Clean filled-area latency/jitter sparkline graph for Diagnostics.
pub fn sparkline_graph(
    ui: &mut Ui,
    p: &StudioPalette,
    samples: &[f32],
    ceiling: f32,
    color: Color32,
    unit: &str,
    height: f32,
) {
    let w = ui.available_width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(8),
        p.chrome_bg,
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );

    let inner = rect.shrink2(Vec2::new(10.0, 10.0));
    for frac in [0.25f32, 0.5, 0.75] {
        let y = inner.top() + inner.height() * frac;
        painter.line_segment(
            [pos2(inner.left(), y), pos2(inner.right(), y)],
            Stroke::new(1.0_f32, p.border_subtle),
        );
    }

    if samples.len() < 2 {
        return;
    }

    let max_val = samples.iter().copied().fold(ceiling, f32::max).max(1.0);
    let n = samples.len();
    let pts: Vec<Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let x = inner.left() + (i as f32 / (n - 1) as f32) * inner.width();
            let norm = (v / max_val).clamp(0.0, 1.0);
            pos2(x, inner.bottom() - norm * inner.height())
        })
        .collect();

    let fill_col = color.gamma_multiply(if p.is_dark { 0.16 } else { 0.12 });
    for pair in pts.windows(2) {
        let quad = vec![
            pair[0],
            pair[1],
            pos2(pair[1].x, inner.bottom()),
            pos2(pair[0].x, inner.bottom()),
        ];
        painter.add(egui::Shape::convex_polygon(quad, fill_col, Stroke::NONE));
    }
    painter.add(egui::Shape::line(pts.clone(), Stroke::new(2.0_f32, color)));
    if let Some(&last) = pts.last() {
        painter.circle_filled(last, 3.2, color);
    }

    painter.text(
        pos2(inner.right() - 2.0, inner.top() - 2.0),
        egui::Align2::RIGHT_TOP,
        format!("peak {max_val:.1} {unit}"),
        egui::FontId::monospace(10.0),
        p.text_muted,
    );
}
