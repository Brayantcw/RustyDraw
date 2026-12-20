mod app;
mod canvas;
mod cli;
mod components;
mod export;
mod icons;
mod layout;
mod model;
mod packs;
mod present;
mod render;
mod routing;
mod sample;
mod svg;
mod ui;

fn main() -> eframe::Result {
    if let Some(command) = std::env::args_os().nth(1)
        && !command.to_string_lossy().starts_with("-psn_")
    {
        if let Err(error) = cli::run() {
            eprintln!("{}", serde_json::json!({"error": error}));
            std::process::exit(1);
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("RustyDraw")
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([800.0, 500.0])
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native("RustyDraw", options, Box::new(|cc| Ok(Box::new(app::RustyDraw::new(cc)))))
}

/// The window and Dock icon when running outside the .app bundle (e.g. `cargo run`).
fn app_icon() -> eframe::egui::IconData {
    icons::rasterize(include_bytes!("../assets/icon.svg"), 256)
        .map(|img| eframe::egui::IconData {
            width: img.width() as u32,
            height: img.height() as u32,
            rgba: img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect(),
        })
        .unwrap_or_default()
}
