//! Painting the document onto an egui canvas.

use crate::components::{Component, Outline};
use crate::model::{Arrow, Head, Kind, Shape, label_point};

use eframe::egui::{
    Align, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, TextureId, Vec2, epaint, pos2,
    text::LayoutJob, vec2,
};

pub const INK: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1e);
pub const CANVAS_BG: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
pub const SELECT: Color32 = Color32::from_rgb(0x69, 0x65, 0xdb);
pub const HANDLE: f32 = 9.0;

/// Maps world coordinates to screen coordinates and back.
#[derive(Clone, Copy)]
pub struct View {
    pub origin: Pos2,
    pub offset: Vec2,
    pub zoom: f32,
}

impl View {
    pub fn to_screen(&self, p: Pos2) -> Pos2 {
        self.origin + self.offset + p.to_vec2() * self.zoom
    }
    pub fn to_world(&self, p: Pos2) -> Pos2 {
        ((p - self.origin - self.offset) / self.zoom).to_pos2()
    }
    pub fn rect(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(r.min), self.to_screen(r.max))
    }
}

pub fn draw_grid(p: &Painter, rect: Rect, view: &View) {
    p.rect_filled(rect, 0.0, CANVAS_BG);
    let mut step = 20.0 * view.zoom;
    while step < 12.0 {
        step *= 2.0;
    }
    let start = rect.min + vec2(view.offset.x.rem_euclid(step), view.offset.y.rem_euclid(step));
    let dot = Color32::from_gray(0xdd);
    let mut y = start.y;
    while y < rect.max.y {
        let mut x = start.x;
        while x < rect.max.x {
            p.circle_filled(pos2(x, y), 0.9, dot);
            x += step;
        }
        y += step;
    }
}

/// Paints wrapped, centered text so its middle sits at `center`.
pub fn centered_text(p: &Painter, text: &str, center: Pos2, size: f32, width: f32, color: Color32) {
    if text.is_empty() || size < 3.0 {
        return;
    }
    let mut job = LayoutJob::simple(text.to_owned(), FontId::proportional(size), color, width.max(10.0));
    job.halign = Align::Center;
    let g = p.layout_job(job);
    let pos = center - g.rect.center().to_vec2();
    p.galley(pos, g, color);
}

/// A polyline, solid or with a dash pattern (multiples of the stroke width).
fn outline(p: &Painter, pts: &[Pos2], stroke: Stroke, pattern: Option<(f32, f32)>) {
    match pattern {
        Some((dash, gap)) => {
            let w = stroke.width.max(1.0);
            p.extend(epaint::Shape::dashed_line(pts, stroke, w * dash, w * gap));
        }
        None => {
            p.add(epaint::Shape::line(pts.to_vec(), stroke));
        }
    }
}

/// Closed outline of a rounded rectangle, for patterned strokes.
fn rounded_rect_points(r: Rect, rad: f32) -> Vec<Pos2> {
    if rad < 0.5 {
        return vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    }
    let corners = [
        (pos2(r.right() - rad, r.top() + rad), -90.0f32),
        (pos2(r.right() - rad, r.bottom() - rad), 0.0),
        (pos2(r.left() + rad, r.bottom() - rad), 90.0),
        (pos2(r.left() + rad, r.top() + rad), 180.0),
    ];
    let mut pts = Vec::new();
    for (c, start) in corners {
        for i in 0..=6 {
            let t = (start + i as f32 * 15.0).to_radians();
            pts.push(c + vec2(t.cos(), t.sin()) * rad);
        }
    }
    pts.push(pts[0]);
    pts
}

/// Corner radius of a rectangle shape on screen.
pub fn rect_radius(st: &crate::model::Style, r: Rect, z: f32) -> f32 {
    if st.sharp { 0.0 } else { (8.0 * z).min(r.width().min(r.height()) / 4.0) }
}

pub fn draw_shape(p: &Painter, view: &View, s: &Shape, show_label: bool, icon: Option<TextureId>) {
    let r = view.rect(s.rect());
    let z = view.zoom;
    let st = &s.style;
    let label = if show_label { s.label.as_str() } else { "" };
    let ink = st.stroke_color();
    let stroke = Stroke::new(st.stroke_width * z, ink);
    let fs = st.font_size * z;
    match s.kind {
        Kind::Rect => {
            let rad = rect_radius(st, r, z);
            p.rect_filled(r, rad, st.fill_color());
            if st.pattern().is_some() {
                outline(p, &rounded_rect_points(r, rad), stroke, st.pattern());
            } else {
                p.rect_stroke(r, rad, stroke, StrokeKind::Middle);
            }
            centered_text(p, label, r.center(), fs, r.width() - 12.0 * z, ink);
        }
        Kind::Ellipse => {
            let rad = r.size() / 2.0;
            p.add(epaint::Shape::ellipse_filled(r.center(), rad, st.fill_color()));
            if st.pattern().is_some() {
                let pts: Vec<Pos2> = (0..=64)
                    .map(|i| {
                        let t = i as f32 / 64.0 * std::f32::consts::TAU;
                        r.center() + vec2(t.cos() * rad.x, t.sin() * rad.y)
                    })
                    .collect();
                outline(p, &pts, stroke, st.pattern());
            } else {
                p.add(epaint::Shape::ellipse_stroke(r.center(), rad, stroke));
            }
            centered_text(p, label, r.center(), fs, r.width() * 0.75, ink);
        }
        Kind::Diamond => {
            let c = r.center();
            let pts = vec![pos2(c.x, r.top()), pos2(r.right(), c.y), pos2(c.x, r.bottom()), pos2(r.left(), c.y)];
            p.add(epaint::Shape::convex_polygon(pts.clone(), st.fill_color(), Stroke::NONE));
            let mut closed = pts;
            closed.push(closed[0]);
            outline(p, &closed, stroke, st.pattern());
            centered_text(p, label, c, fs, r.width() * 0.55, ink);
        }
        Kind::Text => {
            if !label.is_empty() {
                let g = p.layout_no_wrap(label.to_owned(), FontId::proportional(fs), ink);
                p.galley(r.min + vec2(4.0, 2.0) * z, g, ink);
            }
        }
        Kind::Icon => {
            match icon {
                Some(tex) => {
                    p.image(tex, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    p.rect(r, 6.0 * z, Color32::from_gray(245), Stroke::new(1.0, Color32::from_gray(200)), StrokeKind::Inside);
                }
            }
            centered_text(p, label, pos2(r.center().x, r.bottom() + fs * 0.9), fs, (r.width() * 3.6).max(230.0 * z), INK);
        }
        Kind::Component(c) => draw_component(p, c, r, z, label, st),
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), a.a())
}

/// A component's outline with a dash pattern, or solid.
fn component_outline(p: &Painter, r: Rect, rad: f32, stroke: Stroke, pattern: Option<(f32, f32)>) {
    match pattern {
        Some(_) => outline(p, &rounded_rect_points(r, rad), stroke, pattern),
        None => {
            p.rect_stroke(r, rad, stroke, StrokeKind::Inside);
        }
    }
}

fn draw_component(p: &Painter, c: Component, r: Rect, z: f32, label: &str, st: &crate::model::Style) {
    let fs = st.font_size * z;
    let col = st.stroke_color();
    let fill = st.fill_color();
    let ink = INK.gamma_multiply(st.opacity.clamp(0.0, 1.0));
    let stroke = Stroke::new(st.stroke_width * z, col);
    let pattern = st.pattern();
    let mut badge_y = r.center().y;
    let radius = |default: f32| if st.sharp { 0.0 } else { default * z };

    match c.outline() {
        Outline::Box => {
            let rad = radius(8.0);
            p.rect_filled(r, rad, fill);
            component_outline(p, r, rad, stroke, pattern);
        }
        Outline::Pill => {
            let rad = r.height() / 2.0;
            p.rect_filled(r, rad, fill);
            component_outline(p, r, rad, stroke, pattern);
        }
        Outline::Cylinder => {
            let ry = (r.height() * 0.13).min(14.0 * z);
            let (top, bot, cx, rx) = (r.top() + ry, r.bottom() - ry, r.center().x, r.width() / 2.0);
            let ellipse = |center: Pos2, f: Color32| {
                p.add(epaint::Shape::ellipse_filled(center, vec2(rx, ry), f));
                if pattern.is_none() {
                    p.add(epaint::Shape::ellipse_stroke(center, vec2(rx, ry), stroke));
                } else {
                    let pts: Vec<Pos2> = (0..=48)
                        .map(|i| {
                            let t = i as f32 / 48.0 * std::f32::consts::TAU;
                            center + vec2(t.cos() * rx, t.sin() * ry)
                        })
                        .collect();
                    outline(p, &pts, stroke, pattern);
                }
            };
            ellipse(pos2(cx, bot), fill);
            p.rect_filled(Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), bot)), 0.0, fill);
            outline(p, &[pos2(r.left(), top), pos2(r.left(), bot)], stroke, pattern);
            outline(p, &[pos2(r.right(), top), pos2(r.right(), bot)], stroke, pattern);
            ellipse(pos2(cx, top), mix(fill, col, 0.15));
            badge_y += ry / 2.0;
        }
        Outline::Person => {
            let hr = r.width().min(r.height()) * 0.2;
            let head = pos2(r.center().x, r.top() + hr + 2.0 * z);
            let body = Rect::from_min_max(
                pos2(r.left() + r.width() * 0.12, head.y + hr + 4.0 * z),
                pos2(r.right() - r.width() * 0.12, r.bottom()),
            );
            p.rect_filled(body, body.width() * 0.4, fill);
            component_outline(p, body, body.width() * 0.4, stroke, pattern);
            p.circle_filled(head, hr, fill);
            let ring: Vec<Pos2> = (0..=40)
                .map(|i| {
                    let t = i as f32 / 40.0 * std::f32::consts::TAU;
                    head + vec2(t.cos(), t.sin()) * hr
                })
                .collect();
            outline(p, &ring, stroke, pattern);
            centered_text(p, label, pos2(r.center().x, r.bottom() + fs * 0.9), fs, 200.0 * z, ink);
            return;
        }
        Outline::Dashed => {
            let rad = radius(10.0);
            p.rect_filled(r, rad, fill);
            component_outline(p, r, rad, stroke, pattern);
            let bs = 26.0 * z;
            let br = Rect::from_min_size(r.min + vec2(10.0, 10.0) * z, vec2(bs, bs));
            badge(p, c, br, col);
            if !label.is_empty() && z > 0.2 {
                let g = p.layout_no_wrap(label.to_owned(), FontId::proportional(fs), col);
                let pos = pos2(br.right() + 8.0 * z, br.center().y - g.size().y / 2.0);
                p.galley(pos, g, col);
            }
            return;
        }
    }

    let bs = (r.height() * 0.5).min(30.0 * z);
    let br = Rect::from_center_size(pos2(r.left() + 10.0 * z + bs / 2.0, badge_y), vec2(bs, bs));
    badge(p, c, br, col);
    let area = Rect::from_min_max(pos2(br.right() + 4.0 * z, r.top()), pos2(r.right() - 6.0 * z, r.bottom()));
    centered_text(p, label, pos2(area.center().x, badge_y), fs, area.width(), ink);
}

/// A component's colored badge with its white glyph.
pub fn badge(p: &Painter, c: Component, br: Rect, col: Color32) {
    p.rect_filled(br, br.width() * 0.24, col);
    let inner = br.shrink(br.width() * 0.17);
    let px = inner.width() * p.ctx().pixels_per_point();
    if px < 5.0 {
        return;
    }
    if let Some(tex) = glyph_texture(p.ctx(), c, px) {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.image(tex, inner, uv, Color32::WHITE);
    }
}

thread_local! {
    static GLYPHS: std::cell::RefCell<std::collections::HashMap<(Component, u32), eframe::egui::TextureHandle>> = Default::default();
}

/// The glyph rasterized at the next size step at or above `px` physical pixels.
fn glyph_texture(ctx: &eframe::egui::Context, c: Component, px: f32) -> Option<eframe::egui::TextureId> {
    let step = [16u32, 24, 32, 48, 64, 96, 128, 192, 256].into_iter().find(|s| *s as f32 >= px).unwrap_or(256);
    GLYPHS.with(|g| {
        let mut g = g.borrow_mut();
        if let Some(t) = g.get(&(c, step)) {
            return Some(t.id());
        }
        let img = crate::icons::rasterize(c.glyph_svg().as_bytes(), step)?;
        let t = ctx.load_texture(format!("glyph-{c:?}-{step}"), img, eframe::egui::TextureOptions::LINEAR);
        let id = t.id();
        g.insert((c, step), t);
        Some(id)
    })
}

/// Paints an arrow along `pts` (world coordinates).
pub fn draw_arrow(p: &Painter, view: &View, a: &Arrow, pts: &[Pos2], label_at: Option<Pos2>, selected: bool, show_label: bool) {
    if pts.len() < 2 {
        return;
    }
    let screen: Vec<Pos2> = pts.iter().map(|q| view.to_screen(*q)).collect();
    if selected {
        p.add(epaint::Shape::line(screen.clone(), Stroke::new((a.style.stroke_width + 6.0) * view.zoom, SELECT.gamma_multiply(0.25))));
    }
    draw_arrow_path(p, &screen, view.zoom, a.style.stroke_color(), &a.style);
    if show_label && !a.label.is_empty() {
        let mid = view.to_screen(label_at.unwrap_or_else(|| label_point(pts)));
        let g = p.layout_no_wrap(a.label.clone(), FontId::proportional(a.style.font_size * view.zoom), INK);
        let bg = Rect::from_center_size(mid, g.size() + vec2(8.0, 4.0) * view.zoom);
        p.rect_filled(bg, 4.0 * view.zoom, CANVAS_BG);
        p.galley(bg.center() - g.size() / 2.0, g, INK);
    }
}

/// Size of an arrowhead for a stroke width, in unzoomed units.
pub fn head_size(width: f32) -> f32 {
    12.0 * (width / 2.0).sqrt()
}

/// How far the line stops short of an end with this head, as a fraction of the head size.
pub fn head_inset(h: Head) -> f32 {
    match h {
        Head::None => 0.0,
        Head::Arrow => 0.8,
        Head::Dot => 0.3,
    }
}

/// Moves the end of `pts` back by `d` along its last segment.
fn pull_back(pts: &mut [Pos2], d: f32) {
    let n = pts.len();
    if n < 2 || d <= 0.0 {
        return;
    }
    let seg = pts[n - 1] - pts[n - 2];
    let len = seg.length();
    if len > 0.01 {
        pts[n - 1] -= seg / len * d.min(len * 0.9);
    }
}

/// A polyline in screen coordinates with the style's line pattern and arrow ends.
pub fn draw_arrow_path(p: &Painter, pts: &[Pos2], z: f32, color: Color32, st: &crate::model::Style) {
    let n = pts.len();
    if n < 2 || (pts[n - 1] - pts[0]).length() < 0.5 && n == 2 {
        return;
    }
    let first_len = (pts[1] - pts[0]).length();
    let last_len = (pts[n - 1] - pts[n - 2]).length();
    let head_end = (head_size(st.stroke_width) * z).min(last_len * 0.8);
    let head_start = (head_size(st.stroke_width) * z).min(first_len * 0.8);
    let mut line = pts.to_vec();
    pull_back(&mut line, head_end * head_inset(st.head_end));
    line.reverse();
    pull_back(&mut line, head_start * head_inset(st.head_start));
    line.reverse();
    outline(p, &line, Stroke::new(st.stroke_width * z, color), st.pattern());
    end_mark(p, pts[n - 1], pts[n - 2], st.head_end, head_end, color);
    end_mark(p, pts[0], pts[1], st.head_start, head_start, color);
}

fn end_mark(p: &Painter, tip: Pos2, prev: Pos2, h: Head, size: f32, color: Color32) {
    let d = tip - prev;
    if d.length() < 0.01 {
        return;
    }
    let dir = d.normalized();
    match h {
        Head::None => {}
        Head::Arrow => {
            let nrm = vec2(-dir.y, dir.x);
            let tri = vec![tip, tip - dir * size + nrm * size * 0.45, tip - dir * size - nrm * size * 0.45];
            p.add(epaint::Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        Head::Dot => {
            p.circle_filled(tip - dir * size * 0.3, size * 0.3, color);
        }
    }
}

pub fn draw_selection(p: &Painter, r: Rect, with_handle: bool) {
    let r = r.expand(5.0);
    p.rect_stroke(r, 3.0, Stroke::new(1.0, SELECT), StrokeKind::Middle);
    if with_handle {
        let h = Rect::from_center_size(r.max, vec2(HANDLE, HANDLE));
        p.rect(h, 2.0, Color32::WHITE, Stroke::new(1.5, SELECT), StrokeKind::Middle);
    }
}

pub fn draw_handle(p: &Painter, at: Pos2) {
    p.circle(at, HANDLE / 2.0 + 1.0, Color32::WHITE, Stroke::new(1.5, SELECT));
}
