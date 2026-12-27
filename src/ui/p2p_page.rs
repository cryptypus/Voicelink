use crate::config::{CodecMode, P2pCallRole, ScreenFpsPreset, ScreenResPreset};
use crate::crypto::generate_passphrase;
use crate::network::BannerLevel;
use crate::p2p_call::{
    build_invite_link, parse_invite_link, HotkeyRecordResult, P2pCallState, SignalQuality,
};
use crate::screen::{
    list_capturable_windows, list_monitors, CaptureTarget, DecodedStreamFrame, MonitorInfo,
    ScreenStreamSettings, WindowInfo,
};
use crate::ui::icons::{icon_widget, paint_icon, FluentIcon};
use crate::ui::theme::{
    card_divider, icon_button, section_label, segmented_control, studio_banner, StudioPalette,
};
use crate::ui::widgets::toggle_switch;
use crate::ui::VoiceLinkApp;
use crate::upnp::UpnpManager;
use egui::{
    pos2, Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Layout, Margin, Order, Pos2,
    Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, UiBuilder, Vec2,
};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockPopover {
    InputMenu,
    OutputMenu,
    ScreenShare,
    VoiceSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenSourceTab {
    Displays,
    CustomWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeySlot {
    Ptt,
    Mute,
}

pub struct P2pUiState {
    pub passphrase: Zeroizing<String>,
    pub show_passphrase: bool,
    pub port_input: String,
    pub copied_feedback: Option<(String, Instant)>,
    pub active_popover: Option<DockPopover>,
    pub recording_hotkey: Option<HotkeySlot>,
    pub show_advanced: bool,
    pub smooth_local_vu: f32,
    pub smooth_peer_vu: f32,
    pub smooth_vad_db: f32,

    // Encrypted Screen Share UI state
    pub screen_source_tab: ScreenSourceTab,
    pub selected_target: CaptureTarget,
    pub cached_monitors: Vec<MonitorInfo>,
    pub cached_windows: Vec<WindowInfo>,
    pub window_filter: String,
    pub stage_focus_mode: bool,
    pub stage_popout: bool,
    pub prefer_self_preview: bool,
    pub peer_stream_tex: Option<(u32, TextureHandle)>,
    pub self_preview_tex: Option<(u32, TextureHandle)>,
}

impl P2pUiState {
    pub fn new(initial_port: u16) -> Self {
        Self {
            passphrase: Zeroizing::new(String::new()),
            show_passphrase: false,
            port_input: initial_port.to_string(),
            copied_feedback: None,
            active_popover: None,
            recording_hotkey: None,
            show_advanced: false,
            smooth_local_vu: 0.0,
            smooth_peer_vu: 0.0,
            smooth_vad_db: -60.0,
            screen_source_tab: ScreenSourceTab::Displays,
            selected_target: CaptureTarget::default(),
            cached_monitors: list_monitors(),
            cached_windows: Vec::new(),
            window_filter: String::new(),
            stage_focus_mode: false,
            stage_popout: false,
            prefer_self_preview: false,
            peer_stream_tex: None,
            self_preview_tex: None,
        }
    }

    pub fn refresh_capture_sources(&mut self, exclude_hwnd: Option<usize>) {
        self.cached_monitors = list_monitors();
        self.cached_windows = list_capturable_windows(exclude_hwnd);
    }

    pub fn set_copied(&mut self, msg: impl Into<String>) {
        self.copied_feedback = Some((msg.into(), Instant::now()));
    }

    pub fn copied_message(&mut self) -> Option<&str> {
        if let Some((_, at)) = &self.copied_feedback {
            if at.elapsed() > Duration::from_secs(2) {
                self.copied_feedback = None;
            }
        }
        self.copied_feedback.as_ref().map(|(s, _)| s.as_str())
    }
}

/// Smooth live P2P meters and poll global hotkeys / keybind recorder every frame.
pub fn tick_p2p_ui(app: &mut VoiceLinkApp, ctx: &egui::Context, dt: f32) {
    if let Some(slot) = app.p2p_ui.recording_hotkey {
        match app.p2p_hotkeys.poll_recording(ctx) {
            HotkeyRecordResult::Listening => {}
            HotkeyRecordResult::Cancelled => {
                app.p2p_ui.recording_hotkey = None;
            }
            HotkeyRecordResult::Captured(binding) => {
                match slot {
                    HotkeySlot::Ptt => app.config.p2p_call.ptt_hotkey = binding,
                    HotkeySlot::Mute => app.config.p2p_call.mute_hotkey = Some(binding),
                }
                app.p2p_ui.recording_hotkey = None;
                app.save_config_quiet();
            }
        }
    } else if app.p2p_ui.active_popover.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape))
    {
        app.p2p_ui.active_popover = None;
    }

    let active_for_hotkeys = app.p2p_call.is_active() || app.p2p_call.mic_test.is_running();
    app.p2p_hotkeys.poll_call_hotkeys(
        ctx,
        &app.config.p2p_call,
        &app.p2p_call.live,
        active_for_hotkeys,
        app.p2p_ui.recording_hotkey.is_some(),
    );

    let target_local = app.p2p_call.live.local_vu();
    let target_peer = app.p2p_call.live.peer_vu();
    let target_db = app.p2p_call.live.local_level_db();

    let step = |cur: &mut f32, target: f32, decay: f32| {
        if target > *cur {
            *cur = *cur + (target - *cur) * (dt * 24.0).clamp(0.15, 1.0);
        } else {
            *cur = (*cur - dt * decay).max(target);
        }
    };
    step(&mut app.p2p_ui.smooth_local_vu, target_local, 1.8);
    step(&mut app.p2p_ui.smooth_peer_vu, target_peer, 1.8);

    if target_db > app.p2p_ui.smooth_vad_db {
        app.p2p_ui.smooth_vad_db = target_db;
    } else {
        app.p2p_ui.smooth_vad_db = (app.p2p_ui.smooth_vad_db - dt * 42.0)
            .max(target_db)
            .max(-60.0);
    }
}

/// Top-level renderer for the dedicated **P2P Call** tab.
pub fn render_p2p_page(app: &mut VoiceLinkApp, ui: &mut Ui, p: &StudioPalette) {
    if let Some(banner) = app.p2p_call.banner() {
        if studio_banner(ui, p, &banner.level, &banner.message) {
            app.p2p_call.clear_banner();
        }
        ui.add_space(10.0);
    }
    if let Some(screen_err) = app.p2p_call.live.screen.last_error() {
        if studio_banner(ui, p, &BannerLevel::Warning, &screen_err) {
            app.p2p_call.live.screen.clear_error();
        }
        ui.add_space(10.0);
    }

    match app.p2p_call.state() {
        P2pCallState::Idle => {
            app.p2p_ui.active_popover = None;
            app.p2p_ui.stage_focus_mode = false;
            app.p2p_ui.stage_popout = false;
            app.p2p_ui.peer_stream_tex = None;
            app.p2p_ui.self_preview_tex = None;
            egui::ScrollArea::vertical()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    render_lobby_view(app, ui, p);
                });
        }
        state => {
            render_discord_call_stage(app, ui, p, &state);
        }
    }
}

// ============================================================================
// 1. CLEAN PRE-CALL LOBBY (SPACIOUS AUDIO PICKERS + QUICK PTT + ZERO CLUTTER)
// ============================================================================

fn render_lobby_view(app: &mut VoiceLinkApp, ui: &mut Ui, p: &StudioPalette) {
    let ts = app.tailscale.snapshot();
    let lan_ip = UpnpManager::local_lan_ip_string();
    let v6_ip = UpnpManager::local_global_ipv6();
    let ts_ip = ts.self_ipv4.map(|ip| ip.to_string());

    let avail_w = ui.available_width();
    let col_w = avail_w.clamp(340.0, 580.0);
    let side_pad = ((avail_w - col_w) * 0.5).max(0.0);
    let top_pad = ((ui.available_height() - 590.0) * 0.25).clamp(6.0, 32.0);

    ui.add_space(top_pad);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if side_pad > 0.0 {
            ui.add_space(side_pad);
        }

        ui.allocate_ui_with_layout(Vec2::new(col_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
            ui.set_width(col_w);
            let inner_w = (col_w - 48.0).max(280.0);

            Frame::new()
                .fill(p.card_bg)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::symmetric(24, 20))
                .show(ui, |ui| {
                    ui.set_width(inner_w);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

                    // 1. Header
                    ui.horizontal(|ui| {
                        let (badge_r, _) =
                            ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                        ui.painter()
                            .circle_filled(badge_r.center(), 18.0, p.emerald_soft);
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(badge_r.center(), Vec2::splat(16.0)),
                            FluentIcon::Phone,
                            p.emerald,
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new("Voice Call")
                                    .size(17.5)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new("Private encrypted voice call with a friend")
                                    .size(11.8)
                                    .color(p.text_muted),
                            );
                        });
                    });

                    // 2. Full-Width Start Call / Join Call Switcher
                    Frame::new()
                        .fill(p.chrome_bg)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::same(3))
                        .show(ui, |ui| {
                            let tab_gap = 4.0;
                            let tab_w = ((inner_w - 6.0 - tab_gap) * 0.5).max(100.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = tab_gap;
                                for (role_opt, label) in [
                                    (P2pCallRole::Host, "Start a Call"),
                                    (P2pCallRole::Join, "Join a Call"),
                                ] {
                                    let active = app.config.p2p_call.role == role_opt;
                                    let fill = if active {
                                        p.accent
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    let fg = if active { Color32::WHITE } else { p.text_muted };
                                    let resp = ui.add(
                                        egui::Button::new(
                                            RichText::new(label).size(12.8).strong().color(fg),
                                        )
                                        .fill(fill)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::new(tab_w, 30.0)),
                                    );
                                    if resp.clicked() && !active {
                                        app.config.p2p_call.role = role_opt;
                                        app.save_config_quiet();
                                    }
                                }
                            });
                        });

                    // 3. Your Name
                    ui.label(RichText::new("Your Name").size(11.8).color(p.text_muted));
                    let name_resp = ui.add_sized(
                        Vec2::new(inner_w, 32.0),
                        egui::TextEdit::singleline(&mut app.config.p2p_call.display_name)
                            .hint_text("Enter your name...")
                            .char_limit(32),
                    );
                    if name_resp.changed() {
                        app.save_config_quiet();
                    }

                    // 4. Join Mode: Invite Link / Friend's Address
                    if app.config.p2p_call.role == P2pCallRole::Join {
                        ui.label(
                            RichText::new("Invite Link or Friend's Address")
                                .size(11.8)
                                .color(p.text_muted),
                        );
                        ui.horizontal(|ui| {
                            let paste_w = 72.0;
                            let gap = 8.0;
                            let edit_w = (inner_w - paste_w - gap).max(140.0);
                            ui.spacing_mut().item_spacing.x = gap;

                            let resp = ui.add_sized(
                                Vec2::new(edit_w, 32.0),
                                egui::TextEdit::singleline(&mut app.config.p2p_call.target_address)
                                    .hint_text("Paste invite link or friend's IP..."),
                            );
                            if resp.changed() {
                                if app
                                    .config
                                    .p2p_call
                                    .target_address
                                    .trim()
                                    .to_ascii_lowercase()
                                    .starts_with("voicelink://")
                                {
                                    let raw = app.config.p2p_call.target_address.clone();
                                    apply_parsed_invite(app, &raw);
                                } else {
                                    app.save_config_quiet();
                                }
                            }

                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Paste").size(12.2).color(p.text_primary),
                                    )
                                    .fill(p.surface_bg)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(7))
                                    .min_size(Vec2::new(paste_w, 32.0)),
                                )
                                .on_hover_text("Paste invite link from clipboard")
                                .clicked()
                            {
                                paste_invite_from_clipboard(app);
                            }
                        });

                        if ts.running && !ts.peers.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                for peer in ts.peers.iter().take(6) {
                                    if let Some(ip4) = peer.ipv4 {
                                        let dot =
                                            if peer.online { p.emerald } else { p.text_muted };
                                        if quick_chip(ui, p, dot, &peer.hostname) {
                                            app.config.p2p_call.target_address = ip4.to_string();
                                            app.save_config_quiet();
                                        }
                                    }
                                }
                            });
                        }
                    }

                    // 5. Room Secret Code
                    ui.allocate_ui_with_layout(
                        Vec2::new(inner_w, 18.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new("Room Secret Code")
                                    .size(11.8)
                                    .color(p.text_muted),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Generate").size(11.3).color(p.accent),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    *app.p2p_ui.passphrase = generate_passphrase();
                                }
                            });
                        },
                    );

                    ui.horizontal(|ui| {
                        let eye_w = 34.0;
                        let gap = 8.0;
                        let field_w = (inner_w - eye_w - gap).max(160.0);
                        ui.spacing_mut().item_spacing.x = gap;

                        ui.add_sized(
                            Vec2::new(field_w, 32.0),
                            egui::TextEdit::singleline(&mut *app.p2p_ui.passphrase)
                                .password(!app.p2p_ui.show_passphrase)
                                .hint_text("Both friends type the same secret code..."),
                        );
                        let eye = if app.p2p_ui.show_passphrase {
                            FluentIcon::EyeOff
                        } else {
                            FluentIcon::Eye
                        };
                        let (er, eresp) =
                            ui.allocate_exact_size(Vec2::new(eye_w, 32.0), Sense::click());
                        if ui.is_rect_visible(er) {
                            ui.painter().rect(
                                er,
                                CornerRadius::same(7),
                                if eresp.hovered() {
                                    p.hover_bg
                                } else {
                                    p.surface_bg
                                },
                                Stroke::new(1.0_f32, p.border),
                                StrokeKind::Inside,
                            );
                            paint_icon(
                                ui.painter(),
                                Rect::from_center_size(er.center(), Vec2::splat(15.0)),
                                eye,
                                p.text_muted,
                            );
                        }
                        if eresp.on_hover_text("Show or hide code").clicked() {
                            app.p2p_ui.show_passphrase = !app.p2p_ui.show_passphrase;
                        }
                    });

                    // Host quick-share strip
                    if app.config.p2p_call.role == P2pCallRole::Host {
                        ui.horizontal_wrapped(|ui| {
                            let port = app.config.p2p_call.port;
                            let best_host = ts_ip.as_deref().unwrap_or(lan_ip.as_str());

                            if icon_button(ui, p, FluentIcon::Copy, "Copy Invite Link", false)
                                .clicked()
                            {
                                let link = build_invite_link(best_host, port);
                                ui.ctx().copy_text(link);
                                app.p2p_ui.set_copied("Invite copied!");
                            }

                            if quick_chip(ui, p, p.accent, &format!("LAN {lan_ip}")) {
                                ui.ctx().copy_text(format!("{lan_ip}:{port}"));
                                app.p2p_ui.set_copied("LAN IP copied!");
                            }
                            if let Some(ref ts4) = ts_ip {
                                if quick_chip(ui, p, p.emerald, &format!("Tailscale {ts4}")) {
                                    ui.ctx().copy_text(format!("{ts4}:{port}"));
                                    app.p2p_ui.set_copied("Tailscale IP copied!");
                                }
                            }
                            if let Some(v6) = v6_ip {
                                if quick_chip(ui, p, p.emerald, "Copy IPv6") {
                                    ui.ctx().copy_text(format!("[{v6}]:{port}"));
                                    app.p2p_ui.set_copied("IPv6 copied!");
                                }
                            }
                            if let Some(msg) = app.p2p_ui.copied_message() {
                                ui.label(RichText::new(msg).size(11.3).strong().color(p.emerald));
                            }
                        });
                    }

                    // 6. Clean Recessed Voice & Audio Setup Sub-Card (Full-Width Readable Pickers!)
                    ui.add_space(2.0);
                    Frame::new()
                        .fill(p.chrome_bg)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            let sub_w = (inner_w - 28.0).max(240.0);
                            ui.set_width(sub_w);
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

                            // Header: AUDIO & VOICE + Refresh + Options
                            ui.allocate_ui_with_layout(
                                Vec2::new(sub_w, 24.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    section_label(ui, p, "Audio & Voice");
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let adv_lbl = if app.p2p_ui.show_advanced {
                                            "Hide Options"
                                        } else {
                                            "Options"
                                        };
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(adv_lbl)
                                                        .size(11.2)
                                                        .color(p.text_muted),
                                                )
                                                .frame(false),
                                            )
                                            .clicked()
                                        {
                                            app.p2p_ui.show_advanced = !app.p2p_ui.show_advanced;
                                        }

                                        if icon_button(ui, p, FluentIcon::Refresh, "Refresh", false)
                                            .clicked()
                                        {
                                            app.refresh_audio_devices();
                                        }
                                    });
                                },
                            );

                            // Full-width Microphone Picker Row (readable full device name!)
                            let label_w = 104.0;
                            let combo_w = (sub_w - label_w - 10.0).max(160.0);

                            ui.allocate_ui_with_layout(
                                Vec2::new(sub_w, 28.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(label_w, 28.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            icon_widget(
                                                ui,
                                                FluentIcon::Microphone,
                                                13.5,
                                                p.text_muted,
                                            );
                                            ui.label(
                                                RichText::new("Microphone")
                                                    .size(12.0)
                                                    .color(p.text_primary),
                                            );
                                        },
                                    );
                                    let sel_in =
                                        app.config.p2p_call.input_device.clone().unwrap_or_else(
                                            || "System Default Microphone".to_string(),
                                        );
                                    let mut changed = false;
                                    egui::ComboBox::from_id_salt("p2p_lobby_in")
                                        .selected_text(truncate_end(&sel_in, 42))
                                        .width(combo_w)
                                        .show_ui(ui, |ui| {
                                            if ui
                                                .selectable_label(
                                                    app.config.p2p_call.input_device.is_none(),
                                                    "System Default Microphone",
                                                )
                                                .clicked()
                                            {
                                                app.config.p2p_call.input_device = None;
                                                changed = true;
                                            }
                                            for dev in &app.input_devices {
                                                let is_sel =
                                                    app.config.p2p_call.input_device.as_deref()
                                                        == Some(dev.name.as_str());
                                                let lbl = if dev.is_default {
                                                    format!("{} (Default)", dev.name)
                                                } else {
                                                    dev.name.clone()
                                                };
                                                if ui.selectable_label(is_sel, lbl).clicked() {
                                                    app.config.p2p_call.input_device =
                                                        Some(dev.name.clone());
                                                    changed = true;
                                                }
                                            }
                                        });
                                    if changed {
                                        app.save_config_quiet();
                                        if let Err(e) =
                                            app.p2p_call.mic_test.restart_if_devices_changed(
                                                &app.config.p2p_call.input_device,
                                                &app.config.p2p_call.output_device,
                                                std::sync::Arc::clone(&app.p2p_call.live),
                                            )
                                        {
                                            app.p2p_call.set_banner(BannerLevel::Error, e);
                                        }
                                    }
                                },
                            );

                            // Full-width Headphones / Speakers Picker Row
                            ui.allocate_ui_with_layout(
                                Vec2::new(sub_w, 28.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(label_w, 28.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            icon_widget(
                                                ui,
                                                FluentIcon::Headphones,
                                                13.5,
                                                p.text_muted,
                                            );
                                            ui.label(
                                                RichText::new("Headphones")
                                                    .size(12.0)
                                                    .color(p.text_primary),
                                            );
                                        },
                                    );
                                    let sel_out =
                                        app.config.p2p_call.output_device.clone().unwrap_or_else(
                                            || "System Default Speakers / Headphones".to_string(),
                                        );
                                    let mut changed = false;
                                    egui::ComboBox::from_id_salt("p2p_lobby_out")
                                        .selected_text(truncate_end(&sel_out, 42))
                                        .width(combo_w)
                                        .show_ui(ui, |ui| {
                                            if ui
                                                .selectable_label(
                                                    app.config.p2p_call.output_device.is_none(),
                                                    "System Default Speakers / Headphones",
                                                )
                                                .clicked()
                                            {
                                                app.config.p2p_call.output_device = None;
                                                changed = true;
                                            }
                                            for dev in &app.output_devices {
                                                let is_sel =
                                                    app.config.p2p_call.output_device.as_deref()
                                                        == Some(dev.name.as_str());
                                                let lbl = if dev.is_default {
                                                    format!("{} (Default)", dev.name)
                                                } else {
                                                    dev.name.clone()
                                                };
                                                if ui.selectable_label(is_sel, lbl).clicked() {
                                                    app.config.p2p_call.output_device =
                                                        Some(dev.name.clone());
                                                    changed = true;
                                                }
                                            }
                                        });
                                    if changed {
                                        app.save_config_quiet();
                                        if let Err(e) =
                                            app.p2p_call.mic_test.restart_if_devices_changed(
                                                &app.config.p2p_call.input_device,
                                                &app.config.p2p_call.output_device,
                                                std::sync::Arc::clone(&app.p2p_call.live),
                                            )
                                        {
                                            app.p2p_call.set_banner(BannerLevel::Error, e);
                                        }
                                    }
                                },
                            );

                            // Input Mode (Open Mic vs Push-to-Talk + Inline Keycap) + Check Mic
                            ui.allocate_ui_with_layout(
                                Vec2::new(sub_w, 30.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    let mut use_ptt = app.config.p2p_call.use_ptt;
                                    if segmented_control(
                                        ui,
                                        p,
                                        &[(false, "Open Mic"), (true, "Push-to-Talk")],
                                        &mut use_ptt,
                                        true,
                                    ) {
                                        app.config.p2p_call.use_ptt = use_ptt;
                                        app.p2p_call.live.use_ptt.store(use_ptt, Ordering::Relaxed);
                                        app.save_config_quiet();
                                    }

                                    if app.config.p2p_call.use_ptt {
                                        let rec =
                                            app.p2p_ui.recording_hotkey == Some(HotkeySlot::Ptt);
                                        let lbl = if rec {
                                            "Press key...".to_string()
                                        } else {
                                            format!("[{}]", app.config.p2p_call.ptt_hotkey.label)
                                        };
                                        let resp = ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(lbl)
                                                        .monospace()
                                                        .size(11.5)
                                                        .strong()
                                                        .color(if rec {
                                                            p.amber
                                                        } else {
                                                            p.accent
                                                        }),
                                                )
                                                .fill(if rec {
                                                    p.amber_soft
                                                } else {
                                                    p.accent_soft
                                                })
                                                .stroke(Stroke::new(
                                                    1.0_f32,
                                                    if rec { p.amber } else { p.accent },
                                                ))
                                                .corner_radius(CornerRadius::same(6))
                                                .min_size(Vec2::new(62.0, 26.0)),
                                            )
                                            .on_hover_text("Click to rebind Push-to-Talk key");
                                        if resp.clicked() {
                                            if rec {
                                                app.p2p_ui.recording_hotkey = None;
                                            } else {
                                                app.p2p_hotkeys.begin_recording();
                                                app.p2p_ui.recording_hotkey = Some(HotkeySlot::Ptt);
                                            }
                                        }
                                    }

                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let testing = app.p2p_call.mic_test.is_running();
                                        if icon_button(
                                            ui,
                                            p,
                                            FluentIcon::Microphone,
                                            if testing { "Stop Check" } else { "Check Mic" },
                                            testing,
                                        )
                                        .clicked()
                                        {
                                            if testing {
                                                app.p2p_call.mic_test.stop();
                                            } else {
                                                app.p2p_call
                                                    .live
                                                    .sync_from_config(&app.config.p2p_call);
                                                if let Err(e) = app.p2p_call.mic_test.start(
                                                    app.config.p2p_call.input_device.clone(),
                                                    app.config.p2p_call.output_device.clone(),
                                                    std::sync::Arc::clone(&app.p2p_call.live),
                                                ) {
                                                    app.p2p_call.set_banner(BannerLevel::Error, e);
                                                }
                                            }
                                        }
                                    });
                                },
                            );

                            // Live Mic Check Bar when testing
                            if app.p2p_call.mic_test.is_running() {
                                ui.horizontal(|ui| {
                                    let mut hear = app.p2p_call.mic_test.loopback();
                                    if ui.checkbox(&mut hear, "Hear myself").changed() {
                                        app.p2p_call.mic_test.set_loopback(hear);
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let speaking = app
                                            .p2p_call
                                            .live
                                            .local_speaking
                                            .load(Ordering::Relaxed);
                                        ui.label(
                                            RichText::new(if speaking {
                                                "Voice detected"
                                            } else {
                                                "Speak to test..."
                                            })
                                            .size(11.0)
                                            .color(if speaking { p.emerald } else { p.text_muted }),
                                        );
                                    });
                                });
                                render_vad_sensitivity_bar(app, ui, p, true);
                            }

                            // Collapsible Advanced Options (Port & Codec)
                            if app.p2p_ui.show_advanced {
                                card_divider(ui, p);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(sub_w, 28.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new("Port").size(11.5).color(p.text_muted),
                                        );
                                        let port_resp = ui.add_sized(
                                            Vec2::new(66.0, 26.0),
                                            egui::TextEdit::singleline(&mut app.p2p_ui.port_input),
                                        );
                                        if port_resp.changed() {
                                            if let Ok(pnum) =
                                                app.p2p_ui.port_input.trim().parse::<u16>()
                                            {
                                                if pnum >= 1024 {
                                                    app.config.p2p_call.port = pnum;
                                                    app.save_config_quiet();
                                                }
                                            }
                                        }
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                let mut codec = if app.config.p2p_call.use_opus {
                                                    CodecMode::Opus
                                                } else {
                                                    CodecMode::Pcm16
                                                };
                                                if segmented_control(
                                                    ui,
                                                    p,
                                                    &[
                                                        (CodecMode::Opus, "Opus"),
                                                        (CodecMode::Pcm16, "PCM"),
                                                    ],
                                                    &mut codec,
                                                    true,
                                                ) {
                                                    app.config.p2p_call.use_opus =
                                                        codec == CodecMode::Opus;
                                                    app.save_config_quiet();
                                                }
                                            },
                                        );
                                    },
                                );
                            }
                        });

                    ui.add_space(4.0);

                    // 7. Big Primary Start / Join Call CTA Button
                    let cta_label = match app.config.p2p_call.role {
                        P2pCallRole::Host => "Start Call",
                        P2pCallRole::Join => "Join Call",
                    };
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(inner_w, 44.0), Sense::click());
                    if ui.is_rect_visible(rect) {
                        let fill = if resp.hovered() {
                            p.emerald.gamma_multiply(0.90)
                        } else {
                            p.emerald
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same(10), fill);

                        let galley = ui.painter().layout_no_wrap(
                            cta_label.to_string(),
                            FontId::proportional(14.5),
                            Color32::WHITE,
                        );
                        let icon_s = 15.5;
                        let total_w = icon_s + 8.0 + galley.size().x;
                        let sx = rect.center().x - total_w * 0.5;
                        let ir = Rect::from_center_size(
                            pos2(sx + icon_s * 0.5, rect.center().y),
                            Vec2::splat(icon_s),
                        );
                        paint_icon(ui.painter(), ir, FluentIcon::Phone, Color32::WHITE);
                        ui.painter().galley(
                            pos2(ir.right() + 8.0, rect.center().y - galley.size().y * 0.5),
                            galley,
                            Color32::WHITE,
                        );
                    }
                    if resp.clicked() {
                        app.save_config_quiet();
                        app.p2p_call.start_call(
                            app.config.p2p_call.clone(),
                            app.p2p_ui.passphrase.as_str().to_string(),
                        );
                    }
                });
        });
    });
}

// ============================================================================
// 2. ACTIVE DISCORD CALL STAGE (3 EXACT NON-OVERLAPPING BANDS)
// ============================================================================

fn render_discord_call_stage(
    app: &mut VoiceLinkApp,
    ui: &mut Ui,
    p: &StudioPalette,
    state: &P2pCallState,
) {
    let avail = ui.available_size();
    let avail_w = avail.x.max(480.0);
    let avail_h = avail.y.max(380.0);

    let top_h = 38.0;
    let dock_h = 88.0;
    let stage_h = (avail_h - top_h - dock_h).max(240.0);

    ui.spacing_mut().item_spacing.y = 0.0;

    // BAND 1: Minimal Top Header (exact 38px)
    ui.allocate_ui_with_layout(
        Vec2::new(avail_w, top_h),
        Layout::left_to_right(Align::Center),
        |ui| {
            render_discord_top_header(app, ui, p, state);
        },
    );

    // BAND 2: Centered Discord Participant Tiles (exact stage_h)
    ui.allocate_ui_with_layout(
        Vec2::new(avail_w, stage_h),
        Layout::top_down(Align::LEFT),
        |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            render_discord_tiles(app, ui, p, state, avail_w, stage_h);
        },
    );

    // BAND 3: Floating Circular Discord Control Bar (exact 88px)
    ui.allocate_ui_with_layout(
        Vec2::new(avail_w, dock_h),
        Layout::top_down(Align::LEFT),
        |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            render_discord_bottom_dock(app, ui, p, avail_w);
        },
    );
}

fn render_discord_top_header(
    app: &mut VoiceLinkApp,
    ui: &mut Ui,
    p: &StudioPalette,
    state: &P2pCallState,
) {
    let ts = app.tailscale.snapshot();
    let lan_ip = UpnpManager::local_lan_ip_string();
    let best_host = ts
        .self_ipv4
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| lan_ip.clone());

    match state {
        P2pCallState::InCall { fingerprint, .. } => {
            let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().circle_filled(dot_r.center(), 4.0, p.emerald);

            ui.label(
                RichText::new("Voice Connected")
                    .size(14.0)
                    .strong()
                    .color(p.text_primary),
            );
            ui.label(RichText::new("•").color(p.text_muted));
            let elapsed = app.p2p_call.call_elapsed().unwrap_or_default();
            ui.label(
                RichText::new(format_timer(elapsed))
                    .monospace()
                    .size(12.8)
                    .color(p.text_muted),
            );

            let pfs_on = app.p2p_call.telemetry.pfs_active.load(Ordering::Relaxed);
            let lock_label = if pfs_on { "E2EE • PFS" } else { "Private" };
            let lock_resp = Frame::new()
                .fill(p.emerald_soft)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        icon_widget(ui, FluentIcon::Lock, 11.0, p.emerald);
                        ui.label(
                            RichText::new(lock_label)
                                .size(11.0)
                                .strong()
                                .color(p.emerald),
                        );
                    });
                })
                .response;
            lock_resp.on_hover_text(format!(
                "End-to-end encrypted (ChaCha20-Poly1305{})\n\
                 Domain-separated Voice & Video subkeys • 1024-pkt anti-replay\n\
                 Session Key {fingerprint}",
                if pfs_on {
                    " + X25519 Ephemeral Forward Secrecy"
                } else {
                    " + Argon2id Transcript Subkey"
                }
            ));

            if app.p2p_call.live.screen.is_sharing() {
                let eff_fps = app.p2p_call.live.screen.effective_target_fps();
                let res_lbl = app.config.p2p_call.screen_resolution.label();
                let mbps = app.p2p_call.live.screen.tx_bitrate_mbps();
                let live_txt = if mbps > 0.1 {
                    format!("● LIVE {res_lbl} {eff_fps}fps ({mbps:.1} Mbps)")
                } else {
                    format!("● LIVE {res_lbl} {eff_fps}fps")
                };
                Frame::new()
                    .fill(p.rose_soft)
                    .stroke(Stroke::new(1.0_f32, p.rose.gamma_multiply(0.55)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(RichText::new(live_txt).size(10.8).strong().color(p.rose));
                    });
            }
        }
        P2pCallState::WaitingForPeer { .. } => {
            let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().circle_filled(dot_r.center(), 4.0, p.accent);
            ui.label(
                RichText::new("Waiting for friend...")
                    .size(14.0)
                    .strong()
                    .color(p.text_primary),
            );
        }
        P2pCallState::Connecting { .. } | P2pCallState::Starting => {
            let (dot_r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().circle_filled(dot_r.center(), 4.0, p.amber);
            ui.label(
                RichText::new("Connecting...")
                    .size(14.0)
                    .strong()
                    .color(p.text_primary),
            );
        }
        P2pCallState::Idle => {}
    }

    // Right side: Invite + Signal Bars
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if icon_button(ui, p, FluentIcon::Copy, "Invite", false)
            .on_hover_text("Copy invite link to share with a friend")
            .clicked()
        {
            let link = build_invite_link(&best_host, app.config.p2p_call.port);
            ui.ctx().copy_text(link);
            app.p2p_ui.set_copied("Invite copied!");
        }

        if let Some(msg) = app.p2p_ui.copied_message() {
            ui.label(RichText::new(msg).size(11.3).strong().color(p.emerald));
        }

        if matches!(state, P2pCallState::InCall { .. }) {
            let rtt = app.p2p_call.telemetry.rtt_ms();
            let loss = app.p2p_call.telemetry.packet_loss_pct();
            let quality = app.p2p_call.telemetry.signal_quality();
            let q_col = match quality {
                SignalQuality::Good => p.emerald,
                SignalQuality::Fair => p.amber,
                SignalQuality::Poor => p.rose,
            };
            let ping_resp = ui.label(
                RichText::new(format!("{:.0} ms", rtt))
                    .monospace()
                    .size(11.5)
                    .color(p.text_muted),
            );
            let bars_resp = signal_bars_widget(ui, p, quality.bars(), q_col);
            let tip = format!(
                "Connection: {}\nPing: {:.0} ms\nPacket loss: {:.1}%",
                quality.label(),
                rtt,
                loss
            );
            ping_resp.on_hover_text(&tip);
            bars_resp.on_hover_text(&tip);
        }
    });
}

fn render_discord_tiles(
    app: &mut VoiceLinkApp,
    ui: &mut Ui,
    p: &StudioPalette,
    state: &P2pCallState,
    stage_w: f32,
    stage_h: f32,
) {
    let in_call = matches!(state, P2pCallState::InCall { .. });
    let peer_video = if in_call {
        app.p2p_call.live.screen.latest_peer_frame()
    } else {
        None
    };
    let self_video = if in_call && app.config.p2p_call.screen_preview_self {
        app.p2p_call.live.screen.latest_local_preview()
    } else {
        None
    };

    if in_call && !app.p2p_ui.stage_popout && (peer_video.is_some() || self_video.is_some()) {
        render_video_theater_stage(
            app,
            ui,
            p,
            stage_w,
            stage_h,
            peer_video.as_ref(),
            self_video.as_ref(),
        );
        return;
    }

    let gap = 20.0;
    let max_tile_w = ((stage_w - 48.0 - gap) * 0.5).clamp(220.0, 450.0);
    let tile_h = (max_tile_w * 0.68)
        .min((stage_h - 28.0).max(200.0))
        .max(200.0);
    let tile_w = (tile_h / 0.68).min(max_tile_w).max(220.0);

    let top_pad = ((stage_h - tile_h) * 0.5).max(4.0);
    let left_pad = ((stage_w - (tile_w * 2.0 + gap)) * 0.5).max(0.0);

    ui.add_space(top_pad);

    let self_name = if app.config.p2p_call.display_name.trim().is_empty() {
        "You".to_string()
    } else {
        app.config.p2p_call.display_name.trim().to_string()
    };
    let self_muted = app.p2p_call.live.is_mic_muted();
    let self_deafened = app.p2p_call.live.deafened.load(Ordering::Relaxed);
    let self_ptt = app.config.p2p_call.use_ptt;
    let self_ptt_held = app.p2p_call.live.ptt_key_held.load(Ordering::Relaxed);
    let self_speaking = app.p2p_call.live.local_speaking.load(Ordering::Relaxed);
    let self_vu = app.p2p_ui.smooth_local_vu;

    let self_ptt_hint = if self_ptt {
        Some((
            if self_ptt_held && !self_muted {
                format!("Talking [{}]", app.config.p2p_call.ptt_hotkey.label)
            } else {
                format!("Hold [{}] to talk", app.config.p2p_call.ptt_hotkey.label)
            },
            self_ptt_held && !self_muted,
        ))
    } else {
        None
    };

    let peer_status = app.p2p_call.peer_status();
    let in_call = matches!(state, P2pCallState::InCall { .. });
    let peer_speaking = in_call
        && !self_deafened
        && (app.p2p_call.live.peer_speaking.load(Ordering::Relaxed)
            || peer_status.remote_speaking_flag);
    let peer_vu = if in_call && !self_deafened {
        app.p2p_ui.smooth_peer_vu
    } else {
        0.0
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if left_pad > 0.0 {
            ui.add_space(left_pad);
        }

        // TILE 1: YOU
        render_discord_participant_tile(
            ui,
            p,
            tile_w,
            tile_h,
            &self_name,
            Color32::from_rgb(88, 101, 242), // Discord Blurple
            self_speaking,
            self_vu,
            self_muted,
            self_deafened,
            self_ptt_hint.as_ref().map(|(s, a)| (s.as_str(), *a)),
            None,
        );

        ui.add_space(gap);

        // TILE 2: FRIEND (or Waiting Tile)
        if in_call {
            let pname = if peer_status.display_name.is_empty() {
                "Friend".to_string()
            } else {
                peer_status.display_name.clone()
            };
            let peer_ptt_hint = if peer_status.ptt_mode {
                Some(("PTT", peer_speaking))
            } else {
                None
            };
            let mut vol = app.config.p2p_call.peer_volume;
            if render_discord_participant_tile(
                ui,
                p,
                tile_w,
                tile_h,
                &pname,
                Color32::from_rgb(16, 163, 127),
                peer_speaking,
                peer_vu,
                peer_status.muted,
                peer_status.deafened,
                peer_ptt_hint,
                Some(&mut vol),
            ) {
                app.config.p2p_call.peer_volume = vol;
                app.p2p_call.live.set_peer_volume(vol);
                app.save_config_quiet();
            }
        } else {
            render_waiting_tile(app, ui, p, state, tile_w, tile_h);
        }
    });
}

/// Pixel-exact Discord participant tile painted directly into an allocated `Rect`.
#[allow(clippy::too_many_arguments)]
fn render_discord_participant_tile(
    ui: &mut Ui,
    p: &StudioPalette,
    width: f32,
    height: f32,
    name: &str,
    avatar_bg: Color32,
    speaking: bool,
    vu: f32,
    muted: bool,
    deafened: bool,
    ptt_badge: Option<(&str, bool)>,
    peer_vol: Option<&mut f32>,
) -> bool {
    let mut vol_changed = false;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let border_col = if speaking { p.emerald } else { p.border };
        let border_w = if speaking { 2.5_f32 } else { 1.0_f32 };

        painter.rect(
            rect,
            CornerRadius::same(16),
            p.card_bg,
            Stroke::new(border_w, border_col),
            StrokeKind::Inside,
        );

        // Top-right PTT status pill (lights up Emerald when transmitting)
        if let Some((badge_txt, active)) = ptt_badge {
            let galley = painter.layout_no_wrap(
                badge_txt.to_string(),
                FontId::proportional(10.5),
                if active { p.emerald } else { p.text_muted },
            );
            let bw = galley.size().x + 18.0;
            let ptt_rect = Rect::from_min_size(
                pos2(rect.right() - bw - 12.0, rect.top() + 12.0),
                Vec2::new(bw, 22.0),
            );
            painter.rect(
                ptt_rect,
                CornerRadius::same(11),
                if active { p.emerald_soft } else { p.chrome_bg },
                Stroke::new(1.0_f32, if active { p.emerald } else { p.border }),
                StrokeKind::Inside,
            );
            painter.galley(
                pos2(
                    ptt_rect.center().x - galley.size().x * 0.5,
                    ptt_rect.center().y - galley.size().y * 0.5,
                ),
                galley,
                if active { p.emerald } else { p.text_muted },
            );
        }

        // Centered Avatar + Reactive Emerald Speaking Halo
        let av_center = pos2(rect.center().x, rect.center().y - 10.0);
        let r = (height * 0.19).clamp(32.0, 46.0);

        if speaking {
            let halo = (vu * 11.0).clamp(3.0, 13.0);
            painter.circle_filled(av_center, r + 5.0 + halo, p.emerald.gamma_multiply(0.16));
            painter.circle_stroke(av_center, r + 4.0, Stroke::new(3.0_f32, p.emerald));
        }

        painter.circle_filled(av_center, r, avatar_bg);
        painter.text(
            av_center,
            Align2::CENTER_CENTER,
            extract_initials(name),
            FontId::proportional((r * 0.62).clamp(20.0, 28.0)),
            Color32::WHITE,
        );

        // Subtle live voice activity bar below avatar
        let bar_y = av_center.y + r + 14.0;
        if !muted && !deafened && vu > 0.02 && bar_y < rect.bottom() - 46.0 {
            let bar_w = 56.0;
            let bg = Rect::from_center_size(pos2(av_center.x, bar_y), Vec2::new(bar_w, 4.0));
            painter.rect_filled(bg, CornerRadius::same(2), p.chrome_bg);
            let fg = Rect::from_min_size(bg.min, Vec2::new(bar_w * vu.clamp(0.0, 1.0), 4.0));
            painter.rect_filled(fg, CornerRadius::same(2), p.emerald);
        }

        // Bottom-left Discord Name Pill
        let display_name = truncate_end(name, 16);
        let name_galley =
            painter.layout_no_wrap(display_name, FontId::proportional(12.5), p.text_primary);
        let has_icon = deafened || muted || speaking;
        let icon_space = if has_icon { 19.0 } else { 0.0 };
        let pill_w = (name_galley.size().x + icon_space + 20.0).min(width * 0.56);
        let pill_h = 28.0;
        let pill_rect = Rect::from_min_size(
            pos2(rect.left() + 12.0, rect.bottom() - pill_h - 12.0),
            Vec2::new(pill_w, pill_h),
        );
        painter.rect(
            pill_rect,
            CornerRadius::same(8),
            p.chrome_bg.gamma_multiply(0.92),
            Stroke::new(
                1.0_f32,
                if speaking {
                    p.emerald.gamma_multiply(0.55)
                } else {
                    p.border
                },
            ),
            StrokeKind::Inside,
        );

        let mut text_x = pill_rect.left() + 10.0;
        if has_icon {
            let (icon, col) = if deafened {
                (FluentIcon::HeadphonesOff, p.rose)
            } else if muted {
                (FluentIcon::MicrophoneOff, p.rose)
            } else {
                (FluentIcon::Microphone, p.emerald)
            };
            paint_icon(
                painter,
                Rect::from_center_size(pos2(text_x + 6.5, pill_rect.center().y), Vec2::splat(13.0)),
                icon,
                col,
            );
            text_x += 19.0;
        }
        painter.galley(
            pos2(text_x, pill_rect.center().y - name_galley.size().y * 0.5),
            name_galley,
            p.text_primary,
        );
    }

    // Interactive Peer Volume Slider cleanly positioned in bottom-right of tile
    if let Some(vol) = peer_vol {
        let vol_rect = Rect::from_min_size(
            pos2(rect.right() - 154.0, rect.bottom() - 40.0),
            Vec2::new(142.0, 28.0),
        );
        ui.allocate_new_ui(
            UiBuilder::new()
                .max_rect(vol_rect)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                let mut pct = (*vol * 100.0).round();
                ui.spacing_mut().slider_width = 74.0;
                ui.spacing_mut().item_spacing.x = 5.0;
                let resp = ui.add(
                    egui::Slider::new(&mut pct, 0.0..=200.0)
                        .suffix("%")
                        .fixed_decimals(0),
                );
                if resp.double_clicked() {
                    *vol = 1.0;
                    vol_changed = true;
                } else if resp.changed() {
                    *vol = (pct / 100.0).clamp(0.0, 2.0);
                    vol_changed = true;
                }
                icon_widget(ui, FluentIcon::Speaker, 13.0, p.text_muted);
            },
        );
    }

    vol_changed
}

fn render_waiting_tile(
    app: &mut VoiceLinkApp,
    ui: &mut Ui,
    p: &StudioPalette,
    state: &P2pCallState,
    width: f32,
    height: f32,
) {
    let ts = app.tailscale.snapshot();
    let lan_ip = UpnpManager::local_lan_ip_string();
    let best_host = ts
        .self_ipv4
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| lan_ip.clone());

    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(16),
            p.card_bg,
            Stroke::new(1.0_f32, p.border),
            StrokeKind::Inside,
        );

        let t = ui.input(|i| i.time) as f32;
        let pulse = (t * 2.2).sin() * 0.5 + 0.5;
        let c = pos2(rect.center().x, rect.center().y - 34.0);
        let r = (height * 0.14).clamp(24.0, 34.0);

        painter.circle_stroke(
            c,
            r + pulse * 9.0,
            Stroke::new(1.8_f32, p.emerald.gamma_multiply(0.50 - pulse * 0.35)),
        );
        painter.circle_filled(c, r, p.surface_bg);
        paint_icon(
            painter,
            Rect::from_center_size(c, Vec2::splat(20.0)),
            FluentIcon::Phone,
            p.text_muted,
        );

        let title = match state {
            P2pCallState::WaitingForPeer { .. } => "Waiting for friend to join...",
            P2pCallState::Connecting { .. } => "Calling friend...",
            _ => "Starting call...",
        };
        painter.text(
            pos2(rect.center().x, c.y + r + 22.0),
            Align2::CENTER_CENTER,
            title,
            FontId::proportional(14.5),
            p.text_primary,
        );
        painter.text(
            pos2(rect.center().x, c.y + r + 42.0),
            Align2::CENTER_CENTER,
            "Share your invite link & secret code",
            FontId::proportional(11.8),
            p.text_muted,
        );
    }

    if matches!(state, P2pCallState::WaitingForPeer { .. }) {
        let btn_w = 148.0;
        let btn_h = 32.0;
        let btn_rect = Rect::from_center_size(
            pos2(rect.center().x, rect.bottom() - 34.0),
            Vec2::new(btn_w, btn_h),
        );
        ui.allocate_new_ui(
            UiBuilder::new()
                .max_rect(btn_rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Copy Invite Link")
                                .size(12.2)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(p.accent)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(btn_w, btn_h)),
                    )
                    .clicked()
                {
                    let link = build_invite_link(&best_host, app.config.p2p_call.port);
                    ui.ctx().copy_text(link);
                    app.p2p_ui.set_copied("Invite copied!");
                }
            },
        );
    }
}

// ============================================================================
// 3. PIXEL-EXACT CIRCULAR DISCORD BOTTOM DOCK (WITH INLINE PTT KEYCAP)
// ============================================================================

fn render_discord_bottom_dock(
    app: &mut VoiceLinkApp,
    ui: &mut Ui,
    p: &StudioPalette,
    avail_w: f32,
) {
    let muted = app.p2p_call.live.is_mic_muted();
    let deafened = app.p2p_call.live.deafened.load(Ordering::Relaxed);
    let use_ptt = app.config.p2p_call.use_ptt;
    let ptt_held = app.p2p_call.live.ptt_key_held.load(Ordering::Relaxed);
    let recording_ptt = app.p2p_ui.recording_hotkey == Some(HotkeySlot::Ptt);

    // Exact dock math with Screen Share button + chevron:
    // pad 20*2 (40) + cells: 64 + 12 + 64 + 12 + 136 + 12 + 64 + 12 + 46 + 12 + 1 + 12 + 64 = 551px
    let dock_w = 551.0_f32.min(avail_w);
    let dock_h = 78.0;
    let left_pad = ((avail_w - dock_w) * 0.5).max(0.0);

    ui.add_space(6.0);

    let mut dock_rect = Rect::NOTHING;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if left_pad > 0.0 {
            ui.add_space(left_pad);
        }

        let (rect, _) = ui.allocate_exact_size(Vec2::new(dock_w, dock_h), Sense::hover());
        dock_rect = rect;

        if ui.is_rect_visible(rect) {
            ui.painter().rect(
                rect,
                CornerRadius::same(24),
                p.card_bg,
                Stroke::new(1.0_f32, p.border),
                StrokeKind::Inside,
            );
        }

        let inner = rect.shrink2(Vec2::new(20.0, 9.0));
        ui.allocate_new_ui(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(Align::TOP)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;

                // 1. MUTE / UNMUTE (64px)
                let mute_tip = match &app.config.p2p_call.mute_hotkey {
                    Some(hk) => format!(
                        "{} ({})",
                        if muted { "Unmute Mic" } else { "Mute Mic" },
                        hk.label
                    ),
                    None => if muted { "Unmute Mic" } else { "Mute Mic" }.to_string(),
                };
                let (m_click, m_chev) = dock_circle_with_chevron(
                    ui,
                    p,
                    if muted {
                        FluentIcon::MicrophoneOff
                    } else {
                        FluentIcon::Microphone
                    },
                    if muted { "Unmute" } else { "Mute" },
                    muted,
                    app.p2p_ui.active_popover == Some(DockPopover::InputMenu),
                    &mute_tip,
                    "Switch microphone or volume",
                );
                if m_click {
                    app.p2p_call.live.toggle_mute();
                }
                if m_chev {
                    toggle_popover(&mut app.p2p_ui.active_popover, DockPopover::InputMenu);
                }

                // 2. DEAFEN / UNDEAFEN (64px)
                let (d_click, d_chev) = dock_circle_with_chevron(
                    ui,
                    p,
                    if deafened {
                        FluentIcon::HeadphonesOff
                    } else {
                        FluentIcon::Headphones
                    },
                    if deafened { "Undeafen" } else { "Deafen" },
                    deafened,
                    app.p2p_ui.active_popover == Some(DockPopover::OutputMenu),
                    if deafened {
                        "Undeafen (restore audio)"
                    } else {
                        "Deafen (mute audio & mic)"
                    },
                    "Switch headphones/speakers or volume",
                );
                if d_click {
                    app.p2p_call.live.toggle_deafen();
                }
                if d_chev {
                    toggle_popover(&mut app.p2p_ui.active_popover, DockPopover::OutputMenu);
                }

                // 3. INTERACTIVE VOICE MODE / PTT SPLIT PILL (136px)
                // Left toggles Open Mic <-> PTT; Right keycap [V] rebinds PTT inline!
                let (toggle_mode, rebind_ptt) = dock_ptt_control(
                    ui,
                    p,
                    use_ptt,
                    ptt_held && !muted,
                    recording_ptt,
                    &app.config.p2p_call.ptt_hotkey.label,
                );
                if toggle_mode {
                    app.config.p2p_call.use_ptt = !app.config.p2p_call.use_ptt;
                    app.p2p_call
                        .live
                        .use_ptt
                        .store(app.config.p2p_call.use_ptt, Ordering::Relaxed);
                    app.p2p_ui.recording_hotkey = None;
                    app.save_config_quiet();
                }
                if rebind_ptt {
                    if recording_ptt {
                        app.p2p_ui.recording_hotkey = None;
                    } else {
                        app.p2p_hotkeys.begin_recording();
                        app.p2p_ui.recording_hotkey = Some(HotkeySlot::Ptt);
                    }
                }

                // 4. ENCRYPTED SCREEN SHARE + STREAM STUDIO CHEVRON (64px)
                let sharing = app.p2p_call.live.screen.is_sharing();
                let share_pop_open = app.p2p_ui.active_popover == Some(DockPopover::ScreenShare);
                let (s_click, s_chev) = dock_circle_with_chevron(
                    ui,
                    p,
                    if sharing {
                        FluentIcon::ScreenShareOff
                    } else {
                        FluentIcon::ScreenShare
                    },
                    if sharing { "Stop" } else { "Screen" },
                    sharing,
                    share_pop_open,
                    if sharing {
                        "Stop Encrypted Screen Share"
                    } else {
                        "Share Screen or Custom Window (1440p 60/120 FPS E2EE)"
                    },
                    "Choose Screen / Custom Window, 1440p Resolution & 60/120 FPS",
                );
                if s_click {
                    if sharing {
                        app.p2p_call.live.screen.stop();
                    } else {
                        let excl = app.native_hwnd();
                        app.p2p_ui.refresh_capture_sources(excl);
                        toggle_popover(&mut app.p2p_ui.active_popover, DockPopover::ScreenShare);
                    }
                }
                if s_chev {
                    if !share_pop_open {
                        let excl = app.native_hwnd();
                        app.p2p_ui.refresh_capture_sources(excl);
                    }
                    toggle_popover(&mut app.p2p_ui.active_popover, DockPopover::ScreenShare);
                }

                // 5. SETTINGS GEAR CIRCLE (46px)
                let gear_open = app.p2p_ui.active_popover == Some(DockPopover::VoiceSettings);
                if dock_icon_control(
                    ui,
                    p,
                    46.0,
                    44.0,
                    FluentIcon::Settings,
                    "Settings",
                    if gear_open {
                        p.accent_soft
                    } else {
                        p.surface_bg
                    },
                    if gear_open { p.accent } else { p.text_primary },
                    if gear_open { p.accent } else { p.border },
                    "Voice Settings (Sensitivity, Keybinds, Clarity, Sounds)",
                ) {
                    toggle_popover(&mut app.p2p_ui.active_popover, DockPopover::VoiceSettings);
                }

                // Subtle hairline separator before Disconnect button
                let (sep_r, _) = ui.allocate_exact_size(Vec2::new(1.0, 44.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        pos2(sep_r.center().x, sep_r.top() + 8.0),
                        pos2(sep_r.center().x, sep_r.bottom() - 8.0),
                    ],
                    Stroke::new(1.0_f32, p.border),
                );

                // 5. CUT / END CALL RED PILL (64px)
                if dock_icon_control(
                    ui,
                    p,
                    64.0,
                    64.0,
                    FluentIcon::PhoneOff,
                    "End Call",
                    p.rose,
                    Color32::WHITE,
                    p.rose,
                    "Disconnect / End Call",
                ) {
                    app.p2p_ui.active_popover = None;
                    app.p2p_ui.recording_hotkey = None;
                    app.p2p_call.leave_call();
                }
            },
        );
    });

    if let Some(pop) = app.p2p_ui.active_popover {
        render_dock_popover(
            app,
            ui.ctx(),
            p,
            pop,
            pos2(dock_rect.center().x, dock_rect.top()),
            avail_w,
        );
    }
}

/// 64px dock cell: 44×44 circle + 18×28 chevron + centered caption.
#[allow(clippy::too_many_arguments)]
fn dock_circle_with_chevron(
    ui: &mut Ui,
    p: &StudioPalette,
    icon: FluentIcon,
    caption: &str,
    active_red: bool,
    popover_open: bool,
    main_tip: &str,
    chev_tip: &str,
) -> (bool, bool) {
    let (cell, _) = ui.allocate_exact_size(Vec2::new(64.0, 60.0), Sense::hover());

    let circle_rect = Rect::from_min_size(cell.min, Vec2::splat(44.0));
    let chev_rect = Rect::from_min_size(
        pos2(cell.left() + 46.0, cell.top() + 8.0),
        Vec2::new(18.0, 28.0),
    );

    let m_resp = ui
        .interact(
            circle_rect,
            ui.id().with(caption).with("main"),
            Sense::click(),
        )
        .on_hover_text(main_tip);
    let c_resp = ui
        .interact(
            chev_rect,
            ui.id().with(caption).with("chev"),
            Sense::click(),
        )
        .on_hover_text(chev_tip);

    if ui.is_rect_visible(cell) {
        let painter = ui.painter();

        let fill = if active_red {
            if m_resp.hovered() {
                Color32::from_rgb(220, 38, 38)
            } else {
                p.rose
            }
        } else if m_resp.hovered() {
            p.hover_bg
        } else {
            p.surface_bg
        };
        let fg = if active_red {
            Color32::WHITE
        } else {
            p.text_primary
        };
        painter.circle_filled(circle_rect.center(), 22.0, fill);
        if !active_red {
            painter.circle_stroke(circle_rect.center(), 21.5, Stroke::new(1.0_f32, p.border));
        }
        paint_icon(
            painter,
            Rect::from_center_size(circle_rect.center(), Vec2::splat(18.0)),
            icon,
            fg,
        );

        if popover_open || c_resp.hovered() {
            painter.rect_filled(
                chev_rect,
                CornerRadius::same(6),
                if popover_open {
                    p.accent_soft
                } else {
                    p.hover_bg
                },
            );
        }
        paint_icon(
            painter,
            Rect::from_center_size(chev_rect.center(), Vec2::splat(10.5)),
            FluentIcon::ChevronUp,
            if popover_open { p.accent } else { p.text_muted },
        );

        painter.text(
            pos2(circle_rect.center().x, cell.bottom() - 5.0),
            Align2::CENTER_CENTER,
            caption,
            FontId::proportional(10.0),
            if active_red { p.rose } else { p.text_muted },
        );
    }

    (m_resp.clicked(), c_resp.clicked())
}

/// 136px Discord-style Voice Mode / PTT control with inline keycap rebinding.
fn dock_ptt_control(
    ui: &mut Ui,
    p: &StudioPalette,
    use_ptt: bool,
    transmitting: bool,
    recording: bool,
    key_label: &str,
) -> (bool, bool) {
    let (cell, _) = ui.allocate_exact_size(Vec2::new(136.0, 60.0), Sense::hover());
    let pill_rect = Rect::from_min_size(cell.min, Vec2::new(136.0, 44.0));

    if !use_ptt {
        // Open Mic single pill
        let resp = ui
            .interact(pill_rect, ui.id().with("voice_mode_open"), Sense::click())
            .on_hover_text("Currently Open Mic — click to switch to Push-to-Talk");
        if ui.is_rect_visible(cell) {
            let painter = ui.painter();
            let fill = if resp.hovered() {
                p.hover_bg
            } else {
                p.surface_bg
            };
            painter.rect(
                pill_rect,
                CornerRadius::same(22),
                fill,
                Stroke::new(1.0_f32, p.border),
                StrokeKind::Inside,
            );
            let galley = painter.layout_no_wrap(
                "Open Mic".to_string(),
                FontId::proportional(12.2),
                p.text_primary,
            );
            let icon_s = 14.0;
            let tot = icon_s + 7.0 + galley.size().x;
            let sx = pill_rect.center().x - tot * 0.5;
            paint_icon(
                painter,
                Rect::from_center_size(
                    pos2(sx + icon_s * 0.5, pill_rect.center().y),
                    Vec2::splat(icon_s),
                ),
                FluentIcon::Activity,
                p.emerald,
            );
            painter.galley(
                pos2(
                    sx + icon_s + 7.0,
                    pill_rect.center().y - galley.size().y * 0.5,
                ),
                galley,
                p.text_primary,
            );
            painter.text(
                pos2(pill_rect.center().x, cell.bottom() - 5.0),
                Align2::CENTER_CENTER,
                "Voice Mode",
                FontId::proportional(10.0),
                p.text_muted,
            );
        }
        return (resp.clicked(), false);
    }

    // Push-to-Talk split pill: left = toggle back to Open Mic, right = click keycap to rebind!
    let left_rect = Rect::from_min_size(pill_rect.min, Vec2::new(72.0, 44.0));
    let right_rect = Rect::from_min_size(
        pos2(pill_rect.left() + 72.0, pill_rect.top()),
        Vec2::new(64.0, 44.0),
    );

    let left_resp = ui
        .interact(left_rect, ui.id().with("ptt_mode_toggle"), Sense::click())
        .on_hover_text("Push-to-Talk active — click to switch back to Open Mic");
    let right_resp = ui
        .interact(right_rect, ui.id().with("ptt_key_rebind"), Sense::click())
        .on_hover_text("Click to rebind Push-to-Talk key (supports keyboard & Mouse4/Mouse5)");

    if ui.is_rect_visible(cell) {
        let painter = ui.painter();
        let (outer_fill, outer_border, fg) = if recording {
            (p.amber_soft, p.amber, p.amber)
        } else if transmitting {
            (p.emerald, p.emerald, Color32::WHITE)
        } else {
            (p.accent_soft, p.accent, p.accent)
        };

        painter.rect(
            pill_rect,
            CornerRadius::same(22),
            outer_fill,
            Stroke::new(1.0_f32, outer_border),
            StrokeKind::Inside,
        );

        // Hover highlight on left half
        if left_resp.hovered() && !transmitting {
            painter.rect_filled(
                left_rect.shrink(1.0),
                CornerRadius {
                    nw: 21,
                    sw: 21,
                    ne: 0,
                    se: 0,
                },
                p.accent.gamma_multiply(0.18),
            );
        }

        // Left: Keyboard icon + "PTT"
        let ptt_galley = painter.layout_no_wrap("PTT".to_string(), FontId::proportional(12.2), fg);
        let isz = 13.5;
        let ltot = isz + 6.0 + ptt_galley.size().x;
        let lsx = left_rect.center().x - ltot * 0.5 + 3.0;
        paint_icon(
            painter,
            Rect::from_center_size(
                pos2(lsx + isz * 0.5, left_rect.center().y),
                Vec2::splat(isz),
            ),
            FluentIcon::Keyboard,
            fg,
        );
        painter.galley(
            pos2(
                lsx + isz + 6.0,
                left_rect.center().y - ptt_galley.size().y * 0.5,
            ),
            ptt_galley,
            fg,
        );

        // Right: Styled Keycap badge
        let cap_rect = Rect::from_center_size(
            pos2(right_rect.center().x - 3.0, right_rect.center().y),
            Vec2::new(50.0, 26.0),
        );
        let cap_fill = if recording {
            p.amber.gamma_multiply(0.25)
        } else if transmitting {
            Color32::from_rgba_unmultiplied(255, 255, 255, 48)
        } else if right_resp.hovered() {
            p.hover_bg
        } else {
            p.chrome_bg
        };
        let cap_border = if recording {
            p.amber
        } else if transmitting {
            Color32::WHITE
        } else if right_resp.hovered() {
            p.accent
        } else {
            p.border
        };
        painter.rect(
            cap_rect,
            CornerRadius::same(7),
            cap_fill,
            Stroke::new(1.0_f32, cap_border),
            StrokeKind::Inside,
        );
        let cap_txt = if recording {
            "Key...".to_string()
        } else {
            truncate_end(key_label, 6)
        };
        painter.text(
            cap_rect.center(),
            Align2::CENTER_CENTER,
            cap_txt,
            FontId::monospace(10.8),
            if transmitting {
                Color32::WHITE
            } else if recording {
                p.amber
            } else {
                p.text_primary
            },
        );

        // Caption underneath
        let caption = if recording {
            "Press any key"
        } else if transmitting {
            "Talking"
        } else {
            "Push-to-Talk"
        };
        painter.text(
            pos2(pill_rect.center().x, cell.bottom() - 5.0),
            Align2::CENTER_CENTER,
            caption,
            FontId::proportional(10.0),
            if transmitting {
                p.emerald
            } else if recording {
                p.amber
            } else {
                p.text_muted
            },
        );
    }

    (left_resp.clicked(), right_resp.clicked())
}

#[allow(clippy::too_many_arguments)]
fn dock_icon_control(
    ui: &mut Ui,
    p: &StudioPalette,
    col_w: f32,
    btn_w: f32,
    icon: FluentIcon,
    caption: &str,
    fill: Color32,
    fg: Color32,
    border: Color32,
    tooltip: &str,
) -> bool {
    let (cell, _) = ui.allocate_exact_size(Vec2::new(col_w, 60.0), Sense::hover());
    let btn_rect = Rect::from_center_size(
        pos2(cell.center().x, cell.top() + 22.0),
        Vec2::new(btn_w, 44.0),
    );
    let resp = ui
        .interact(btn_rect, ui.id().with(caption), Sense::click())
        .on_hover_text(tooltip);

    if ui.is_rect_visible(cell) {
        let painter = ui.painter();
        let bg = if resp.hovered() {
            if fill == p.rose {
                Color32::from_rgb(220, 38, 38)
            } else if fill == p.surface_bg {
                p.hover_bg
            } else {
                fill
            }
        } else {
            fill
        };
        painter.rect(
            btn_rect,
            CornerRadius::same(22),
            bg,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        paint_icon(
            painter,
            Rect::from_center_size(btn_rect.center(), Vec2::splat(18.0)),
            icon,
            fg,
        );
        painter.text(
            pos2(cell.center().x, cell.bottom() - 5.0),
            Align2::CENTER_CENTER,
            caption,
            FontId::proportional(10.0),
            if fill == p.rose { p.rose } else { p.text_muted },
        );
    }

    resp.clicked()
}

// ============================================================================
// 4. DISCORD-STYLE DEVICE & VOICE SETTINGS POPOVERS
// ============================================================================

fn render_dock_popover(
    app: &mut VoiceLinkApp,
    ctx: &egui::Context,
    p: &StudioPalette,
    popover: DockPopover,
    anchor_top_center: Pos2,
    avail_w: f32,
) {
    let pop_w = match popover {
        DockPopover::ScreenShare => 456.0,
        DockPopover::VoiceSettings => 400.0,
        DockPopover::InputMenu | DockPopover::OutputMenu => 360.0,
    };
    let left_x = (anchor_top_center.x - pop_w * 0.5).clamp(16.0, (avail_w - pop_w).max(16.0));

    egui::Area::new(Id::new("p2p_dock_popover"))
        .order(Order::Foreground)
        .fixed_pos(pos2(left_x, (anchor_top_center.y - 12.0).max(76.0)))
        .pivot(Align2::LEFT_BOTTOM)
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.card_bg)
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(44, 44, 54)))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    let inner_w = pop_w - 32.0;
                    ui.set_width(inner_w);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    match popover {
                        DockPopover::InputMenu => render_input_popover(app, ui, p, inner_w),
                        DockPopover::OutputMenu => render_output_popover(app, ui, p, inner_w),
                        DockPopover::ScreenShare => {
                            render_screen_share_popover(app, ui, p, inner_w)
                        }
                        DockPopover::VoiceSettings => {
                            render_voice_settings_popover(app, ui, p, inner_w)
                        }
                    }
                });
        });
}

/// Styled Discord-like clickable audio device row with Emerald checkmark when selected.
fn discord_device_row(
    ui: &mut Ui,
    p: &StudioPalette,
    width: f32,
    title: &str,
    sub_tag: Option<&str>,
    selected: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let bg = if selected {
            p.accent_soft
        } else if resp.hovered() {
            p.hover_bg
        } else {
            Color32::TRANSPARENT
        };
        if bg != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(8), bg);
        }
        if selected {
            painter.rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0_f32, p.accent.gamma_multiply(0.55)),
                StrokeKind::Inside,
            );
        }

        let max_chars = if sub_tag.is_some() { 30 } else { 36 };
        let fg = if selected || resp.hovered() {
            p.text_primary
        } else {
            p.text_muted
        };
        painter.text(
            pos2(rect.left() + 10.0, rect.center().y),
            Align2::LEFT_CENTER,
            truncate_end(title, max_chars),
            FontId::proportional(12.2),
            fg,
        );

        let mut right_x = rect.right() - 10.0;
        if selected {
            paint_icon(
                painter,
                Rect::from_center_size(pos2(right_x - 7.0, rect.center().y), Vec2::splat(14.0)),
                FluentIcon::CheckCircle,
                p.emerald,
            );
            right_x -= 22.0;
        }
        if let Some(tag) = sub_tag {
            painter.text(
                pos2(right_x, rect.center().y),
                Align2::RIGHT_CENTER,
                tag,
                FontId::proportional(10.0),
                p.text_muted,
            );
        }
    }
    resp.on_hover_text(title).clicked()
}

fn render_input_popover(app: &mut VoiceLinkApp, ui: &mut Ui, p: &StudioPalette, inner_w: f32) {
    ui.allocate_ui_with_layout(
        Vec2::new(inner_w, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            icon_widget(ui, FluentIcon::Microphone, 13.5, p.accent);
            section_label(ui, p, "Input Device");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("×").size(15.0).color(p.text_muted))
                            .frame(false),
                    )
                    .clicked()
                {
                    app.p2p_ui.active_popover = None;
                }
                if icon_button(ui, p, FluentIcon::Refresh, "Refresh", false).clicked() {
                    app.refresh_audio_devices();
                }
            });
        },
    );

    let active_in = app.p2p_call.active_input_name();
    if !active_in.is_empty() {
        ui.label(
            RichText::new(format!("Active: {}", truncate_end(&active_in, 40)))
                .size(10.8)
                .color(p.emerald),
        );
    }

    egui::ScrollArea::vertical()
        .id_salt("p2p_live_in_list")
        .max_height(176.0)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let row_w = (inner_w - 6.0).max(200.0);
            if discord_device_row(
                ui,
                p,
                row_w,
                "System Default Microphone",
                None,
                app.config.p2p_call.input_device.is_none(),
            ) {
                app.config.p2p_call.input_device = None;
                app.p2p_call.swap_input_device(None);
                app.save_config_quiet();
            }
            for dev in &app.input_devices {
                let is_sel = app.config.p2p_call.input_device.as_deref() == Some(dev.name.as_str());
                let tag = if dev.is_default {
                    Some("Default")
                } else {
                    None
                };
                if discord_device_row(ui, p, row_w, &dev.name, tag, is_sel) {
                    app.config.p2p_call.input_device = Some(dev.name.clone());
                    app.p2p_call.swap_input_device(Some(dev.name.clone()));
                    app.save_config_quiet();
                }
            }
        });

    card_divider(ui, p);

    let mut pct = (app.config.p2p_call.mic_volume * 100.0).round();
    ui.allocate_ui_with_layout(
        Vec2::new(inner_w, 26.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                RichText::new("Input Volume")
                    .size(12.0)
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().slider_width = 160.0;
                let resp = ui.add(
                    egui::Slider::new(&mut pct, 0.0..=200.0)
                        .suffix("%")
                        .fixed_decimals(0),
                );
                if resp.double_clicked() {
                    app.config.p2p_call.mic_volume = 1.0;
                    app.p2p_call.live.set_mic_volume(1.0);
                    app.save_config_quiet();
                } else if resp.changed() {
                    app.config.p2p_call.mic_volume = (pct / 100.0).clamp(0.0, 2.0);
                    app.p2p_call
                        .live
                        .set_mic_volume(app.config.p2p_call.mic_volume);
                    app.save_config_quiet();
                }
            });
        },
    );

    render_hotkey_rebind_row(app, ui, p, inner_w, "Mute Hotkey", HotkeySlot::Mute);
}

fn render_output_popover(app: &mut VoiceLinkApp, ui: &mut Ui, p: &StudioPalette, inner_w: f32) {
    ui.allocate_ui_with_layout(
        Vec2::new(inner_w, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            icon_widget(ui, FluentIcon::Headphones, 13.5, p.accent);
            section_label(ui, p, "Output Device");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("×").size(15.0).color(p.text_muted))
                            .frame(false),
                    )
                    .clicked()
                {
                    app.p2p_ui.active_popover = None;
                }
                if icon_button(ui, p, FluentIcon::Refresh, "Refresh", false).clicked() {
                    app.refresh_audio_devices();
                }
            });
        },
    );

    let active_out = app.p2p_call.active_output_name();
    if !active_out.is_empty() {
        ui.label(
            RichText::new(format!("Active: {}", truncate_end(&active_out, 40)))
                .size(10.8)
                .color(p.emerald),
        );
    }

    egui::ScrollArea::vertical()
        .id_salt("p2p_live_out_list")
        .max_height(176.0)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let row_w = (inner_w - 6.0).max(200.0);
            if discord_device_row(
                ui,
                p,
                row_w,
                "System Default Speakers / Headphones",
                None,
                app.config.p2p_call.output_device.is_none(),
            ) {
                app.config.p2p_call.output_device = None;
                app.p2p_call.swap_output_device(None);
                app.save_config_quiet();
            }
            for dev in &app.output_devices {
                let is_sel =
                    app.config.p2p_call.output_device.as_deref() == Some(dev.name.as_str());
                let tag = if dev.is_default {
                    Some("Default")
                } else if dev.is_virtual_cable {
                    Some("Virtual")
                } else {
                    None
                };
                if discord_device_row(ui, p, row_w, &dev.name, tag, is_sel) {
                    app.config.p2p_call.output_device = Some(dev.name.clone());
                    app.p2p_call.swap_output_device(Some(dev.name.clone()));
                    app.save_config_quiet();
                }
            }
        });

    card_divider(ui, p);

    let mut pct = (app.config.p2p_call.peer_volume * 100.0).round();
    ui.allocate_ui_with_layout(
        Vec2::new(inner_w, 26.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                RichText::new("Friend Volume")
                    .size(12.0)
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().slider_width = 160.0;
                let resp = ui.add(
                    egui::Slider::new(&mut pct, 0.0..=200.0)
                        .suffix("%")
                        .fixed_decimals(0),
                );
                if resp.double_clicked() {
                    app.config.p2p_call.peer_volume = 1.0;
                    app.p2p_call.live.set_peer_volume(1.0);
                    app.save_config_quiet();
                } else if resp.changed() {
                    app.config.p2p_call.peer_volume = (pct / 100.0).clamp(0.0, 2.0);
                    app.p2p_call
                        .live
                        .set_peer_volume(app.config.p2p_call.peer_volume);
                    app.save_config_quiet();
                }
            });
        },
    );
}

fn render_voice_settings_popover(
    app: &mut VoiceLinkApp,
    ui: &mut Ui,
    p: &StudioPalette,
    inner_w: f32,
) {
    ui.allocate_ui_with_layout(
        Vec2::new(inner_w, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            icon_widget(ui, FluentIcon::Settings, 13.5, p.accent);
            section_label(ui, p, "Voice Settings");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("×").size(15.0).color(p.text_muted))
                            .frame(false),
                    )
                    .clicked()
                {
                    app.p2p_ui.active_popover = None;
                    app.p2p_ui.recording_hotkey = None;
                }
            });
        },
    );

    // Input Mode Full-Width Mode Cards (Voice Activity vs Push-to-Talk)
    Frame::new()
        .fill(p.chrome_bg)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            let tab_w = ((inner_w - 10.0) * 0.5).max(110.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (is_ptt, label) in [(false, "Voice Activity"), (true, "Push-to-Talk")] {
                    let active = app.config.p2p_call.use_ptt == is_ptt;
                    let resp = ui.add(
                        egui::Button::new(
                            RichText::new(label).size(12.2).strong().color(if active {
                                Color32::WHITE
                            } else {
                                p.text_muted
                            }),
                        )
                        .fill(if active {
                            p.accent
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(tab_w, 28.0)),
                    );
                    if resp.clicked() && !active {
                        app.config.p2p_call.use_ptt = is_ptt;
                        app.p2p_call.live.use_ptt.store(is_ptt, Ordering::Relaxed);
                        app.save_config_quiet();
                    }
                }
            });
        });

    // Contextual Controls: Push-to-Talk Keybind & Release Delay OR Voice Sensitivity Bar
    if app.config.p2p_call.use_ptt {
        render_hotkey_rebind_row(
            app,
            ui,
            p,
            inner_w,
            "Push-to-Talk Shortcut",
            HotkeySlot::Ptt,
        );

        let mut rel_ms = app.config.p2p_call.ptt_release_ms;
        ui.allocate_ui_with_layout(
            Vec2::new(inner_w, 26.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new("Release Delay")
                        .size(12.0)
                        .color(p.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().slider_width = 160.0;
                    if ui
                        .add(egui::Slider::new(&mut rel_ms, 0..=500).suffix(" ms"))
                        .changed()
                    {
                        app.config.p2p_call.ptt_release_ms = rel_ms;
                        app.p2p_call
                            .live
                            .ptt_release_ms
                            .store(rel_ms, Ordering::Relaxed);
                        app.save_config_quiet();
                    }
                });
            },
        );
    } else {
        render_vad_sensitivity_bar(app, ui, p, true);
    }

    render_hotkey_rebind_row(
        app,
        ui,
        p,
        inner_w,
        "Toggle Mute Shortcut",
        HotkeySlot::Mute,
    );

    card_divider(ui, p);

    section_label(ui, p, "Voice Clarity & Sounds");
    let mut changed = false;
    for (label, flag) in [
        (
            "Reduce Background Rumble (80 Hz)",
            &mut app.config.p2p_call.hpf_enabled,
        ),
        ("Noise Gate", &mut app.config.p2p_call.gate_enabled),
        (
            "Auto Volume & Soft Limiter",
            &mut app.config.p2p_call.comp_limiter_enabled,
        ),
        ("Call Sounds", &mut app.config.p2p_call.chimes_enabled),
    ] {
        ui.allocate_ui_with_layout(
            Vec2::new(inner_w, 24.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(p.text_primary));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle_switch(ui, p, flag).changed() {
                        changed = true;
                    }
                });
            },
        );
    }
    if changed {
        app.p2p_call.live.sync_from_config(&app.config.p2p_call);
        app.save_config_quiet();
    }
}

// ============================================================================
// 5. ENCRYPTED SCREEN SHARE STUDIO POPOVER & INTEGRATED THEATER VIDEO STAGE
// ============================================================================

fn build_current_stream_settings(app: &VoiceLinkApp) -> ScreenStreamSettings {
    ScreenStreamSettings {
        target: app.p2p_ui.selected_target.clone(),
        resolution: app.config.p2p_call.screen_resolution,
        fps: app.config.p2p_call.screen_fps,
        show_cursor: app.config.p2p_call.screen_show_cursor,
        preview_self: app.config.p2p_call.screen_preview_self,
    }
}

fn sync_live_stream_settings_if_sharing(app: &mut VoiceLinkApp) {
    let settings = build_current_stream_settings(app);
    app.p2p_call.live.screen.update_settings(settings);
    app.save_config_quiet();
}

fn render_screen_share_popover(
    app: &mut VoiceLinkApp,
    ui: &mut Ui,
    p: &StudioPalette,
    inner_w: f32,
) {
    let in_call = matches!(app.p2p_call.state(), P2pCallState::InCall { .. });
    let sharing = app.p2p_call.live.screen.is_sharing();
    let pfs_on = app.p2p_call.telemetry.pfs_active.load(Ordering::Relaxed);

    // Header row
    ui.allocate_ui_with_layout(
        Vec2::new(inner_w, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            icon_widget(ui, FluentIcon::ScreenShare, 14.0, p.accent);
            section_label(ui, p, "Encrypted Screen Share");
            Frame::new()
                .fill(p.emerald_soft)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(6, 2))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        icon_widget(ui, FluentIcon::Lock, 10.0, p.emerald);
                        ui.label(
                            RichText::new(if pfs_on { "E2EE • PFS" } else { "E2EE" })
                                .size(9.8)
                                .strong()
                                .color(p.emerald),
                        );
                    });
                });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("×").size(15.0).color(p.text_muted))
                            .frame(false),
                    )
                    .clicked()
                {
                    app.p2p_ui.active_popover = None;
                }
                if icon_button(ui, p, FluentIcon::Refresh, "Refresh", false)
                    .on_hover_text("Refresh connected displays and open windows")
                    .clicked()
                {
                    let excl = app.native_hwnd();
                    app.p2p_ui.refresh_capture_sources(excl);
                }
            });
        },
    );

    // Tab Switcher: Entire Display vs Custom Application Window
    Frame::new()
        .fill(p.chrome_bg)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            let tab_w = ((inner_w - 10.0) * 0.5).max(120.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (tab, icon, label) in [
                    (
                        ScreenSourceTab::Displays,
                        FluentIcon::ScreenShare,
                        "Entire Screen",
                    ),
                    (
                        ScreenSourceTab::CustomWindow,
                        FluentIcon::WindowApp,
                        "Custom Window",
                    ),
                ] {
                    let active = app.p2p_ui.screen_source_tab == tab;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(tab_w, 29.0), Sense::click());
                    if ui.is_rect_visible(rect) {
                        let fill = if active {
                            p.accent
                        } else if resp.hovered() {
                            p.hover_bg
                        } else {
                            Color32::TRANSPARENT
                        };
                        let fg = if active { Color32::WHITE } else { p.text_muted };
                        ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
                        let g = ui.painter().layout_no_wrap(
                            label.to_string(),
                            FontId::proportional(12.0),
                            fg,
                        );
                        let tot = 13.5 + 6.0 + g.size().x;
                        let sx = rect.center().x - tot * 0.5;
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(
                                pos2(sx + 6.75, rect.center().y),
                                Vec2::splat(13.5),
                            ),
                            icon,
                            fg,
                        );
                        ui.painter().galley(
                            pos2(sx + 19.5, rect.center().y - g.size().y * 0.5),
                            g,
                            fg,
                        );
                    }
                    if resp.clicked() && !active {
                        app.p2p_ui.screen_source_tab = tab;
                        if tab == ScreenSourceTab::CustomWindow
                            && app.p2p_ui.cached_windows.is_empty()
                        {
                            let excl = app.native_hwnd();
                            app.p2p_ui.refresh_capture_sources(excl);
                        }
                    }
                }
            });
        });

    // Source Picker List
    let row_w = (inner_w - 8.0).max(220.0);
    match app.p2p_ui.screen_source_tab {
        ScreenSourceTab::Displays => {
            if app.p2p_ui.cached_monitors.is_empty() {
                app.p2p_ui.cached_monitors = list_monitors();
            }
            egui::ScrollArea::vertical()
                .id_salt("p2p_screen_monitors")
                .max_height(126.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let monitors = app.p2p_ui.cached_monitors.clone();
                    for mon in &monitors {
                        let is_sel = matches!(
                            app.p2p_ui.selected_target,
                            CaptureTarget::Monitor { index } if index == mon.index
                        );
                        let hz_badge = if mon.refresh_hz >= 100 {
                            Some("120Hz+ Ready")
                        } else {
                            None
                        };
                        if discord_device_row(ui, p, row_w, &mon.label, hz_badge, is_sel) {
                            app.p2p_ui.selected_target =
                                CaptureTarget::Monitor { index: mon.index };
                            sync_live_stream_settings_if_sharing(app);
                        }
                    }
                });
        }
        ScreenSourceTab::CustomWindow => {
            ui.add_sized(
                Vec2::new(inner_w, 28.0),
                egui::TextEdit::singleline(&mut app.p2p_ui.window_filter)
                    .hint_text("Search open application windows..."),
            );
            let needle = app.p2p_ui.window_filter.trim().to_ascii_lowercase();
            let windows: Vec<WindowInfo> = app
                .p2p_ui
                .cached_windows
                .iter()
                .filter(|w| needle.is_empty() || w.title.to_ascii_lowercase().contains(&needle))
                .cloned()
                .collect();

            if windows.is_empty() {
                Frame::new()
                    .fill(p.chrome_bg)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(inner_w - 24.0);
                        ui.label(
                            RichText::new(if app.p2p_ui.cached_windows.is_empty() {
                                "No capturable application windows detected — click Refresh above."
                            } else {
                                "No open windows match your search filter."
                            })
                            .size(11.3)
                            .color(p.text_muted),
                        );
                    });
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("p2p_screen_windows")
                    .max_height(148.0)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        for win in &windows {
                            let is_sel = matches!(
                                app.p2p_ui.selected_target,
                                CaptureTarget::Window { hwnd, .. } if hwnd == win.hwnd
                            );
                            let dim_tag = if win.minimized {
                                "Minimized".to_string()
                            } else {
                                format!("{}×{}", win.width, win.height)
                            };
                            if discord_device_row(ui, p, row_w, &win.title, Some(&dim_tag), is_sel)
                            {
                                app.p2p_ui.selected_target = CaptureTarget::Window {
                                    hwnd: win.hwnd,
                                    title: win.title.clone(),
                                };
                                sync_live_stream_settings_if_sharing(app);
                            }
                        }
                    });
            }
        }
    }

    card_divider(ui, p);

    // Resolution Selector (720p | 1080p | 1440p QHD | Native)
    ui.allocate_ui_with_layout(
        Vec2::new(inner_w, 28.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(RichText::new("Resolution").size(12.0).color(p.text_primary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut res = app.config.p2p_call.screen_resolution;
                if segmented_control(
                    ui,
                    p,
                    &[
                        (ScreenResPreset::Res720p, "720p"),
                        (ScreenResPreset::Res1080p, "1080p"),
                        (ScreenResPreset::Res1440p, "1440p QHD"),
                        (ScreenResPreset::ResNative, "Native"),
                    ],
                    &mut res,
                    true,
                ) {
                    app.config.p2p_call.screen_resolution = res;
                    sync_live_stream_settings_if_sharing(app);
                }
            });
        },
    );

    // Ensure eligibility check reflects currently selected monitor/window refresh rate
    let target_hz = crate::screen::detect_target_refresh_hz(&app.p2p_ui.selected_target);
    if !sharing {
        app.p2p_call
            .live
            .screen
            .update_settings(build_current_stream_settings(app));
    }
    let _ = target_hz;
    let elig = app.p2p_call.live.screen.evaluate_120fps_eligibility();
    let checklist_tip = elig.tooltip_checklist();

    // Frame Rate Selector (30 FPS | 60 FPS | 120 FPS gated by network & hardware eligibility)
    ui.allocate_ui_with_layout(
        Vec2::new(inner_w, 30.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(RichText::new("Frame Rate").size(12.0).color(p.text_primary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Frame::new()
                    .fill(p.surface_bg)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            for (preset, lbl) in [
                                (ScreenFpsPreset::Fps30, "30 FPS"),
                                (ScreenFpsPreset::Fps60, "60 FPS"),
                                (
                                    ScreenFpsPreset::Fps120,
                                    if elig.eligible {
                                        "120 FPS ⚡"
                                    } else {
                                        "120 FPS 🔒"
                                    },
                                ),
                            ] {
                                let is_120 = preset == ScreenFpsPreset::Fps120;
                                let selected = app.config.p2p_call.screen_fps == preset;
                                let allowed = !is_120 || elig.eligible;
                                let fill = if selected {
                                    if is_120 && !elig.eligible {
                                        p.amber
                                    } else {
                                        p.accent
                                    }
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let fg = if selected {
                                    Color32::WHITE
                                } else if allowed {
                                    p.text_muted
                                } else {
                                    p.text_muted.gamma_multiply(0.50)
                                };
                                let resp = ui.add(
                                    egui::Button::new(RichText::new(lbl).size(11.8).color(fg))
                                        .fill(fill)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(4))
                                        .min_size(Vec2::new(72.0, 24.0)),
                                );
                                let resp = if is_120 {
                                    resp.on_hover_text(&checklist_tip)
                                } else {
                                    resp
                                };
                                if resp.clicked() && allowed && !selected {
                                    app.config.p2p_call.screen_fps = preset;
                                    sync_live_stream_settings_if_sharing(app);
                                }
                            }
                        });
                    });
            });
        },
    );

    // Live 120 FPS Eligibility Banner / Pill
    let auto_capped = sharing
        && app.config.p2p_call.screen_fps == ScreenFpsPreset::Fps120
        && app.p2p_call.live.screen.is_auto_capped_from_120();
    let (elig_bg, elig_col, elig_txt) = if elig.eligible {
        (
            p.emerald_soft,
            p.emerald,
            format!("⚡ {}", elig.summary_reason()),
        )
    } else if auto_capped {
        (
            p.amber_soft,
            p.amber,
            format!("Auto-stepped to 60 FPS — {}", elig.summary_reason()),
        )
    } else {
        (
            p.chrome_bg,
            p.text_muted,
            format!("120 FPS Locked — {}", elig.summary_reason()),
        )
    };
    Frame::new()
        .fill(elig_bg)
        .stroke(Stroke::new(
            1.0_f32,
            if elig.eligible || auto_capped {
                elig_col.gamma_multiply(0.45)
            } else {
                p.border
            },
        ))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(inner_w - 20.0);
            ui.label(RichText::new(elig_txt).size(11.0).color(elig_col));
        })
        .response
        .on_hover_text(&checklist_tip);

    // Cursor & Self-Preview Toggles
    ui.allocate_ui_with_layout(
        Vec2::new(inner_w, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                RichText::new("Show Mouse Cursor")
                    .size(12.0)
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle_switch(ui, p, &mut app.config.p2p_call.screen_show_cursor).changed() {
                    sync_live_stream_settings_if_sharing(app);
                }
            });
        },
    );
    ui.allocate_ui_with_layout(
        Vec2::new(inner_w, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                RichText::new("Preview Stream on Stage")
                    .size(12.0)
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle_switch(ui, p, &mut app.config.p2p_call.screen_preview_self).changed() {
                    sync_live_stream_settings_if_sharing(app);
                }
            });
        },
    );

    // Primary Start / Stop CTA
    ui.add_space(2.0);
    if sharing {
        let tx_fps = app.p2p_call.live.screen.measured_tx_fps();
        let tx_mbps = app.p2p_call.live.screen.tx_bitrate_mbps();
        let target_lbl = app
            .p2p_ui
            .selected_target
            .summary_label(&app.p2p_ui.cached_monitors);
        ui.label(
            RichText::new(format!(
                "Streaming {} • {:.0} FPS • {:.1} Mbps",
                truncate_end(&target_lbl, 28),
                if tx_fps > 0.5 {
                    tx_fps
                } else {
                    app.p2p_call.live.screen.effective_target_fps() as f32
                },
                tx_mbps
            ))
            .monospace()
            .size(10.8)
            .color(p.emerald),
        );

        if ui
            .add(
                egui::Button::new(
                    RichText::new("Stop Screen Share")
                        .size(12.8)
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(p.rose)
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(inner_w, 34.0)),
            )
            .clicked()
        {
            app.p2p_call.live.screen.stop();
            app.p2p_ui.active_popover = None;
        }
    } else {
        if !in_call {
            ui.label(
                RichText::new(
                    "Screen sharing unlocks as soon as your friend connects to the call.",
                )
                .size(11.0)
                .color(p.amber),
            );
        }
        ui.add_enabled_ui(in_call, |ui| {
            let eff_fps =
                if app.config.p2p_call.screen_fps == ScreenFpsPreset::Fps120 && !elig.eligible {
                    app.config.p2p_call.screen_fps = ScreenFpsPreset::Fps60;
                    60
                } else {
                    app.config.p2p_call.screen_fps.target_fps()
                };
            let btn_lbl = format!(
                "Start Encrypted Stream ({} • {} FPS)",
                app.config.p2p_call.screen_resolution.label(),
                eff_fps
            );
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(btn_lbl)
                            .size(12.8)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(p.accent)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(inner_w, 36.0)),
                )
                .clicked()
            {
                app.save_config_quiet();
                let settings = build_current_stream_settings(app);
                app.p2p_call.live.screen.start(settings);
                app.p2p_ui.active_popover = None;
            }
        });
    }
}

fn ensure_stream_texture<'a>(
    ctx: &egui::Context,
    slot: &'a mut Option<(u32, TextureHandle)>,
    tex_name: &str,
    frame: &DecodedStreamFrame,
) -> &'a TextureHandle {
    let needs_upload = slot.as_ref().is_none_or(|(id, _)| *id != frame.frame_id);
    if needs_upload {
        let tex = ctx.load_texture(tex_name, (*frame.image).clone(), TextureOptions::LINEAR);
        *slot = Some((frame.frame_id, tex));
    }
    &slot.as_ref().unwrap().1
}

/// Integrated Discord-style Theater Video Stage + Compact Speaking Participant Strip.
fn render_video_theater_stage(
    app: &mut VoiceLinkApp,
    ui: &mut Ui,
    p: &StudioPalette,
    stage_w: f32,
    stage_h: f32,
    peer_video: Option<&DecodedStreamFrame>,
    self_video: Option<&DecodedStreamFrame>,
) {
    let both_available = peer_video.is_some() && self_video.is_some();
    let showing_self = match (peer_video, self_video) {
        (Some(_), Some(_)) => app.p2p_ui.prefer_self_preview,
        (None, Some(_)) => true,
        _ => false,
    };
    let Some(active_frame) = (if showing_self { self_video } else { peer_video }) else {
        return;
    };

    let peer_status = app.p2p_call.peer_status();
    let peer_name = if peer_status.display_name.is_empty() {
        "Friend".to_string()
    } else {
        peer_status.display_name.clone()
    };
    let self_name = if app.config.p2p_call.display_name.trim().is_empty() {
        "You".to_string()
    } else {
        app.config.p2p_call.display_name.trim().to_string()
    };

    let focus = app.p2p_ui.stage_focus_mode;
    let strip_h = if focus { 0.0 } else { 62.0 };
    let gap_y = if focus { 0.0 } else { 10.0 };
    let video_h = (stage_h - strip_h - gap_y - 6.0).max(170.0);
    let video_w = (stage_w - 8.0).max(320.0);

    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        let (canvas_rect, _) = ui.allocate_exact_size(Vec2::new(video_w, video_h), Sense::hover());

        // Upload/reuse bilinear GPU texture only when frame_id advances
        let tex_id = {
            let ctx = ui.ctx().clone();
            let tex = if showing_self {
                ensure_stream_texture(
                    &ctx,
                    &mut app.p2p_ui.self_preview_tex,
                    "p2p-self-screen-preview",
                    active_frame,
                )
            } else {
                ensure_stream_texture(
                    &ctx,
                    &mut app.p2p_ui.peer_stream_tex,
                    "p2p-peer-screen-stream",
                    active_frame,
                )
            };
            tex.id()
        };

        if ui.is_rect_visible(canvas_rect) {
            let painter = ui.painter();
            painter.rect(
                canvas_rect,
                CornerRadius::same(14),
                Color32::BLACK,
                Stroke::new(1.0_f32, p.border),
                StrokeKind::Inside,
            );

            // Fit video aspect-ratio inside canvas below 38px top HUD bar
            let hud_h = 38.0;
            let view_area = Rect::from_min_max(
                pos2(canvas_rect.left() + 4.0, canvas_rect.top() + hud_h),
                pos2(canvas_rect.right() - 4.0, canvas_rect.bottom() - 4.0),
            );
            let fw = active_frame.width.max(1) as f32;
            let fh = active_frame.height.max(1) as f32;
            let scale = (view_area.width() / fw).min(view_area.height() / fh);
            let draw_size = Vec2::new((fw * scale).max(1.0), (fh * scale).max(1.0));
            let img_rect = Rect::from_center_size(view_area.center(), draw_size);

            painter.image(
                tex_id,
                img_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );

            // Top HUD bar background
            let hud_bg_rect = Rect::from_min_size(
                pos2(canvas_rect.left() + 1.0, canvas_rect.top() + 1.0),
                Vec2::new(canvas_rect.width() - 2.0, hud_h - 1.0),
            );
            painter.rect_filled(
                hud_bg_rect,
                CornerRadius {
                    nw: 13,
                    ne: 13,
                    sw: 0,
                    se: 0,
                },
                p.card_bg.gamma_multiply(0.94),
            );
        }

        // Interactive Top HUD controls inside the theater frame
        let hud_inner = Rect::from_min_size(
            pos2(canvas_rect.left() + 12.0, canvas_rect.top() + 5.0),
            Vec2::new(canvas_rect.width() - 24.0, 28.0),
        );
        ui.allocate_new_ui(
            UiBuilder::new()
                .max_rect(hud_inner)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                // LIVE red pill
                Frame::new()
                    .fill(p.rose)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(7, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("● LIVE")
                                .size(10.2)
                                .strong()
                                .color(Color32::WHITE),
                        );
                    });

                let src_kind = if active_frame.is_custom_window {
                    "Window"
                } else {
                    "Screen"
                };
                let title = if showing_self {
                    format!("Your {src_kind} Preview")
                } else {
                    format!("{}'s {src_kind}", truncate_end(&peer_name, 18))
                };
                ui.label(
                    RichText::new(title)
                        .size(12.2)
                        .strong()
                        .color(p.text_primary),
                );

                // Live Resolution + FPS + Mbps badge
                let live_fps = if showing_self {
                    let m = app.p2p_call.live.screen.measured_tx_fps();
                    if m > 0.5 {
                        m
                    } else {
                        active_frame.fps_hint as f32
                    }
                } else {
                    let m = app.p2p_call.live.screen.measured_rx_fps();
                    if m > 0.5 {
                        m
                    } else {
                        active_frame.fps_hint as f32
                    }
                };
                let live_mbps = if showing_self {
                    app.p2p_call.live.screen.tx_bitrate_mbps()
                } else {
                    app.p2p_call.live.screen.rx_bitrate_mbps()
                };
                let res_tag = if active_frame.height >= 1400 || active_frame.width >= 2500 {
                    "1440p QHD".to_string()
                } else if active_frame.height >= 1050 || active_frame.width >= 1900 {
                    "1080p".to_string()
                } else if active_frame.height >= 700 {
                    "720p".to_string()
                } else {
                    format!("{}×{}", active_frame.width, active_frame.height)
                };
                let bolt = if active_frame.auto_120_active || live_fps >= 95.0 {
                    " ⚡"
                } else {
                    ""
                };
                let tech_str = if live_mbps > 0.05 {
                    format!("{res_tag} • {live_fps:.0} FPS{bolt} • {live_mbps:.1} Mbps")
                } else {
                    format!("{res_tag} • {live_fps:.0} FPS{bolt}")
                };
                Frame::new()
                    .fill(p.surface_bg)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 2))
                    .show(ui, |ui| {
                        ui.label(RichText::new(tech_str).monospace().size(10.5).color(
                            if active_frame.auto_120_active {
                                p.emerald
                            } else {
                                p.text_muted
                            },
                        ));
                    });

                // Right-aligned HUD actions
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    let focus_icon = if app.p2p_ui.stage_focus_mode {
                        FluentIcon::Minimize
                    } else {
                        FluentIcon::Maximize
                    };
                    let focus_lbl = if app.p2p_ui.stage_focus_mode {
                        "Tiles"
                    } else {
                        "Focus"
                    };
                    if icon_button(ui, p, focus_icon, focus_lbl, app.p2p_ui.stage_focus_mode)
                        .on_hover_text("Toggle Cinema Focus mode")
                        .clicked()
                    {
                        app.p2p_ui.stage_focus_mode = !app.p2p_ui.stage_focus_mode;
                    }

                    if icon_button(ui, p, FluentIcon::WindowApp, "Pop Out", false)
                        .on_hover_text("Detach stream into a resizable floating window")
                        .clicked()
                    {
                        app.p2p_ui.stage_popout = true;
                    }

                    if showing_self
                        && icon_button(ui, p, FluentIcon::EyeOff, "Hide Preview", false)
                            .on_hover_text(
                                "Hide local preview while continuing to stream to friend",
                            )
                            .clicked()
                    {
                        app.config.p2p_call.screen_preview_self = false;
                        sync_live_stream_settings_if_sharing(app);
                    }

                    if both_available {
                        let toggle_lbl = if showing_self {
                            "Watch Friend"
                        } else {
                            "My Preview"
                        };
                        if icon_button(ui, p, FluentIcon::ScreenShare, toggle_lbl, showing_self)
                            .clicked()
                        {
                            app.p2p_ui.prefer_self_preview = !app.p2p_ui.prefer_self_preview;
                        }
                    }
                });
            },
        );
    });

    if focus {
        return;
    }

    // Compact Speaking-Reactive Participant Strip below Theater Video
    ui.add_space(gap_y);
    let self_muted = app.p2p_call.live.is_mic_muted();
    let self_deafened = app.p2p_call.live.deafened.load(Ordering::Relaxed);
    let self_speaking = app.p2p_call.live.local_speaking.load(Ordering::Relaxed);
    let peer_speaking = !self_deafened
        && (app.p2p_call.live.peer_speaking.load(Ordering::Relaxed)
            || peer_status.remote_speaking_flag);

    let strip_gap = 12.0;
    let card_w = ((video_w - strip_gap) * 0.5).max(160.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(4.0);

        render_compact_participant_strip_card(
            ui,
            p,
            card_w,
            strip_h,
            &self_name,
            Color32::from_rgb(88, 101, 242),
            self_speaking,
            self_muted,
            self_deafened,
            app.p2p_call.live.screen.is_sharing(),
            None,
        );

        ui.add_space(strip_gap);

        let mut vol = app.config.p2p_call.peer_volume;
        if render_compact_participant_strip_card(
            ui,
            p,
            card_w,
            strip_h,
            &peer_name,
            Color32::from_rgb(16, 163, 127),
            peer_speaking,
            peer_status.muted,
            peer_status.deafened,
            peer_video.is_some(),
            Some(&mut vol),
        ) {
            app.config.p2p_call.peer_volume = vol;
            app.p2p_call.live.set_peer_volume(vol);
            app.save_config_quiet();
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_compact_participant_strip_card(
    ui: &mut Ui,
    p: &StudioPalette,
    width: f32,
    height: f32,
    name: &str,
    avatar_bg: Color32,
    speaking: bool,
    muted: bool,
    deafened: bool,
    streaming: bool,
    peer_vol: Option<&mut f32>,
) -> bool {
    let mut vol_changed = false;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(12),
            p.card_bg,
            Stroke::new(
                if speaking { 2.0_f32 } else { 1.0_f32 },
                if speaking { p.emerald } else { p.border },
            ),
            StrokeKind::Inside,
        );

        let av_c = pos2(rect.left() + 28.0, rect.center().y);
        if speaking {
            painter.circle_stroke(av_c, 19.5, Stroke::new(2.2_f32, p.emerald));
        }
        painter.circle_filled(av_c, 16.5, avatar_bg);
        painter.text(
            av_c,
            Align2::CENTER_CENTER,
            extract_initials(name),
            FontId::proportional(12.2),
            Color32::WHITE,
        );

        let mut x = rect.left() + 54.0;
        let (mic_icon, mic_col) = if deafened {
            (FluentIcon::HeadphonesOff, p.rose)
        } else if muted {
            (FluentIcon::MicrophoneOff, p.rose)
        } else {
            (
                FluentIcon::Microphone,
                if speaking { p.emerald } else { p.text_muted },
            )
        };
        paint_icon(
            painter,
            Rect::from_center_size(pos2(x + 6.5, rect.center().y), Vec2::splat(13.0)),
            mic_icon,
            mic_col,
        );
        x += 18.0;

        painter.text(
            pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            truncate_end(name, 16),
            FontId::proportional(12.8),
            p.text_primary,
        );

        if streaming && peer_vol.is_none() {
            let live_rect = Rect::from_min_size(
                pos2(rect.right() - 62.0, rect.center().y - 10.0),
                Vec2::new(50.0, 20.0),
            );
            painter.rect_filled(live_rect, CornerRadius::same(6), p.rose_soft);
            painter.text(
                live_rect.center(),
                Align2::CENTER_CENTER,
                "LIVE",
                FontId::proportional(10.0),
                p.rose,
            );
        }
    }

    if let Some(vol) = peer_vol {
        let vol_rect = Rect::from_min_size(
            pos2(rect.right() - 150.0, rect.center().y - 14.0),
            Vec2::new(138.0, 28.0),
        );
        ui.allocate_new_ui(
            UiBuilder::new()
                .max_rect(vol_rect)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                let mut pct = (*vol * 100.0).round();
                ui.spacing_mut().slider_width = 72.0;
                ui.spacing_mut().item_spacing.x = 5.0;
                let resp = ui.add(
                    egui::Slider::new(&mut pct, 0.0..=200.0)
                        .suffix("%")
                        .fixed_decimals(0),
                );
                if resp.double_clicked() {
                    *vol = 1.0;
                    vol_changed = true;
                } else if resp.changed() {
                    *vol = (pct / 100.0).clamp(0.0, 2.0);
                    vol_changed = true;
                }
                icon_widget(ui, FluentIcon::Speaker, 13.0, p.text_muted);
            },
        );
    }

    vol_changed
}

/// Optional detachable floating window when user clicks `Pop Out` on the Theater Stage HUD.
pub fn render_popout_stream_window(app: &mut VoiceLinkApp, ctx: &egui::Context, p: &StudioPalette) {
    if !app.p2p_ui.stage_popout || !matches!(app.p2p_call.state(), P2pCallState::InCall { .. }) {
        return;
    }
    let peer_video = app.p2p_call.live.screen.latest_peer_frame();
    let self_video = if app.config.p2p_call.screen_preview_self {
        app.p2p_call.live.screen.latest_local_preview()
    } else {
        None
    };
    let showing_self = match (&peer_video, &self_video) {
        (Some(_), Some(_)) => app.p2p_ui.prefer_self_preview,
        (None, Some(_)) => true,
        _ => false,
    };
    let Some(frame) = (if showing_self {
        self_video.as_ref()
    } else {
        peer_video.as_ref()
    }) else {
        app.p2p_ui.stage_popout = false;
        return;
    };

    let mut open = true;
    egui::Window::new("Encrypted Screen Stream")
        .open(&mut open)
        .default_size(Vec2::new(760.0, 460.0))
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{}×{} • {} FPS • 🔒 E2EE",
                        frame.width, frame.height, frame.fps_hint
                    ))
                    .monospace()
                    .size(11.2)
                    .color(p.emerald),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, p, FluentIcon::Minimize, "Dock to Stage", false).clicked() {
                        app.p2p_ui.stage_popout = false;
                    }
                });
            });
            let tex = if showing_self {
                ensure_stream_texture(
                    ctx,
                    &mut app.p2p_ui.self_preview_tex,
                    "p2p-self-screen-preview",
                    frame,
                )
            } else {
                ensure_stream_texture(
                    ctx,
                    &mut app.p2p_ui.peer_stream_tex,
                    "p2p-peer-screen-stream",
                    frame,
                )
            };
            ui.add(
                egui::Image::new(tex)
                    .max_size(ui.available_size().max(Vec2::new(160.0, 100.0)))
                    .corner_radius(CornerRadius::same(8)),
            );
        });
    if !open {
        app.p2p_ui.stage_popout = false;
    }
}

// ============================================================================
// REUSABLE DISCORD WIDGETS (VAD BAR, HOTKEY BINDER, SIGNAL BARS)
// ============================================================================

fn render_vad_sensitivity_bar(
    app: &mut VoiceLinkApp,
    ui: &mut Ui,
    p: &StudioPalette,
    live_active: bool,
) {
    let w = ui.available_width().max(160.0);
    ui.allocate_ui_with_layout(
        Vec2::new(w, 22.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                RichText::new("Input Sensitivity")
                    .size(12.0)
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle_switch(ui, p, &mut app.config.p2p_call.vad_auto).changed() {
                    app.p2p_call
                        .live
                        .vad_auto
                        .store(app.config.p2p_call.vad_auto, Ordering::Relaxed);
                    app.save_config_quiet();
                }
                ui.label(RichText::new("Auto").size(11.3).color(p.text_muted));
            });
        },
    );

    let bar_h = 18.0;
    let sense = if app.config.p2p_call.vad_auto {
        Sense::hover()
    } else {
        Sense::click_and_drag()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, bar_h), sense);

    if !app.config.p2p_call.vad_auto && (resp.dragged() || resp.clicked()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            let norm = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
            let db = -60.0 + norm * 50.0;
            app.config.p2p_call.vad_threshold_db = db;
            app.p2p_call.live.set_vad_threshold_db(db);
            app.save_config_quiet();
        }
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let db_to_x = |db: f32| {
            let norm = ((db.clamp(-60.0, -10.0) + 60.0) / 50.0).clamp(0.0, 1.0);
            rect.left() + norm * rect.width()
        };

        painter.rect(
            rect,
            CornerRadius::same(9),
            p.chrome_bg,
            Stroke::new(1.0_f32, p.border),
            StrokeKind::Inside,
        );

        let thresh_db = if app.config.p2p_call.vad_auto {
            app.p2p_call.live.vad_effective_db()
        } else {
            app.config.p2p_call.vad_threshold_db
        };
        let thresh_x = db_to_x(thresh_db);

        let quiet_rect = Rect::from_min_max(
            pos2(rect.left() + 1.0, rect.top() + 1.0),
            pos2(thresh_x, rect.bottom() - 1.0),
        );
        painter.rect_filled(
            quiet_rect,
            CornerRadius::same(8),
            p.amber.gamma_multiply(0.10),
        );

        let level_db = if live_active {
            app.p2p_ui.smooth_vad_db
        } else {
            -60.0
        };
        let level_x = db_to_x(level_db);
        if level_x > rect.left() + 2.0 {
            let lvl_rect = Rect::from_min_max(
                pos2(rect.left() + 2.0, rect.top() + 3.0),
                pos2(level_x, rect.bottom() - 3.0),
            );
            let col = if level_db >= thresh_db {
                p.emerald
            } else {
                p.amber.gamma_multiply(0.80)
            };
            painter.rect_filled(lvl_rect, CornerRadius::same(6), col);
        }

        let marker_col = if app.config.p2p_call.vad_auto {
            p.accent
        } else {
            Color32::WHITE
        };
        painter.line_segment(
            [
                pos2(thresh_x, rect.top() + 1.0),
                pos2(thresh_x, rect.bottom() - 1.0),
            ],
            Stroke::new(2.5_f32, marker_col),
        );
        if !app.config.p2p_call.vad_auto {
            painter.circle_filled(pos2(thresh_x, rect.center().y), 7.0, Color32::WHITE);
        }
    }
}

fn render_hotkey_rebind_row(
    app: &mut VoiceLinkApp,
    ui: &mut Ui,
    p: &StudioPalette,
    width: f32,
    title: &str,
    slot: HotkeySlot,
) {
    let is_recording = app.p2p_ui.recording_hotkey == Some(slot);
    let current_label = match slot {
        HotkeySlot::Ptt => app.config.p2p_call.ptt_hotkey.label.clone(),
        HotkeySlot::Mute => app
            .config
            .p2p_call
            .mute_hotkey
            .as_ref()
            .map(|b| b.label.clone())
            .unwrap_or_else(|| "None".to_string()),
    };

    ui.allocate_ui_with_layout(
        Vec2::new(width, 28.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(RichText::new(title).size(12.0).color(p.text_primary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if slot == HotkeySlot::Mute
                    && app.config.p2p_call.mute_hotkey.is_some()
                    && !is_recording
                    && ui
                        .add(
                            egui::Button::new(
                                RichText::new("Clear").size(10.8).color(p.text_muted),
                            )
                            .fill(p.surface_bg)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(42.0, 26.0)),
                        )
                        .clicked()
                {
                    app.config.p2p_call.mute_hotkey = None;
                    app.save_config_quiet();
                }

                let btn_text = if is_recording {
                    "Press any key...".to_string()
                } else {
                    current_label
                };
                let fill = if is_recording {
                    p.amber_soft
                } else {
                    p.surface_bg
                };
                let stroke = if is_recording { p.amber } else { p.border };
                let fg = if is_recording {
                    p.amber
                } else {
                    p.text_primary
                };
                let resp = ui
                    .add(
                        egui::Button::new(RichText::new(btn_text).monospace().size(11.3).color(fg))
                            .fill(fill)
                            .stroke(Stroke::new(1.0_f32, stroke))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(124.0, 26.0)),
                    )
                    .on_hover_text(
                        "Click and press any keyboard key or Mouse4/Mouse5 (Esc cancels)",
                    );
                if resp.clicked() {
                    if is_recording {
                        app.p2p_ui.recording_hotkey = None;
                    } else {
                        app.p2p_hotkeys.begin_recording();
                        app.p2p_ui.recording_hotkey = Some(slot);
                    }
                }
            });
        },
    );
}

fn signal_bars_widget(
    ui: &mut Ui,
    p: &StudioPalette,
    active_bars: u8,
    color: Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(18.0, 14.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let heights = [5.0_f32, 9.0, 13.0];
        let bar_w = 4.0;
        let gap = 2.0;
        for (i, &h) in heights.iter().enumerate() {
            let x = rect.left() + i as f32 * (bar_w + gap);
            let br = Rect::from_min_max(pos2(x, rect.bottom() - h), pos2(x + bar_w, rect.bottom()));
            let col = if (i as u8) < active_bars {
                color
            } else {
                p.border
            };
            painter.rect_filled(br, CornerRadius::same(1), col);
        }
    }
    resp
}

fn quick_chip(ui: &mut Ui, p: &StudioPalette, dot_col: Color32, text: &str) -> bool {
    let resp = Frame::new()
        .fill(p.surface_bg)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (d, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                ui.painter().circle_filled(d.center(), 3.0, dot_col);
                ui.label(RichText::new(text).size(11.3).color(p.text_primary));
            });
        })
        .response
        .interact(Sense::click());
    resp.clicked()
}

fn toggle_popover(slot: &mut Option<DockPopover>, target: DockPopover) {
    if *slot == Some(target) {
        *slot = None;
    } else {
        *slot = Some(target);
    }
}

fn format_timer(d: Duration) -> String {
    let total = d.as_secs();
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn extract_initials(name: &str) -> String {
    let mut chars = Vec::new();
    for word in name.split_whitespace() {
        if let Some(ch) = word.chars().next() {
            chars.push(ch.to_ascii_uppercase());
            if chars.len() == 2 {
                break;
            }
        }
    }
    if chars.is_empty() {
        "VL".to_string()
    } else if chars.len() == 1 {
        let mut it = name.chars();
        let a = it.next().unwrap_or('V').to_ascii_uppercase();
        if let Some(b) = it.next() {
            format!("{a}{}", b.to_ascii_uppercase())
        } else {
            a.to_string()
        }
    } else {
        chars.into_iter().collect()
    }
}

fn truncate_end(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let head: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    }
}

fn apply_parsed_invite(app: &mut VoiceLinkApp, raw: &str) {
    match parse_invite_link(raw) {
        Ok(parsed) => {
            app.config.p2p_call.target_address = parsed.host;
            if let Some(port) = parsed.port {
                app.config.p2p_call.port = port;
                app.p2p_ui.port_input = port.to_string();
            }
            app.save_config_quiet();
            app.p2p_call.clear_banner();
        }
        Err(e) => {
            app.p2p_call.set_banner(BannerLevel::Warning, e);
        }
    }
}

fn paste_invite_from_clipboard(app: &mut VoiceLinkApp) {
    match read_clipboard_text() {
        Some(text) if !text.trim().is_empty() => {
            apply_parsed_invite(app, &text);
        }
        _ => {
            app.p2p_call.set_banner(
                BannerLevel::Info,
                "Clipboard is empty — copy an invite link or paste it into the box.",
            );
        }
    }
}

#[cfg(windows)]
fn read_clipboard_text() -> Option<String> {
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, OpenClipboard,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;

    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let result = (|| {
            let handle = GetClipboardData(CF_UNICODETEXT);
            if handle.is_null() {
                return None;
            }
            let max_u16 = (GlobalSize(handle as _) / 2).min(4096);
            if max_u16 == 0 {
                return None;
            }
            let ptr = GlobalLock(handle as _) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while len < max_u16 && *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(handle as _);
            Some(text)
        })();
        let _ = CloseClipboard();
        result
    }
}

#[cfg(target_os = "macos")]
fn read_clipboard_text() -> Option<String> {
    let out = std::process::Command::new("pbpaste").output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn read_clipboard_text() -> Option<String> {
    for (cmd, args) in [
        ("wl-paste", &["--no-newline"][..]),
        ("xclip", &["-o", "-selection", "clipboard"][..]),
        ("xsel", &["-ob"][..]),
    ] {
        if let Ok(out) = std::process::Command::new(cmd).args(args).output() {
            if out.status.success() {
                if let Ok(text) = String::from_utf8(out.stdout) {
                    return Some(text);
                }
            }
        }
    }
    None
}
