mod actions;
mod app;
mod board;
mod editor;
mod indicators;
mod smartset;
mod storage;
mod theme;

use eframe::egui;
use std::path::PathBuf;

fn main() -> eframe::Result {
    let folder = std::env::args_os().nth(1).map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(env!("CARGO_PKG_NAME"))
            .with_inner_size([1300., 820.])
            .with_min_inner_size([990., 650.])
            .with_icon(theme::icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Keyglen",
        options,
        Box::new(move |cc| {
            theme::configure(&cc.egui_ctx);
            Ok(Box::new(app::App::new(folder)?))
        }),
    )
}
