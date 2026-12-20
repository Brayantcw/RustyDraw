//! Raster export: PNG files and images on the system clipboard, rendered from the SVG export.

use crate::icons::fonts;
use crate::model::{Document, Id};
use eframe::egui::Pos2;
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;

/// Renders the document at `scale` (2.0 for crisp Retina images).
pub fn render(doc: &Document, routes: &HashMap<Id, Vec<Pos2>>, scale: f32) -> Result<tiny_skia::Pixmap, String> {
    let svg = crate::svg::export(doc, routes);
    let opts = usvg::Options::default();
    let res = usvg::Resolvers { font: fonts(), ..Default::default() };
    let tree = usvg::Tree::from_str(&svg, &opts, &res).map_err(|e| e.to_string())?;
    let size = tree.size();
    let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
    let mut pm = tiny_skia::Pixmap::new(w.max(1), h.max(1)).ok_or("image too large")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
    Ok(pm)
}

pub fn save_png(doc: &Document, routes: &HashMap<Id, Vec<Pos2>>, path: &std::path::Path) -> Result<(), String> {
    render(doc, routes, 2.0)?.save_png(path).map_err(|e| e.to_string())
}

/// Puts the document on the clipboard as an image, ready to paste into Slack, Docs, etc.
pub fn copy_png(doc: &Document, routes: &HashMap<Id, Vec<Pos2>>) -> Result<(), String> {
    let pm = render(doc, routes, 2.0)?;
    let bytes: Vec<u8> = pm
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    let img = arboard::ImageData { width: pm.width() as usize, height: pm.height() as usize, bytes: bytes.into() };
    arboard::Clipboard::new().and_then(|mut c| c.set_image(img)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn sample_renders_to_png() {
        let d = crate::sample::rag_architecture();
        let pm = super::render(&d, &crate::routing::route_all(&d), 1.0).unwrap();
        assert!(pm.width() > 500 && pm.height() > 300);
        // Not blank: some pixels are darker than the white background.
        assert!(pm.pixels().iter().filter(|p| p.red() < 128).count() > 500);
        let out = std::env::temp_dir().join("rustydraw-sample.png");
        super::save_png(&d, &crate::routing::route_all(&d), &out).unwrap();
        assert!(std::fs::metadata(&out).unwrap().len() > 10_000);
    }

    #[test]
    fn embedded_icons_render_in_png() {
        use crate::model::{Document, Kind, Shape};
        use eframe::egui::{Rect, pos2, vec2};
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#ff0000"/></svg>"##;
        let path = std::env::temp_dir().join(format!("rustydraw-icon-{}.svg", std::process::id()));
        std::fs::write(&path, svg).unwrap();
        let mut d = Document::default();
        let id = d.alloc_id();
        let mut s = Shape::new(id, Kind::Icon, Rect::from_min_size(pos2(0.0, 0.0), vec2(64.0, 64.0)), "Red icon");
        s.icon = Some("test/red.svg".into());
        d.shapes.push(s);
        d.assets.insert("test/red.svg".into(), crate::icons::file_to_data_uri(&path).unwrap().into());
        let pm = super::render(&d, &Default::default(), 1.0).unwrap();
        let red = pm.pixels().iter().filter(|p| p.red() > 200 && p.green() < 60 && p.blue() < 60).count();
        assert!(red > 3000, "icon not drawn: {red} red pixels");
        let _ = std::fs::remove_file(path);
    }
}

