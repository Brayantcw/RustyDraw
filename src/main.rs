mod app;
mod canvas;
mod components;
mod export;
mod icons;
mod model;
mod packs;
mod present;
mod render;
mod routing;
mod sample;
mod svg;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("RustyDraw")
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native("RustyDraw", options, Box::new(|cc| Ok(Box::new(app::RustyDraw::new(cc)))))
}
