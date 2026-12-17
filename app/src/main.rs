#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod embedded;
mod icons;
mod money;
mod net;
mod registry;
mod state;
mod theme;
mod ui;
mod vault;
mod worker;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Vale")
            .with_app_id("vale")
            .with_inner_size([1360.0, 880.0])
            .with_min_inner_size([1080.0, 680.0]),
        ..Default::default()
    };

    eframe::run_native("Vale", options, Box::new(|cc| Ok(Box::new(ui::App::new(cc)))))
}
