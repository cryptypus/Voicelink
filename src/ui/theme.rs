use egui::{Color32, Context, Frame, Margin, Stroke, Visuals};
pub const BG: Color32 = Color32::from_rgb(9, 9, 11);
pub const CARD: Color32 = Color32::from_rgb(17, 17, 20);
pub const LINE: Color32 = Color32::from_rgb(29, 29, 34);
pub const BLUE: Color32 = Color32::from_rgb(0, 120, 212);
pub const GREEN: Color32 = Color32::from_rgb(16, 185, 129);
pub const ROSE: Color32 = Color32::from_rgb(239, 68, 68);
pub const SOFT: Color32 = Color32::from_rgb(162, 162, 175);
pub fn apply(ctx: &Context) {
    let mut v = Visuals::dark();
    v.panel_fill = Color32::BLACK;
    v.window_fill = CARD;
    v.extreme_bg_color = BG;
    v.selection.bg_fill = BLUE;
    v.widgets.inactive.weak_bg_fill = LINE;
    v.widgets.hovered.weak_bg_fill = Color32::from_gray(49);
    v.widgets.noninteractive.fg_stroke.color = Color32::from_gray(230);
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(9., 9.);
        s.spacing.button_padding = egui::vec2(12., 8.);
        s.spacing.interact_size.y = 30.;
        s.visuals.slider_trailing_fill = true;
    });
}
pub fn card() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, LINE))
        .corner_radius(16)
        .inner_margin(Margin::same(22))
}
