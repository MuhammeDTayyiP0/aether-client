#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod i18n;
mod links;
mod models;
mod netprobe;
mod shader;
mod spring;
mod store;
mod sysproxy;
mod tray;
mod ui;

use crate::tray::ICON_128_PNG;
use crate::ui::AetherApp;

fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(ICON_128_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Aether")
        .with_inner_size([880.0, 620.0])
        .with_min_inner_size([740.0, 540.0])
        .with_resizable(true);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        vsync: true,
        multisampling: 4,
        ..Default::default()
    };

    eframe::run_native(
        "Aether",
        options,
        Box::new(|cc| Ok(Box::new(AetherApp::new(cc)))),
    )
}
