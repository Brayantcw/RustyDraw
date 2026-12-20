//! Floating interface over the canvas: menu, toolbar, style panel, library, zoom bar.

use crate::app::{Align, RustyDraw, Tool};
use crate::packs::{Provider, Status};
use crate::components::{Category, Component};
use crate::model::{Head, Kind, Route, Style};
use crate::render::{self, SELECT};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Id, Margin, Pos2, Rect, Response, RichText, Sense, Shadow,
    Stroke, StrokeKind, UiBuilder, Vec2, epaint, pos2, vec2,
};

/// Something dragged out of the library onto the canvas.
#[derive(Clone, Debug)]
pub enum LibItem {
    Component(Component),
    Icon(usize),
}

const ACCENT_BG: Color32 = Color32::from_rgb(0xe3, 0xe2, 0xfe);
const ACCENT_FG: Color32 = Color32::from_rgb(0x43, 0x3f, 0xb8);
const ICON_FG: Color32 = Color32::from_rgb(0x34, 0x34, 0x3a);
const MUTED: Color32 = Color32::from_rgb(0x86, 0x86, 0x90);

const STROKES: [[u8; 4]; 6] = [
    [0x1e, 0x1e, 0x1e, 255],
    [0xe0, 0x31, 0x31, 255],
    [0x2f, 0x9e, 0x44, 255],
    [0x19, 0x71, 0xc2, 255],
    [0xf0, 0x8c, 0x00, 255],
    [0x9c, 0x36, 0xb5, 255],
];
const FILLS: [[u8; 4]; 6] = [
    [0, 0, 0, 0],
    [0xff, 0xc9, 0xc9, 255],
    [0xb2, 0xf2, 0xbb, 255],
    [0xa5, 0xd8, 0xff, 255],
    [0xff, 0xec, 0x99, 255],
    [0xe5, 0xdb, 0xff, 255],
];
const FONT_SIZES: [(&str, f32); 4] = [("S", 14.0), ("M", 16.0), ("L", 20.0), ("XL", 28.0)];

fn panel_frame() -> Frame {
    Frame::new()
        .fill(Color32::WHITE)
        .corner_radius(CornerRadius::same(12))
        .stroke(Stroke::new(1.0, Color32::from_gray(228)))
        .shadow(Shadow { offset: [0, 3], blur: 16, spread: 0, color: Color32::from_black_alpha(22) })
        .inner_margin(Margin::same(6))
}

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Menu,
    Lock(bool),
    Hand,
    Select,
    Rect,
    Diamond,
    Ellipse,
    Arrow,
    Text,
    Library,
    Undo,
    Redo,
    Plus,
    Minus,
    Fit,
    Width(f32),
    Solid,
    Dashed,
    Dotted,
    Corner(bool),
    /// An arrow end: the head, and whether it is the start.
    Head(Head, bool),
    Straight,
    Elbow,
    Align(Align),
    Distribute(bool),
    Front,
    Forward,
    Backward,
    Back,
    Duplicate,
    Trash,
    Image,
    Close,
    Present,
    Laser,
    Pen,
    Highlighter,
}

/// Paints a small line icon inside `r`.
fn glyph(p: &egui::Painter, r: Rect, g: Glyph, color: Color32) {
    let s = Stroke::new(1.6, color);
    let c = r.center();
    let u = r.width() / 20.0; // 20-unit icon grid
    let at = |x: f32, y: f32| pos2(c.x + (x - 10.0) * u, c.y + (y - 10.0) * u);
    let line = |pts: &[(f32, f32)]| {
        p.add(epaint::Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), s));
    };
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32, rad: f32| {
        p.rect_stroke(Rect::from_min_max(at(x0, y0), at(x1, y1)), rad * u, s, StrokeKind::Middle);
    };
    let fill_rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        p.rect_filled(Rect::from_min_max(at(x0, y0), at(x1, y1)), 1.0 * u, color);
    };
    let head = |tip: (f32, f32), from: (f32, f32)| {
        let t = at(tip.0, tip.1);
        let d = (t - at(from.0, from.1)).normalized();
        let n = vec2(-d.y, d.x);
        p.add(epaint::Shape::convex_polygon(vec![t, t - d * 4.5 * u + n * 2.6 * u, t - d * 4.5 * u - n * 2.6 * u], color, Stroke::NONE));
    };
    match g {
        Glyph::Menu => {
            line(&[(4.0, 6.0), (16.0, 6.0)]);
            line(&[(4.0, 10.0), (16.0, 10.0)]);
            line(&[(4.0, 14.0), (16.0, 14.0)]);
        }
        Glyph::Lock(locked) => {
            rect(5.0, 9.0, 15.0, 16.5, 1.5);
            if locked {
                line(&[(7.0, 9.0), (7.0, 6.5), (8.0, 4.5), (10.0, 3.8), (12.0, 4.5), (13.0, 6.5), (13.0, 9.0)]);
            } else {
                line(&[(7.0, 9.0), (7.0, 6.5), (8.0, 4.5), (10.0, 3.8), (12.0, 4.5), (13.0, 6.0)]);
            }
        }
        Glyph::Hand => {
            line(&[(6.0, 11.0), (6.0, 6.0)]);
            line(&[(8.5, 10.0), (8.5, 4.0)]);
            line(&[(11.0, 10.0), (11.0, 4.5)]);
            line(&[(13.5, 10.5), (13.5, 6.0)]);
            line(&[(6.0, 11.0), (6.0, 13.0), (8.0, 16.5), (13.0, 16.5), (14.5, 13.5), (13.5, 10.5)]);
            line(&[(6.0, 11.0), (4.0, 9.5)]);
        }
        Glyph::Select => {
            let pts: Vec<Pos2> = [(6.0, 3.5), (6.0, 15.5), (9.0, 12.5), (11.5, 17.0), (13.0, 16.2), (10.8, 11.8), (15.0, 11.8)]
                .iter()
                .map(|&(x, y)| at(x, y))
                .collect();
            let mut closed = pts.clone();
            closed.push(pts[0]);
            p.add(epaint::Shape::line(closed, s));
        }
        Glyph::Rect => rect(3.5, 5.0, 16.5, 15.0, 2.0),
        Glyph::Diamond => line(&[(10.0, 3.5), (16.5, 10.0), (10.0, 16.5), (3.5, 10.0), (10.0, 3.5)]),
        Glyph::Ellipse => {
            p.add(epaint::Shape::ellipse_stroke(c, vec2(6.5 * u, 6.5 * u), s));
        }
        Glyph::Arrow => {
            line(&[(4.0, 16.0), (14.0, 6.0)]);
            head((16.0, 4.0), (4.0, 16.0));
        }
        Glyph::Text => {
            line(&[(5.0, 5.0), (15.0, 5.0)]);
            line(&[(10.0, 5.0), (10.0, 16.0)]);
            line(&[(8.0, 16.0), (12.0, 16.0)]);
        }
        Glyph::Library => {
            rect(3.5, 3.5, 9.0, 9.0, 1.0);
            rect(11.0, 3.5, 16.5, 9.0, 1.0);
            rect(3.5, 11.0, 9.0, 16.5, 1.0);
            rect(11.0, 11.0, 16.5, 16.5, 1.0);
        }
        Glyph::Undo | Glyph::Redo => {
            let flip = if g == Glyph::Redo { -1.0 } else { 1.0 };
            let fx = |x: f32| 10.0 + (x - 10.0) * flip;
            line(&[(fx(5.0), 8.0), (fx(12.0), 8.0), (fx(14.5), 9.0), (fx(16.0), 11.5), (fx(14.5), 14.0), (fx(12.0), 15.0), (fx(8.0), 15.0)]);
            head((fx(3.5), 8.0), (fx(8.0), 8.0));
        }
        Glyph::Plus => {
            line(&[(5.0, 10.0), (15.0, 10.0)]);
            line(&[(10.0, 5.0), (10.0, 15.0)]);
        }
        Glyph::Minus => line(&[(5.0, 10.0), (15.0, 10.0)]),
        Glyph::Fit => {
            line(&[(4.0, 8.0), (4.0, 4.0), (8.0, 4.0)]);
            line(&[(12.0, 4.0), (16.0, 4.0), (16.0, 8.0)]);
            line(&[(16.0, 12.0), (16.0, 16.0), (12.0, 16.0)]);
            line(&[(8.0, 16.0), (4.0, 16.0), (4.0, 12.0)]);
        }
        Glyph::Width(w) => {
            p.line_segment([at(4.0, 10.0), at(16.0, 10.0)], Stroke::new(w * 1.1, color));
        }
        Glyph::Solid => line(&[(3.5, 10.0), (16.5, 10.0)]),
        Glyph::Dashed => {
            for x in [3.5, 8.0, 12.5] {
                line(&[(x, 10.0), (x + 3.0, 10.0)]);
            }
        }
        Glyph::Present => {
            rect(2.5, 3.5, 17.5, 14.0, 1.5);
            let tri: Vec<Pos2> = [(8.3, 6.3), (8.3, 11.2), (12.6, 8.75)].iter().map(|&(x, y)| at(x, y)).collect();
            p.add(epaint::Shape::convex_polygon(tri, color, Stroke::NONE));
            line(&[(10.0, 14.0), (10.0, 16.5)]);
            line(&[(6.5, 16.8), (13.5, 16.8)]);
        }
        Glyph::Laser => {
            p.circle_filled(at(10.0, 10.0), 2.6 * u, color);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (c, s2) = (a.cos(), a.sin());
                line(&[(10.0 + 5.0 * c, 10.0 + 5.0 * s2), (10.0 + 7.5 * c, 10.0 + 7.5 * s2)]);
            }
        }
        Glyph::Pen => {
            line(&[(4.0, 16.0), (5.0, 12.5), (13.5, 4.0), (16.0, 6.5), (7.5, 15.0), (4.0, 16.0)]);
            line(&[(11.8, 5.7), (14.3, 8.2)]);
        }
        Glyph::Highlighter => {
            p.line_segment([at(3.0, 16.5), at(17.0, 16.5)], Stroke::new(3.2 * u, color.gamma_multiply(0.35)));
            line(&[(6.0, 11.5), (12.0, 3.5), (16.0, 6.5), (10.0, 14.5), (6.0, 11.5)]);
            line(&[(6.0, 11.5), (4.5, 14.0), (7.5, 14.5), (10.0, 14.5)]);
        }
        Glyph::Dotted => {
            for x in [4.0, 8.0, 12.0, 16.0] {
                p.circle_filled(at(x, 10.0), 1.2 * u, color);
            }
        }
        Glyph::Corner(sharp) => {
            if sharp {
                line(&[(5.0, 16.0), (5.0, 5.0), (16.0, 5.0)]);
            } else {
                line(&[(5.0, 16.0), (5.0, 10.0), (5.6, 7.6), (7.6, 5.6), (10.0, 5.0), (16.0, 5.0)]);
            }
        }
        Glyph::Head(h, start) => {
            let fx = |x: f32| if start { 20.0 - x } else { x };
            match h {
                Head::None => line(&[(fx(3.0), 10.0), (fx(17.0), 10.0)]),
                Head::Arrow => {
                    line(&[(fx(3.0), 10.0), (fx(13.0), 10.0)]);
                    head((fx(17.0), 10.0), (fx(3.0), 10.0));
                }
                Head::Dot => {
                    line(&[(fx(3.0), 10.0), (fx(13.5), 10.0)]);
                    p.circle_filled(at(fx(15.0), 10.0), 2.4 * u, color);
                }
            }
        }
        Glyph::Straight => {
            line(&[(4.0, 16.0), (14.5, 5.5)]);
            head((16.0, 4.0), (4.0, 16.0));
        }
        Glyph::Elbow => {
            line(&[(4.0, 16.0), (4.0, 7.0), (13.0, 7.0)]);
            head((16.5, 7.0), (4.0, 7.0));
        }
        Glyph::Align(a) => {
            let (bar, b1, b2): ((f32, f32, f32, f32), (f32, f32, f32, f32), (f32, f32, f32, f32)) = match a {
                Align::Left => ((4.0, 3.0, 4.0, 17.0), (6.0, 5.0, 16.0, 9.0), (6.0, 11.0, 12.0, 15.0)),
                Align::CenterX => ((10.0, 3.0, 10.0, 17.0), (4.0, 5.0, 16.0, 9.0), (6.5, 11.0, 13.5, 15.0)),
                Align::Right => ((16.0, 3.0, 16.0, 17.0), (4.0, 5.0, 14.0, 9.0), (8.0, 11.0, 14.0, 15.0)),
                Align::Top => ((3.0, 4.0, 17.0, 4.0), (5.0, 6.0, 9.0, 16.0), (11.0, 6.0, 15.0, 12.0)),
                Align::CenterY => ((3.0, 10.0, 17.0, 10.0), (5.0, 4.0, 9.0, 16.0), (11.0, 6.5, 15.0, 13.5)),
                Align::Bottom => ((3.0, 16.0, 17.0, 16.0), (5.0, 4.0, 9.0, 14.0), (11.0, 8.0, 15.0, 14.0)),
            };
            line(&[(bar.0, bar.1), (bar.2, bar.3)]);
            fill_rect(b1.0, b1.1, b1.2, b1.3);
            fill_rect(b2.0, b2.1, b2.2, b2.3);
        }
        Glyph::Distribute(horizontal) => {
            if horizontal {
                line(&[(3.0, 3.0), (3.0, 17.0)]);
                line(&[(17.0, 3.0), (17.0, 17.0)]);
                fill_rect(7.5, 6.0, 12.5, 14.0);
            } else {
                line(&[(3.0, 3.0), (17.0, 3.0)]);
                line(&[(3.0, 17.0), (17.0, 17.0)]);
                fill_rect(6.0, 7.5, 14.0, 12.5);
            }
        }
        Glyph::Front | Glyph::Back => {
            let front = g == Glyph::Front;
            rect(3.5, 3.5, 12.0, 12.0, 1.0);
            if front {
                p.rect_filled(Rect::from_min_max(at(8.0, 8.0), at(16.5, 16.5)), 1.0 * u, color);
            } else {
                p.rect_filled(Rect::from_min_max(at(8.0, 8.0), at(16.5, 16.5)), 1.0 * u, Color32::WHITE);
                rect(8.0, 8.0, 16.5, 16.5, 1.0);
                p.rect_filled(Rect::from_min_max(at(3.5, 3.5), at(12.0, 12.0)), 1.0 * u, color);
            }
        }
        Glyph::Forward | Glyph::Backward => {
            let up = g == Glyph::Forward;
            rect(4.0, 9.0, 16.0, 16.5, 1.0);
            if up {
                line(&[(10.0, 13.0), (10.0, 5.5)]);
                head((10.0, 2.5), (10.0, 13.0));
            } else {
                line(&[(10.0, 2.5), (10.0, 10.0)]);
                head((10.0, 13.5), (10.0, 2.5));
            }
        }
        Glyph::Duplicate => {
            rect(3.5, 6.5, 13.5, 16.5, 1.5);
            line(&[(6.5, 6.5), (6.5, 3.5), (16.5, 3.5), (16.5, 13.5), (13.5, 13.5)]);
        }
        Glyph::Trash => {
            line(&[(4.0, 5.5), (16.0, 5.5)]);
            line(&[(8.0, 5.5), (8.0, 3.5), (12.0, 3.5), (12.0, 5.5)]);
            line(&[(5.5, 5.5), (6.5, 16.5), (13.5, 16.5), (14.5, 5.5)]);
        }
        Glyph::Image => {
            rect(3.5, 4.5, 16.5, 15.5, 1.5);
            line(&[(4.0, 14.0), (8.5, 9.5), (11.5, 12.5), (13.0, 11.0), (16.0, 14.0)]);
            p.circle_filled(at(12.5, 7.8), 1.3 * u, color);
        }
        Glyph::Close => {
            line(&[(5.5, 5.5), (14.5, 14.5)]);
            line(&[(14.5, 5.5), (5.5, 14.5)]);
        }
    }
}

/// A square icon button. `badge` is a tiny shortcut hint in the corner.
fn icon_button(ui: &mut egui::Ui, g: Glyph, selected: bool, tip: &str, badge: Option<&str>) -> Response {
    let size = 34.0;
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let p = ui.painter();
    let bg = if selected {
        ACCENT_BG
    } else if resp.hovered() {
        Color32::from_gray(240)
    } else {
        Color32::TRANSPARENT
    };
    p.rect_filled(r, 8.0, bg);
    glyph(p, r.shrink(8.0), g, if selected { ACCENT_FG } else { ICON_FG });
    if let Some(b) = badge {
        p.text(r.right_bottom() - vec2(4.0, 3.0), Align2::RIGHT_BOTTOM, b, FontId::proportional(8.5), MUTED);
    }
    labeled(&resp, tip, selected);
    resp.on_hover_text(tip)
}

/// Names a custom widget for VoiceOver and other accessibility tools.
fn labeled(resp: &Response, label: &str, selected: bool) {
    let label = label.to_owned();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &label));
}

/// A small text toggle, for font sizes.
fn text_button(ui: &mut egui::Ui, text: &str, selected: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::click());
    let bg = if selected {
        ACCENT_BG
    } else if resp.hovered() {
        Color32::from_gray(240)
    } else {
        Color32::from_gray(248)
    };
    ui.painter().rect_filled(r, 6.0, bg);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), if selected { ACCENT_FG } else { ICON_FG });
    labeled(&resp, &format!("Font size {text}"), selected);
    resp
}

fn small_icon_button(ui: &mut egui::Ui, g: Glyph, selected: bool, tip: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), Sense::click());
    let bg = if selected {
        ACCENT_BG
    } else if resp.hovered() {
        Color32::from_gray(238)
    } else {
        Color32::from_gray(248)
    };
    ui.painter().rect_filled(r, 6.0, bg);
    glyph(ui.painter(), Rect::from_center_size(r.center(), vec2(18.0, 18.0)), g, if selected { ACCENT_FG } else { ICON_FG });
    labeled(&resp, tip, selected);
    resp.on_hover_text(tip)
}

/// A rounded tab, for library categories.
fn chip(ui: &mut egui::Ui, text: &str, selected: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(12.0), ICON_FG);
    let (r, resp) = ui.allocate_exact_size(galley.size() + vec2(18.0, 10.0), Sense::click());
    let bg = if selected {
        ACCENT_BG
    } else if resp.hovered() {
        Color32::from_gray(236)
    } else {
        Color32::from_gray(245)
    };
    ui.painter().rect_filled(r, r.height() / 2.0, bg);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), if selected { ACCENT_FG } else { ICON_FG });
    labeled(&resp, text, selected);
    resp
}

fn swatch(ui: &mut egui::Ui, c: [u8; 4], selected: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let p = ui.painter();
    let inner = r.shrink(2.0);
    if c[3] == 0 {
        p.rect(inner, 5.0, Color32::WHITE, Stroke::new(1.0, Color32::from_gray(210)), StrokeKind::Inside);
        p.line_segment([inner.left_bottom() + vec2(4.0, -4.0), inner.right_top() + vec2(-4.0, 4.0)], Stroke::new(1.5, Color32::from_rgb(0xe0, 0x31, 0x31)));
    } else {
        p.rect(inner, 5.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]), Stroke::new(1.0, Color32::from_black_alpha(25)), StrokeKind::Inside);
    }
    if selected {
        p.rect_stroke(r.expand(1.0), 7.0, Stroke::new(2.0, SELECT), StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_stroke(r.expand(1.0), 7.0, Stroke::new(1.0, Color32::from_gray(180)), StrokeKind::Inside);
    }
    let name = if c[3] == 0 { "Transparent".to_owned() } else { format!("Color #{:02x}{:02x}{:02x}", c[0], c[1], c[2]) };
    labeled(&resp, &name, selected);
    resp
}

/// A swatch that opens a color picker with a hex field. Shows the current color when it
/// is not one of the presets. Returns the color while it is being picked.
fn custom_color(ui: &mut egui::Ui, current: [u8; 4], presets: &[[u8; 4]]) -> Option<[u8; 4]> {
    let custom = current[3] != 0 && !presets.contains(&current);
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let p = ui.painter();
    let inner = r.shrink(2.0);
    if custom {
        p.rect(inner, 5.0, Color32::from_rgb(current[0], current[1], current[2]), Stroke::new(1.0, Color32::from_black_alpha(25)), StrokeKind::Inside);
        p.rect_stroke(r.expand(1.0), 7.0, Stroke::new(2.0, SELECT), StrokeKind::Inside);
    } else {
        // A color wheel: hue around the center.
        let c = inner.center();
        let rad = inner.width() / 2.0;
        for i in 0..24 {
            let (a0, a1) = (i as f32 / 24.0 * std::f32::consts::TAU, (i + 1) as f32 / 24.0 * std::f32::consts::TAU);
            let col: Color32 = egui::ecolor::Hsva::new(i as f32 / 24.0, 0.75, 0.95, 1.0).into();
            let pts = vec![c, c + vec2(a0.cos(), a0.sin()) * rad, c + vec2(a1.cos(), a1.sin()) * rad];
            p.add(epaint::Shape::convex_polygon(pts, col, Stroke::new(0.5, col)));
        }
        p.circle_filled(c, rad * 0.35, Color32::WHITE);
        if resp.hovered() {
            p.rect_stroke(r.expand(1.0), 7.0, Stroke::new(1.0, Color32::from_gray(180)), StrokeKind::Inside);
        }
    }
    labeled(&resp, "Custom color…", custom);
    let mut picked = None;
    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.spacing_mut().slider_width = 200.0;
        let start = if current[3] == 0 { [0x1e, 0x1e, 0x1e, 255] } else { current };
        let mut c = Color32::from_rgb(start[0], start[1], start[2]);
        if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque) {
            picked = Some([c.r(), c.g(), c.b(), 255]);
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Hex").color(MUTED));
            let id = resp.id.with("hex");
            let shown = format!("#{:02x}{:02x}{:02x}", start[0], start[1], start[2]);
            let mut buf = ui.data_mut(|d| d.get_temp::<(String, String)>(id)).filter(|(was, _)| *was == shown).map(|(_, b)| b).unwrap_or_else(|| shown.clone());
            let edit = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(80.0).font(egui::TextStyle::Monospace));
            if edit.changed()
                && let Some(rgb) = parse_hex(&buf)
            {
                picked = Some([rgb[0], rgb[1], rgb[2], 255]);
            }
            let key = picked.map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])).unwrap_or(shown);
            ui.data_mut(|d| d.insert_temp(id, (key, buf)));
        });
    });
    picked
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    let h: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_owned() };
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(&h, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).size(11.5).color(MUTED));
    ui.add_space(2.0);
}

impl RustyDraw {
    pub fn floating_ui(&mut self, ctx: &egui::Context) {
        self.main_menu(ctx);
        self.toolbar(ctx);
        self.top_right(ctx);
        if !self.sel.is_empty() || self.tool.draws() {
            self.style_panel(ctx);
        }
        if self.show_library {
            self.library_panel(ctx);
        }
        self.bottom_bar(ctx);
        self.hint(ctx);
    }

    fn main_menu(&mut self, ctx: &egui::Context) {
        egui::Area::new(Id::unique("menu")).anchor(Align2::LEFT_TOP, vec2(12.0, 12.0)).show(ctx, |ui| {
            panel_frame().inner_margin(Margin::same(4)).show(ui, |ui| {
                let resp = icon_button(ui, Glyph::Menu, false, "Menu", None);
                egui::Popup::menu(&resp).show(|ui| {
                    ui.set_min_width(220.0);
                    let item = |ui: &mut egui::Ui, text: &str, keys: &str| {
                        ui.add(egui::Button::new(text).right_text(RichText::new(keys).color(MUTED))).clicked()
                    };
                    if item(ui, "Open…", "⌘O") {
                        self.open(ctx);
                    }
                    if item(ui, "Import architecture JSON…", "") {
                        self.import_architecture(ctx);
                    }
                    if item(ui, "Save", "⌘S") {
                        self.save(ctx, false);
                    }
                    if item(ui, "Save as…", "⇧⌘S") {
                        self.save(ctx, true);
                    }
                    ui.separator();
                    if item(ui, "Export PNG…", "⌘E") {
                        self.export_png(ctx);
                    }
                    if item(ui, "Export SVG…", "⇧⌘E") {
                        self.export_svg(ctx);
                    }
                    if item(ui, "Copy as PNG", "⇧⌘C") {
                        self.copy_png(ctx);
                    }
                    ui.separator();
                    if item(ui, "Import icon folder…", "") {
                        self.import_icons(ctx);
                    }
                    if item(ui, "Present", "F5") {
                        self.start_presenting(ctx);
                    }
                    ui.menu_button("Auto layout", |ui| {
                        for (title, vertical) in [("Left to right", false), ("Top to bottom", true)] {
                            if ui.add_enabled(self.doc.shapes.len() > 1, egui::Button::new(title)).clicked() {
                                self.auto_layout(ctx, vertical);
                                ui.close();
                            }
                        }
                    });
                    ui.menu_button("Examples", |ui| {
                        ui.set_min_width(320.0);
                        for ex in crate::sample::Example::ALL {
                            let resp = ui.button(ex.title());
                            let resp = match ex.source() {
                                Some(url) => resp.on_hover_text(format!("Rebuilt from the public reference architecture:\n{url}")),
                                None => resp,
                            };
                            if resp.clicked() {
                                self.load_example(ctx, ex);
                                ui.close();
                            }
                        }
                    });
                    if item(ui, "New canvas", "⌘N") {
                        self.new_doc();
                    }
                });
            });
        });
    }

    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::Area::new(Id::unique("toolbar")).anchor(Align2::CENTER_TOP, vec2(0.0, 12.0)).show(ctx, |ui| {
            panel_frame().inner_margin(Margin::same(4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if icon_button(ui, Glyph::Lock(self.tool_locked), self.tool_locked, "Keep the tool after drawing (Q)", None).clicked() {
                        self.tool_locked = !self.tool_locked;
                    }
                    ui.add(egui::Separator::default().vertical().spacing(8.0));
                    for (t, g, tip, badge) in [
                        (Tool::Hand, Glyph::Hand, "Hand — pan the canvas (H, or hold Space)", ""),
                        (Tool::Select, Glyph::Select, "Select (V or 1)", "1"),
                        (Tool::Rect, Glyph::Rect, "Rectangle (R or 2)", "2"),
                        (Tool::Diamond, Glyph::Diamond, "Diamond (D or 3)", "3"),
                        (Tool::Ellipse, Glyph::Ellipse, "Ellipse (O or 4)", "4"),
                        (Tool::Arrow, Glyph::Arrow, "Arrow (A or 5)", "5"),
                        (Tool::Text, Glyph::Text, "Text (T or 6)", "6"),
                    ] {
                        let badge = (!badge.is_empty()).then_some(badge);
                        if icon_button(ui, g, self.tool == t, tip, badge).clicked() {
                            self.tool = t;
                        }
                    }
                    ui.add(egui::Separator::default().vertical().spacing(8.0));
                    if icon_button(ui, Glyph::Library, self.show_library, "Library: components and cloud icons (L, search ⌘K)", None).clicked() {
                        self.show_library = !self.show_library;
                    }
                    if icon_button(ui, Glyph::Present, false, "Present: full screen with laser pointer and pen (F5 or ⇧⌘P)", None).clicked() {
                        self.start_presenting(ctx);
                    }
                });
            });
        });
    }

    fn top_right(&mut self, ctx: &egui::Context) {
        if self.show_library {
            return;
        }
        egui::Area::new(Id::unique("top_right")).anchor(Align2::RIGHT_TOP, vec2(-12.0, 12.0)).show(ctx, |ui| {
            panel_frame().inner_margin(Margin::same(4)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if icon_button(ui, Glyph::Image, false, "Copy as PNG (⇧⌘C)", None).clicked() {
                        self.copy_png(ctx);
                    }
                    if icon_button(ui, Glyph::Library, false, "Library (L)", None).clicked() {
                        self.show_library = true;
                    }
                });
            });
        });
    }

    fn style_panel(&mut self, ctx: &egui::Context) {
        // What the panel edits: the selection, or the style of the tool about to draw.
        let shapes: Vec<Kind> = self.sel.shapes.iter().filter_map(|id| self.doc.shape(*id).map(|s| s.kind)).collect();
        let drawing = self.sel.is_empty();
        let has_arrows = !self.sel.arrows.is_empty() || (drawing && self.tool == Tool::Arrow);
        let colored = shapes.iter().any(|k| k.uses_colors()) || has_arrows || (drawing && self.tool.draws());
        let fillable = shapes.iter().any(|k| k.fillable()) || (drawing && matches!(self.tool, Tool::Rect | Tool::Ellipse | Tool::Diamond));
        let has_component = shapes.iter().any(|k| matches!(k, Kind::Component(_)));
        let reference: Style = self
            .sel
            .shapes
            .iter()
            .filter_map(|id| self.doc.shape(*id))
            .find(|s| s.kind.uses_colors())
            .map(|s| s.style)
            .or_else(|| self.sel.arrows.first().and_then(|id| self.doc.arrow(*id)).map(|a| a.style))
            .or_else(|| self.sel.shapes.first().and_then(|id| self.doc.shape(*id)).map(|s| s.style))
            .unwrap_or(self.new_style);
        let cornered = shapes.iter().any(|k| k.cornered()) || (drawing && self.tool == Tool::Rect);
        let text_only = !shapes.is_empty() && shapes.iter().all(|k| matches!(k, Kind::Text)) && self.sel.arrows.is_empty();
        let route = self.sel.arrows.first().and_then(|id| self.doc.arrow(*id)).map(|a| a.route).unwrap_or(self.new_route);
        let n_shapes = self.sel.shapes.len();

        egui::Area::new(Id::unique("style_panel")).anchor(Align2::LEFT_TOP, vec2(12.0, 64.0)).show(ctx, |ui| {
            panel_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                ui.set_width(196.0);
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);

                let now = ui.ctx().input(|i| i.time);
                if colored {
                    section(ui, if text_only { "Text color" } else { "Stroke" });
                    ui.horizontal(|ui| {
                        for c in STROKES {
                            if swatch(ui, c, reference.stroke == c).clicked() {
                                self.restyle(|s| s.stroke = c);
                            }
                        }
                        if let Some(c) = custom_color(ui, reference.stroke, &STROKES) {
                            self.restyle_live(now, |s| s.stroke = c);
                        }
                    });
                }
                if fillable {
                    section(ui, "Background");
                    ui.horizontal(|ui| {
                        for c in FILLS {
                            if swatch(ui, c, reference.fill == c).clicked() {
                                self.restyle(|s| s.fill = c);
                            }
                        }
                        if let Some(c) = custom_color(ui, reference.fill, &FILLS) {
                            self.restyle_live(now, |s| s.fill = c);
                        }
                    });
                }
                if has_component {
                    ui.add_space(2.0);
                    let reset = ui.add(egui::Button::new(RichText::new("↺  Default look").size(12.0)).small());
                    if reset.on_hover_text("Restore the component's own colors and border").clicked() {
                        self.reset_component_styles();
                    }
                }
                if colored && !text_only {
                    section(ui, "Stroke width");
                    ui.horizontal(|ui| {
                        for (w, tip) in [(1.0, "Thin"), (2.0, "Bold"), (4.0, "Extra bold")] {
                            if small_icon_button(ui, Glyph::Width(w), reference.stroke_width == w, tip).clicked() {
                                self.restyle(|s| s.stroke_width = w);
                            }
                        }
                    });
                    section(ui, "Stroke style");
                    ui.horizontal(|ui| {
                        let solid = reference.pattern().is_none();
                        if small_icon_button(ui, Glyph::Solid, solid, "Solid").clicked() {
                            self.restyle(|s| (s.dashed, s.dotted) = (false, false));
                        }
                        if small_icon_button(ui, Glyph::Dashed, reference.dashed && !reference.dotted, "Dashed (e.g. async calls)").clicked() {
                            self.restyle(|s| (s.dashed, s.dotted) = (true, false));
                        }
                        if small_icon_button(ui, Glyph::Dotted, reference.dotted, "Dotted").clicked() {
                            self.restyle(|s| (s.dashed, s.dotted) = (false, true));
                        }
                    });
                }
                if cornered {
                    section(ui, "Edges");
                    ui.horizontal(|ui| {
                        if small_icon_button(ui, Glyph::Corner(true), reference.sharp, "Sharp corners").clicked() {
                            self.restyle(|s| s.sharp = true);
                        }
                        if small_icon_button(ui, Glyph::Corner(false), !reference.sharp, "Round corners").clicked() {
                            self.restyle(|s| s.sharp = false);
                        }
                    });
                }
                if has_arrows {
                    section(ui, "Arrowheads");
                    ui.horizontal(|ui| {
                        for (h, tip) in [(Head::None, "No head at start"), (Head::Arrow, "Arrow at start"), (Head::Dot, "Dot at start")] {
                            if small_icon_button(ui, Glyph::Head(h, true), reference.head_start == h, tip).clicked() {
                                self.restyle(|s| s.head_start = h);
                            }
                        }
                        ui.add_space(6.0);
                        for (h, tip) in [(Head::None, "No head at end"), (Head::Arrow, "Arrow at end"), (Head::Dot, "Dot at end")] {
                            if small_icon_button(ui, Glyph::Head(h, false), reference.head_end == h, tip).clicked() {
                                self.restyle(|s| s.head_end = h);
                            }
                        }
                    });
                    section(ui, "Arrow type");
                    ui.horizontal(|ui| {
                        if small_icon_button(ui, Glyph::Straight, route == Route::Straight, "Straight").clicked() {
                            self.set_route(Route::Straight);
                        }
                        if small_icon_button(ui, Glyph::Elbow, route == Route::Elbow, "Elbow — right angles, avoids shapes").clicked() {
                            self.set_route(Route::Elbow);
                        }
                    });
                }
                if colored {
                    section(ui, "Opacity");
                    let mut pct = (reference.opacity * 100.0).round();
                    let slider = egui::Slider::new(&mut pct, 10.0..=100.0).step_by(5.0).suffix("%");
                    if ui.add(slider).changed() {
                        self.restyle_live(now, |s| s.opacity = pct / 100.0);
                    }
                }
                section(ui, "Font size");
                ui.horizontal(|ui| {
                    for (name, size) in FONT_SIZES {
                        if text_button(ui, name, reference.font_size == size).clicked() {
                            self.restyle(|s| s.font_size = size);
                        }
                    }
                });

                if n_shapes >= 2 {
                    section(ui, "Align");
                    ui.horizontal(|ui| {
                        for (a, tip) in [(Align::Left, "Align left"), (Align::CenterX, "Center horizontally"), (Align::Right, "Align right")] {
                            if small_icon_button(ui, Glyph::Align(a), false, tip).clicked() {
                                self.align(a);
                            }
                        }
                        if n_shapes >= 3 && small_icon_button(ui, Glyph::Distribute(true), false, "Distribute horizontally").clicked() {
                            self.distribute(true);
                        }
                    });
                    ui.horizontal(|ui| {
                        for (a, tip) in [(Align::Top, "Align top"), (Align::CenterY, "Center vertically"), (Align::Bottom, "Align bottom")] {
                            if small_icon_button(ui, Glyph::Align(a), false, tip).clicked() {
                                self.align(a);
                            }
                        }
                        if n_shapes >= 3 && small_icon_button(ui, Glyph::Distribute(false), false, "Distribute vertically").clicked() {
                            self.distribute(false);
                        }
                    });
                }

                if !self.sel.is_empty() {
                    if n_shapes > 0 {
                        section(ui, "Layers");
                        ui.horizontal(|ui| {
                            if small_icon_button(ui, Glyph::Back, false, "Send to back (⇧⌘[)").clicked() {
                                self.reorder(false, true);
                            }
                            if small_icon_button(ui, Glyph::Backward, false, "Send backward (⌘[)").clicked() {
                                self.reorder(false, false);
                            }
                            if small_icon_button(ui, Glyph::Forward, false, "Bring forward (⌘])").clicked() {
                                self.reorder(true, false);
                            }
                            if small_icon_button(ui, Glyph::Front, false, "Bring to front (⇧⌘])").clicked() {
                                self.reorder(true, true);
                            }
                        });
                    }
                    section(ui, "Actions");
                    ui.horizontal(|ui| {
                        if small_icon_button(ui, Glyph::Duplicate, false, "Duplicate (⌘D)").clicked() {
                            self.duplicate_selected();
                        }
                        if small_icon_button(ui, Glyph::Image, false, "Copy as PNG (⇧⌘C)").clicked() {
                            self.copy_png(ctx);
                        }
                        if small_icon_button(ui, Glyph::Trash, false, "Delete (⌫)").clicked() {
                            self.delete_selected();
                        }
                    });
                    self.label_field(ui);
                }
            });
        });
    }

    /// Label editor for a single selected item.
    fn label_field(&mut self, ui: &mut egui::Ui) {
        let Some(sel) = self.sel.single() else { return };
        if self.editing == Some(sel) {
            return;
        }
        let label = match sel {
            crate::app::Sel::Shape(id) => self.doc.shape(id).map(|shape| shape.label.clone()),
            crate::app::Sel::Arrow(id) => self.doc.arrow(id).map(|arrow| arrow.label.clone()),
        };
        let Some(mut label) = label else { return };
        section(ui, "Label");
        let changed = ui
            .add(egui::TextEdit::multiline(&mut label).desired_rows(1).desired_width(f32::INFINITY).hint_text("Double-click the shape to type here too"))
            .changed();
        if changed {
            // Consecutive keystrokes merge into one undo step.
            let now = ui.ctx().input(|i| i.time);
            if now - self.last_prop_edit > 1.0 || self.undo.is_empty() || !self.redo.is_empty() {
                self.checkpoint();
            }
            match sel {
                crate::app::Sel::Shape(id) => self.doc.shape_mut(id).unwrap().label = label,
                crate::app::Sel::Arrow(id) => self.doc.arrow_mut(id).unwrap().label = label,
            }
            self.last_prop_edit = now;
            self.dirty = true;
        }
    }

    fn library_panel(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let height = (screen.height() - 64.0 - 70.0).max(240.0);
        egui::Area::new(Id::unique("library")).anchor(Align2::RIGHT_TOP, vec2(-12.0, 64.0)).show(ctx, |ui| {
            panel_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                ui.set_width(316.0);
                ui.set_height(height);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Library").strong().size(15.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if small_icon_button(ui, Glyph::Close, false, "Close (L)").clicked() {
                            self.show_library = false;
                        }
                        if ui.small_button("+ Folder").on_hover_text("Import any folder of SVG/PNG icons").clicked() {
                            self.import_icons(ctx);
                        }
                        if let Some(pack) = self.library_tab.clone()
                            && self.icons.has_pack(&pack)
                            && ui.small_button("Remove pack").on_hover_text(format!("Remove {pack} from the library (diagrams keep their icons)")).clicked()
                        {
                            self.icons.remove_pack(&pack);
                        }
                    });
                });
                ui.add_space(6.0);
                self.search_box(ui);
                ui.add_space(6.0);
                self.library_tabs(ui);
                ui.add_space(4.0);
                ui.separator();
                self.library_contents(ui);
            });
        });
    }

    fn search_box(&mut self, ui: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(Color32::from_gray(245))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(8, 5));
        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                let p = ui.painter();
                p.circle_stroke(r.center() - vec2(1.5, 1.5), 5.0, Stroke::new(1.6, MUTED));
                p.line_segment([r.center() + vec2(2.2, 2.2), r.center() + vec2(6.0, 6.0)], Stroke::new(1.8, MUTED));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.library_query)
                        .hint_text("Search: s3, lambda, vector, kubernetes…  ⌘K")
                        .frame(Frame::NONE)
                        .desired_width(ui.available_width() - 22.0),
                );
                if self.focus_search {
                    resp.request_focus();
                    self.focus_search = false;
                }
                if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.library_query.clear();
                }
                if !self.library_query.is_empty() && small_icon_button(ui, Glyph::Close, false, "Clear search").clicked() {
                    self.library_query.clear();
                }
            });
        });
    }

    fn library_tabs(&mut self, ui: &mut egui::Ui) {
        let mut tabs: Vec<(Option<String>, String)> = vec![(None, "All".into()), (Some("Basic".into()), "Basic".into())];
        for p in Provider::ALL {
            tabs.push((Some(p.name().into()), p.name().into()));
        }
        for pack in self.icons.packs() {
            if !Provider::ALL.iter().any(|p| p.name() == pack) {
                tabs.push((Some(pack.clone()), pack));
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (tab, label) in tabs {
                let selected = self.library_tab == tab;
                let resp = chip(ui, &label, selected);
                if resp.clicked() {
                    self.library_tab = tab;
                }
            }
        });
    }

    fn library_contents(&mut self, ui: &mut egui::Ui) {
        const CELL: Vec2 = vec2(74.0, 80.0);
        const HEADER: f32 = 30.0;
        const PREVIEW: usize = 8;
        let cols = 4;
        let q = self.library_query.trim().to_lowercase();
        let tab = self.library_tab.clone();
        let show = |name: &str| tab.as_deref().is_none_or(|t| t == name);

        enum Item {
            Header(String),
            Components(Vec<Component>),
            Icons(Vec<usize>),
            ShowAll(String, usize),
            Download(Provider),
            Empty,
        }
        let mut items: Vec<Item> = Vec::new();

        // Built-in components.
        if show("Basic") {
            for (cat, title) in [(Category::Cloud, "Software & cloud"), (Category::Ai, "AI"), (Category::Group, "Groups")] {
                let comps: Vec<Component> = Component::ALL
                    .into_iter()
                    .filter(|c| c.category() == cat && (q.is_empty() || c.name().to_lowercase().contains(&q) || title.to_lowercase().contains(&q)))
                    .collect();
                if !comps.is_empty() {
                    items.push(Item::Header(title.to_owned()));
                    items.extend(comps.chunks(cols).map(|c| Item::Components(c.to_vec())));
                }
            }
        }

        // Icon packs.
        let hits = self.icons.search(&q);
        let mut pack_names: Vec<String> = Provider::ALL.iter().map(|p| p.name().to_owned()).collect();
        for p in self.icons.packs() {
            if !pack_names.contains(&p) {
                pack_names.push(p);
            }
        }
        for pack in pack_names {
            if !show(&pack) {
                continue;
            }
            let idx: Vec<usize> = hits.iter().copied().filter(|&i| self.icons.entries[i].pack == pack).collect();
            if idx.is_empty() {
                if let Some(p) = Provider::ALL.into_iter().find(|p| p.name() == pack)
                    && !self.icons.has_pack(&pack)
                    && (q.is_empty() || tab.is_some())
                {
                    items.push(Item::Header(pack.clone()));
                    items.push(Item::Download(p));
                }
                continue;
            }
            if tab.is_some() || !q.is_empty() {
                // One pack, or search results: every icon, by sub-category.
                let mut current: Option<&str> = None;
                let mut row: Vec<usize> = Vec::new();
                for &i in &idx {
                    let cat = self.icons.entries[i].category.as_str();
                    if current != Some(cat) {
                        if !row.is_empty() {
                            items.push(Item::Icons(std::mem::take(&mut row)));
                        }
                        let title = if cat.is_empty() { pack.clone() } else { format!("{pack} · {cat}") };
                        items.push(Item::Header(title));
                        current = Some(cat);
                    }
                    row.push(i);
                    if row.len() == cols {
                        items.push(Item::Icons(std::mem::take(&mut row)));
                    }
                }
                if !row.is_empty() {
                    items.push(Item::Icons(row));
                }
            } else {
                // Overview: a preview of each pack.
                items.push(Item::Header(format!("{pack} · {} icons", idx.len())));
                items.extend(idx[..idx.len().min(PREVIEW)].chunks(cols).map(|c| Item::Icons(c.to_vec())));
                if idx.len() > PREVIEW {
                    items.push(Item::ShowAll(pack.clone(), idx.len()));
                }
            }
        }
        if items.is_empty() {
            items.push(Item::Empty);
        }

        let height_of = |it: &Item| match it {
            Item::Header(..) => HEADER,
            Item::ShowAll(..) => 30.0,
            Item::Download(_) => 132.0,
            Item::Empty => 60.0,
            _ => CELL.y,
        };
        let total: f32 = items.iter().map(height_of).sum();

        let mut insert: Option<LibItem> = None;
        let mut open_tab: Option<String> = None;
        let mut download: Option<Provider> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_viewport(ui, |ui, viewport| {
            let origin = ui.max_rect().min;
            let width = ui.available_width();
            ui.allocate_space(vec2(width, total));
            let mut y = 0.0;
            for it in &items {
                let h = height_of(it);
                let row = Rect::from_min_size(origin + vec2(0.0, y), vec2(width, h));
                let visible = y + h >= viewport.min.y && y <= viewport.max.y;
                y += h;
                if !visible {
                    continue;
                }
                ui.scope_builder(UiBuilder::new().max_rect(row), |ui| match it {
                    Item::Header(title) => {
                        ui.add_space(10.0);
                        ui.label(RichText::new(title).size(12.0).color(MUTED).strong());
                    }
                    Item::Components(comps) => {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for c in comps {
                                let r = library_cell(ui, CELL, c.name(), LibItem::Component(*c), &|p, r| {
                                    render::badge(p, *c, Rect::from_center_size(r.center(), vec2(30.0, 30.0)), c.color());
                                })
                                .on_hover_text(format!("{} — click to add, or drag onto the canvas", c.name()));
                                if r.clicked() {
                                    insert = Some(LibItem::Component(*c));
                                }
                            }
                        });
                    }
                    Item::Icons(idx) => {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for &i in idx {
                                let entry = self.icons.entries[i].clone();
                                let tex = self.icons.texture_for_file(ui.ctx(), &entry);
                                let r = library_cell(ui, CELL, &entry.name, LibItem::Icon(i), &|p, r| match tex {
                                    Some(t) => {
                                        p.image(t, Rect::from_center_size(r.center(), vec2(36.0, 36.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                                    }
                                    None => {
                                        p.rect_filled(Rect::from_center_size(r.center(), vec2(30.0, 30.0)), 6.0, Color32::from_gray(240));
                                    }
                                })
                                .on_hover_text(if entry.category.is_empty() { entry.name.clone() } else { format!("{}\n{} · {}", entry.name, entry.pack, entry.category) });
                                if r.clicked() {
                                    insert = Some(LibItem::Icon(i));
                                }
                            }
                        });
                    }
                    Item::ShowAll(pack, n) => {
                        if ui.link(format!("Show all {n} {pack} icons →")).clicked() {
                            open_tab = Some(pack.clone());
                        }
                    }
                    Item::Download(p) => {
                        Frame::new().fill(Color32::from_gray(247)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::same(8)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(format!("Official {} icons · {}", p.name(), p.size())).strong());
                            ui.label(RichText::new(p.terms()).size(11.0).color(MUTED));
                            ui.add_space(2.0);
                            ui.horizontal(|ui| match self.downloads.status(*p) {
                                Some(Status::Working(msg)) => {
                                    ui.spinner();
                                    ui.label(msg);
                                }
                                status => {
                                    if ui.button(RichText::new("Download").strong()).clicked() {
                                        download = Some(*p);
                                    }
                                    ui.hyperlink_to("Terms & page", p.page());
                                    if let Some(Status::Failed(e)) = status {
                                        ui.label(RichText::new(e).size(10.5).color(Color32::from_rgb(0xc9, 0x2a, 0x2a)));
                                    }
                                }
                            });
                        });
                    }
                    Item::Empty => {
                        ui.add_space(12.0);
                        ui.label(RichText::new("Nothing matches your search.").color(MUTED));
                    }
                });
            }
        });

        if let Some(p) = download {
            self.downloads.start(p, ui.ctx());
        }
        if let Some(t) = open_tab {
            self.library_tab = Some(t);
        }
        if let Some(item) = insert {
            self.insert_item(&item);
        }
    }

    /// The presenter's floating bar: pointer tools, ink colors, undo / clear, exit.
    /// It fades while the pointer rests away from it.
    pub fn present_bar(&mut self, ctx: &egui::Context) {
        use crate::present::{INK_COLORS, PTool};
        let Some(p) = &self.present else { return };
        let (tool, color, has_ink, last_move) = (p.tool, p.color, !p.strokes.is_empty(), p.last_move);
        let now = ctx.input(|i| i.time);
        let near = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|h| h.y > ctx.content_rect().bottom() - 110.0);
        let opacity = if near || now - last_move < 1.5 { 1.0 } else { 0.25 };
        if opacity < 1.0 {
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(1600));
        }
        let mut exit = false;
        egui::Area::new(Id::unique("present_bar")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -18.0)).show(ctx, |ui| {
            ui.multiply_opacity(opacity);
            panel_frame().inner_margin(Margin::same(5)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (t, g) in [(PTool::Laser, Glyph::Laser), (PTool::Pen, Glyph::Pen), (PTool::Highlighter, Glyph::Highlighter)] {
                        if icon_button(ui, g, tool == t, t.tip(), None).clicked()
                            && let Some(p) = &mut self.present
                        {
                            p.tool = t;
                        }
                    }
                    ui.add(egui::Separator::default().vertical().spacing(8.0));
                    for c in INK_COLORS {
                        let (r, resp) = ui.allocate_exact_size(vec2(26.0, 34.0), Sense::click());
                        let painter = ui.painter();
                        painter.circle_filled(r.center(), 8.0, c);
                        if color == c {
                            painter.circle_stroke(r.center(), 11.5, Stroke::new(2.0, SELECT));
                        } else if resp.hovered() {
                            painter.circle_stroke(r.center(), 11.5, Stroke::new(1.0, Color32::from_gray(180)));
                        }
                        labeled(&resp, &format!("Ink #{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()), color == c);
                        if resp.clicked()
                            && let Some(p) = &mut self.present
                        {
                            p.color = c;
                            if p.tool == PTool::Laser && c == INK_COLORS[4] {
                                p.tool = PTool::Pen;
                            }
                        }
                    }
                    ui.add(egui::Separator::default().vertical().spacing(8.0));
                    if icon_button(ui, Glyph::Undo, false, "Undo last stroke (⌘Z)", None).clicked() {
                        self.undo_ink();
                    }
                    let clear = ui.add_enabled_ui(has_ink, |ui| icon_button(ui, Glyph::Trash, false, "Clear ink (C)", None)).inner;
                    if clear.clicked() {
                        self.clear_ink();
                    }
                    if icon_button(ui, Glyph::Fit, false, "Fit diagram (F)", None).clicked() {
                        self.zoom_to_fit();
                    }
                    ui.add(egui::Separator::default().vertical().spacing(8.0));
                    if icon_button(ui, Glyph::Close, false, "Exit presentation (Esc)", None).clicked() {
                        exit = true;
                    }
                });
            });
        });
        if exit {
            self.stop_presenting(ctx);
        }
        self.hint(ctx);
    }

    fn bottom_bar(&mut self, ctx: &egui::Context) {
        egui::Area::new(Id::unique("bottom_bar")).anchor(Align2::LEFT_BOTTOM, vec2(12.0, -12.0)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                panel_frame().inner_margin(Margin::same(3)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let c = self.canvas_rect.center();
                        if icon_button(ui, Glyph::Minus, false, "Zoom out (⌘−)", None).clicked() {
                            self.zoom_at(c, 1.0 / 1.2);
                        }
                        let pct = ui.add(egui::Button::new(format!("{:.0}%", self.zoom * 100.0)).frame(false).min_size(vec2(52.0, 34.0)));
                        if pct.on_hover_text("Reset to 100%").clicked() {
                            self.zoom_at(c, 1.0 / self.zoom);
                        }
                        if icon_button(ui, Glyph::Plus, false, "Zoom in (⌘+)", None).clicked() {
                            self.zoom_at(c, 1.2);
                        }
                        if icon_button(ui, Glyph::Fit, false, "Zoom to fit (⇧1)", None).clicked() {
                            self.zoom_to_fit();
                        }
                    });
                });
                ui.add_space(6.0);
                panel_frame().inner_margin(Margin::same(3)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_enabled_ui(!self.undo.is_empty(), |ui| {
                            if icon_button(ui, Glyph::Undo, false, "Undo (⌘Z)", None).clicked() {
                                self.undo();
                            }
                        });
                        ui.add_enabled_ui(!self.redo.is_empty(), |ui| {
                            if icon_button(ui, Glyph::Redo, false, "Redo (⇧⌘Z)", None).clicked() {
                                self.redo();
                            }
                        });
                    });
                });
            });
        });
    }

    fn hint(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let text = match &self.toast {
            Some((msg, t)) if now - t < 2.5 => {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
                Some(msg.clone())
            }
            _ => match self.tool {
                Tool::Arrow => Some("Drag from one shape to another. Arrows stay attached when shapes move.".into()),
                Tool::Text => Some("Click anywhere to type".into()),
                Tool::Hand => Some("Drag to move around the canvas".into()),
                Tool::Select if self.sel.len() > 1 => Some(format!("{} selected · Shift-click to add or remove", self.sel.len())),
                _ => None,
            },
        };
        let Some(text) = text else { return };
        let lift = if self.presenting() { -78.0 } else { -18.0 };
        egui::Area::new(Id::unique("hint")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, lift)).interactable(false).show(ctx, |ui| {
            Frame::new()
                .fill(Color32::from_rgba_unmultiplied(30, 30, 36, 220))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 6))
                .show(ui, |ui| {
                    ui.label(RichText::new(text).color(Color32::WHITE).size(12.5));
                });
        });
    }
}

/// One tile in the library grid: a picture on top, a caption below.
/// Click it to add the item; drag it onto the canvas to drop it at a spot.
fn library_cell(ui: &mut egui::Ui, size: Vec2, caption: &str, item: LibItem, picture: &dyn Fn(&egui::Painter, Rect)) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let p = ui.painter();
    let bg = if resp.hovered() || resp.dragged() { Color32::from_gray(242) } else { Color32::TRANSPARENT };
    p.rect_filled(r, 8.0, bg);
    let pic = Rect::from_min_size(r.min + vec2(0.0, 4.0), vec2(r.width(), 42.0));
    picture(p, pic);
    let mut job = egui::text::LayoutJob::simple(caption.to_owned(), FontId::proportional(10.5), ICON_FG, r.width() - 6.0);
    job.halign = egui::Align::Center;
    job.wrap.max_rows = 2;
    let g = p.layout_job(job);
    p.galley(pos2(r.center().x, pic.bottom() + 2.0), g, ICON_FG);
    labeled(&resp, caption, false);

    resp.dnd_set_drag_payload(item);
    // While dragging, a copy of the picture follows the pointer.
    if resp.dragged()
        && let Some(at) = ui.ctx().pointer_interact_pos()
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let ghost = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, resp.id));
        let gr = Rect::from_center_size(at, vec2(56.0, 52.0));
        ghost.rect(gr, 10.0, Color32::from_white_alpha(235), Stroke::new(1.0, SELECT), StrokeKind::Inside);
        picture(&ghost, gr);
    }
    resp
}
