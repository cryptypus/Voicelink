mod audio;
mod config;
mod crypto;
mod dsp;
mod hotkeys;
mod network;
mod p2p_call;

mod ui;

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "VoiceLink",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1080.0, 780.0])
                .with_min_inner_size([840.0, 610.0]),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(ui::App::new(&cc.egui_ctx)))),
    )
}
