//! Export a document as a standalone SVG file (icons are embedded).

use crate::components::Outline;
use crate::model::{Document, Id, Kind, Style, label_point};
use eframe::egui::{Pos2, Rect};
use std::collections::HashMap;
use std::fmt::Write;

const FONT: &str = "Helvetica, Arial, sans-serif";

/// `fill="…" fill-opacity="…"` for a possibly transparent color.
fn paint(attr: &str, c: [u8; 4]) -> String {
    if c[3] == 0 {
        format!(r#"{attr}="none""#)
    } else {
        format!(r##"{attr}="#{:02x}{:02x}{:02x}" {attr}-opacity="{:.3}""##, c[0], c[1], c[2], c[3] as f32 / 255.0)
    }
}

fn stroke_attrs(s: &Style) -> String {
    let dash = match s.pattern() {
        Some((d, g)) => format!(r#" stroke-dasharray="{} {}""#, s.stroke_width * d, s.stroke_width * g),
        None => String::new(),
    };
    format!(r#"{} stroke-width="{}"{dash}"#, paint("stroke", s.stroke), s.stroke_width)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Multi-line text whose block is centered vertically on `y`.
/// A component's colored badge with its white glyph, matching `render::badge`.
fn badge(o: &mut String, comp: crate::components::Component, x: f32, y: f32, size: f32, col: &str) {
    let _ = writeln!(o, r#"<rect x="{x}" y="{y}" width="{size}" height="{size}" rx="{}" fill="{col}"/>"#, size * 0.24);
    let inset = size * 0.17;
    let scale = (size - 2.0 * inset) / 24.0;
    let _ = writeln!(
        o,
        r#"<g transform="translate({},{}) scale({scale})" {}>{}</g>"#,
        x + inset,
        y + inset,
        crate::components::GLYPH_PEN,
        comp.glyph()
    );
}

fn text(out: &mut String, x: f32, y: f32, size: f32, color: &str, anchor: &str, s: &str) {
    let lines: Vec<&str> = s.lines().collect();
    let lh = size * 1.25;
    let y0 = y - lh * (lines.len() as f32 - 1.0) / 2.0;
    for (i, line) in lines.iter().enumerate() {
        let _ = writeln!(
            out,
            r#"<text x="{x}" y="{}" font-size="{size}" fill="{color}" text-anchor="{anchor}" dominant-baseline="central">{}</text>"#,
            y0 + i as f32 * lh,
            esc(line)
        );
    }
}

pub fn export(doc: &Document, routes: &HashMap<Id, Vec<Pos2>>) -> String {
    let mut bounds = Rect::NOTHING;
    for s in &doc.shapes {
        bounds = bounds.union(s.hit_rect());
    }
    for pts in routes.values() {
        for p in pts {
            bounds.extend_with(*p);
        }
    }
    if !bounds.is_positive() {
        bounds = Rect::from_min_size(Default::default(), [100.0, 100.0].into());
    }
    let b = bounds.expand(40.0);

    let mut o = String::new();
    let _ = writeln!(
        o,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="{} {} {} {}" width="{}" height="{}" font-family="{FONT}">"#,
        b.min.x, b.min.y, b.width(), b.height(), b.width(), b.height()
    );
    let _ = writeln!(o, r##"<rect x="{}" y="{}" width="{}" height="{}" fill="#ffffff"/>"##, b.min.x, b.min.y, b.width(), b.height());

    let order = doc.paint_order();
    let (groups, nodes): (Vec<_>, Vec<_>) = order.into_iter().partition(|s| s.kind.is_container());
    let faded = |o: &mut String, opacity: f32, f: &dyn Fn(&mut String)| {
        if opacity < 0.999 {
            let _ = writeln!(o, r#"<g opacity="{:.3}">"#, opacity.clamp(0.0, 1.0));
            f(o);
            o.push_str("</g>\n");
        } else {
            f(o);
        }
    };
    let opacity = |s: &crate::model::Shape| if s.kind.uses_colors() { s.style.opacity } else { 1.0 };
    for s in groups {
        faded(&mut o, opacity(s), &|o| shape(o, doc, s));
    }
    let labels = crate::routing::label_positions(doc, routes);
    for a in &doc.arrows {
        let Some(pts) = routes.get(&a.id) else { continue };
        faded(&mut o, a.style.opacity, &|o| arrow(o, a, pts, labels.get(&a.id).copied()));
    }
    for s in nodes {
        faded(&mut o, opacity(s), &|o| shape(o, doc, s));
    }
    o.push_str("</svg>\n");
    o
}

fn arrow(o: &mut String, a: &crate::model::Arrow, pts: &[Pos2], label_at: Option<Pos2>) {
    if pts.len() < 2 {
        return;
    }
    let st = &a.style;
    let col = format!("#{:02x}{:02x}{:02x}", st.stroke[0], st.stroke[1], st.stroke[2]);
    let n = pts.len();
    let size = crate::render::head_size(st.stroke_width);
    let head_end = size.min((pts[n - 1] - pts[n - 2]).length() * 0.8);
    let head_start = size.min((pts[1] - pts[0]).length() * 0.8);
    let mut line: Vec<Pos2> = pts.to_vec();
    pull_back(&mut line, head_end * crate::render::head_inset(st.head_end));
    line.reverse();
    pull_back(&mut line, head_start * crate::render::head_inset(st.head_start));
    line.reverse();
    let points: Vec<String> = line.iter().map(|p| format!("{},{}", p.x, p.y)).collect();
    let _ = writeln!(o, r#"<polyline points="{}" fill="none" {} stroke-linejoin="round"/>"#, points.join(" "), stroke_attrs(st));
    end_mark(o, pts[n - 1], pts[n - 2], st.head_end, head_end, &col);
    end_mark(o, pts[0], pts[1], st.head_start, head_start, &col);
    if !a.label.is_empty() {
        let m = label_at.unwrap_or_else(|| label_point(pts));
        let fs = st.font_size;
        let w = a.label.chars().count() as f32 * fs * 0.55 + 10.0;
        let _ = writeln!(o, r##"<rect x="{}" y="{}" width="{w}" height="{}" rx="4" fill="#ffffff"/>"##, m.x - w / 2.0, m.y - fs * 0.75, fs * 1.5);
        text(o, m.x, m.y, fs, "#1e1e1e", "middle", &a.label);
    }
}

fn pull_back(pts: &mut [Pos2], d: f32) {
    let n = pts.len();
    let seg = pts[n - 1] - pts[n - 2];
    let len = seg.length();
    if d > 0.0 && len > 0.01 {
        pts[n - 1] -= seg / len * d.min(len * 0.9);
    }
}

fn end_mark(o: &mut String, tip: Pos2, prev: Pos2, h: crate::model::Head, size: f32, col: &str) {
    let d = tip - prev;
    if d.length() < 0.01 {
        return;
    }
    let d = d.normalized();
    match h {
        crate::model::Head::None => {}
        crate::model::Head::Arrow => {
            let n = eframe::egui::vec2(-d.y, d.x);
            let (l, r) = (tip - d * size + n * size * 0.45, tip - d * size - n * size * 0.45);
            let _ = writeln!(o, r#"<path d="M{},{} L{},{} L{},{} Z" fill="{col}"/>"#, tip.x, tip.y, l.x, l.y, r.x, r.y);
        }
        crate::model::Head::Dot => {
            let c = tip - d * size * 0.3;
            let _ = writeln!(o, r#"<circle cx="{}" cy="{}" r="{}" fill="{col}"/>"#, c.x, c.y, size * 0.3);
        }
    }
}

fn shape(o: &mut String, doc: &Document, s: &crate::model::Shape) {
    let r = s.rect();
    let (x, y, w, h) = (r.min.x, r.min.y, r.width(), r.height());
    let c = r.center();
    let st = &s.style;
    let fs = st.font_size;
    let ink = format!("#{:02x}{:02x}{:02x}", st.stroke[0], st.stroke[1], st.stroke[2]);
    match s.kind {
        Kind::Rect => {
            let _ = writeln!(o, r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{}" {} {}/>"#, crate::render::rect_radius(st, r, 1.0), paint("fill", st.fill), stroke_attrs(st));
            text(o, c.x, c.y, fs, &ink, "middle", &s.label);
        }
        Kind::Ellipse => {
            let _ = writeln!(o, r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" {} {}/>"#, c.x, c.y, w / 2.0, h / 2.0, paint("fill", st.fill), stroke_attrs(st));
            text(o, c.x, c.y, fs, &ink, "middle", &s.label);
        }
        Kind::Diamond => {
            let _ = writeln!(o, r#"<path d="M{},{y} L{},{} L{},{} L{x},{} Z" {} {} stroke-linejoin="round"/>"#, c.x, x + w, c.y, c.x, y + h, c.y, paint("fill", st.fill), stroke_attrs(st));
            text(o, c.x, c.y, fs, &ink, "middle", &s.label);
        }
        Kind::Text => {
            for (i, line) in s.label.lines().enumerate() {
                let _ = writeln!(o, r#"<text x="{}" y="{}" font-size="{fs}" fill="{ink}" dominant-baseline="hanging">{}</text>"#, x + 4.0, y + 2.0 + i as f32 * fs * 1.25, esc(line));
            }
        }
        Kind::Icon => {
            if let Some(uri) = s.icon.as_ref().and_then(|k| doc.assets.get(k)) {
                let _ = writeln!(o, r#"<image x="{x}" y="{y}" width="{w}" height="{h}" preserveAspectRatio="xMidYMid meet" href="{uri}" xlink:href="{uri}"/>"#);
            }
            text(o, c.x, y + h + fs * 0.9, fs, "#1e1e1e", "middle", &s.label);
        }
        Kind::Component(comp) => {
            let col_hex = format!("#{:02x}{:02x}{:02x}", st.stroke[0], st.stroke[1], st.stroke[2]);
            let fill = paint("fill", st.fill);
            let line = stroke_attrs(st);
            let rad = |d: f32| if st.sharp { 0.0 } else { d };
            match comp.outline() {
                Outline::Dashed => {
                    let _ = writeln!(o, r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{}" {fill} {line}/>"#, rad(10.0));
                    badge(o, comp, x + 10.0, y + 10.0, 26.0, &col_hex);
                    text(o, x + 44.0, y + 23.0, fs, &col_hex, "start", &s.label);
                    return;
                }
                Outline::Person => {
                    let hr = w.min(h) * 0.2;
                    let _ = writeln!(o, r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" {fill} {line}/>"#, x + w * 0.12, y + 2.0 * hr + 6.0, w * 0.76, h - 2.0 * hr - 6.0, w * 0.3);
                    let _ = writeln!(o, r#"<circle cx="{}" cy="{}" r="{hr}" {fill} {line}/>"#, c.x, y + hr + 2.0);
                    text(o, c.x, y + h + fs * 0.9, fs, "#1e1e1e", "middle", &s.label);
                    return;
                }
                Outline::Cylinder => {
                    let ry = (h * 0.13).min(14.0);
                    let _ = writeln!(o, r#"<path d="M{x},{t} L{x},{bt} A{rx},{ry} 0 0 0 {r},{bt} L{r},{t}" {fill} {line}/>"#, t = y + ry, bt = y + h - ry, rx = w / 2.0, r = x + w);
                    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * 0.15).round() as u8;
                    let top = [mix(st.fill[0], st.stroke[0]), mix(st.fill[1], st.stroke[1]), mix(st.fill[2], st.stroke[2]), st.fill[3]];
                    let _ = writeln!(o, r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{ry}" {} {line}/>"#, c.x, y + ry, w / 2.0, paint("fill", top));
                }
                Outline::Pill => {
                    let _ = writeln!(o, r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{}" {fill} {line}/>"#, h / 2.0);
                }
                Outline::Box => {
                    let _ = writeln!(o, r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{}" {fill} {line}/>"#, rad(8.0));
                }
            }
            let bs = (h * 0.5).min(30.0);
            let by = if comp.outline() == Outline::Cylinder { c.y + (h * 0.13).min(14.0) / 2.0 } else { c.y };
            badge(o, comp, x + 10.0, by - bs / 2.0, bs, &col_hex);
            let left = x + 14.0 + bs;
            text(o, (left + x + w - 6.0) / 2.0, by, fs, "#1e1e1e", "middle", &s.label);
        }
    }
}
