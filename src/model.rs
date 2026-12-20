//! Document model: shapes, arrows, styles and embedded icon assets.
//! Everything here is plain data so it can be saved as JSON.

use crate::components::Component;
use eframe::egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

pub type Id = u64;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Rect,
    Ellipse,
    Diamond,
    Text,
    Component(Component),
    /// An image from an icon pack; `Shape::icon` names its asset.
    Icon,
}

impl Kind {
    pub fn is_container(self) -> bool {
        matches!(self, Kind::Component(c) if c.is_container())
    }

    /// Whether the stroke and fill colors of the style apply to this kind
    /// (everything but imported icons).
    pub fn uses_colors(self) -> bool {
        !matches!(self, Kind::Icon)
    }

    /// Whether the background color applies.
    pub fn fillable(self) -> bool {
        match self {
            Kind::Rect | Kind::Ellipse | Kind::Diamond => true,
            Kind::Component(_) => true,
            Kind::Text | Kind::Icon => false,
        }
    }

    /// Whether the shape has corners that can be sharp or round.
    pub fn cornered(self) -> bool {
        use crate::components::Outline;
        match self {
            Kind::Rect => true,
            Kind::Component(c) => matches!(c.outline(), Outline::Box | Outline::Dashed),
            _ => false,
        }
    }

    pub fn default_font_size(self) -> f32 {
        match self {
            Kind::Text => 20.0,
            Kind::Component(_) | Kind::Icon => 14.0,
            _ => 16.0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Style {
    pub stroke: [u8; 4],
    pub fill: [u8; 4],
    pub stroke_width: f32,
    pub dashed: bool,
    pub font_size: f32,
    /// Dotted line; wins over `dashed`.
    pub dotted: bool,
    /// Square corners on rectangles.
    pub sharp: bool,
    /// 0–1, applied to stroke, fill and text.
    pub opacity: f32,
    /// Arrow ends.
    pub head_start: Head,
    pub head_end: Head,
}

/// What an arrow end looks like.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Head {
    None,
    #[default]
    Arrow,
    Dot,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            stroke: [0x1e, 0x1e, 0x1e, 255],
            fill: [0, 0, 0, 0],
            stroke_width: 2.0,
            dashed: false,
            font_size: 16.0,
            dotted: false,
            sharp: false,
            opacity: 1.0,
            head_start: Head::None,
            head_end: Head::Arrow,
        }
    }
}

impl Style {
    pub fn for_kind(kind: Kind) -> Self {
        match kind {
            Kind::Component(c) => Self::for_component(c),
            _ => Self { font_size: kind.default_font_size(), ..Default::default() },
        }
    }

    /// A built-in component's own look: its accent color as the stroke, a light tint of
    /// it as the background, and dashes for regions and clusters.
    pub fn for_component(c: crate::components::Component) -> Self {
        let col = c.color();
        let t = if c.is_container() { 0.95 } else { 0.88 };
        let tint = |v: u8| (v as f32 + (255.0 - v as f32) * t) as u8;
        Self {
            stroke: [col.r(), col.g(), col.b(), 255],
            fill: [tint(col.r()), tint(col.g()), tint(col.b()), 255],
            stroke_width: 1.5,
            dashed: c.dashed(),
            font_size: Kind::Component(c).default_font_size(),
            ..Default::default()
        }
    }
    pub fn for_arrow() -> Self {
        Self { font_size: 14.0, ..Default::default() }
    }
    fn alpha(&self, a: u8) -> u8 {
        (a as f32 * self.opacity.clamp(0.0, 1.0)).round() as u8
    }
    pub fn stroke_color(&self) -> Color32 {
        let [r, g, b, a] = self.stroke;
        Color32::from_rgba_unmultiplied(r, g, b, self.alpha(a))
    }
    pub fn fill_color(&self) -> Color32 {
        let [r, g, b, a] = self.fill;
        Color32::from_rgba_unmultiplied(r, g, b, self.alpha(a))
    }
    /// Dash and gap lengths, as multiples of the stroke width; `None` when solid.
    pub fn pattern(&self) -> Option<(f32, f32)> {
        if self.dotted {
            Some((1.0, 2.0))
        } else if self.dashed {
            Some((4.0, 3.0))
        } else {
            None
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Shape {
    pub id: Id,
    pub kind: Kind,
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub label: String,
    #[serde(default)]
    pub style: Style,
    /// Asset key of the image, for `Kind::Icon`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// False for components saved before their style was editable; see `Document::upgrade`.
    #[serde(default)]
    pub styled: bool,
}

impl Shape {
    pub fn new(id: Id, kind: Kind, rect: Rect, label: &str) -> Self {
        let mut s = Shape {
            id,
            kind,
            pos: [0.0; 2],
            size: [0.0; 2],
            label: label.to_owned(),
            style: Style::for_kind(kind),
            icon: None,
            styled: true,
        };
        s.set_rect(rect);
        s
    }

    pub fn rect(&self) -> Rect {
        Rect::from_min_size(pos2(self.pos[0], self.pos[1]), vec2(self.size[0], self.size[1]))
    }

    pub fn set_rect(&mut self, r: Rect) {
        self.pos = [r.min.x, r.min.y];
        self.size = [r.width(), r.height()];
    }

    pub fn translate(&mut self, d: Vec2) {
        self.pos[0] += d.x;
        self.pos[1] += d.y;
    }

    /// The area that counts as the shape when clicking or box-selecting it.
    pub fn hit_rect(&self) -> Rect {
        let mut r = self.rect();
        // Labels of persons and icons sit below the outline.
        if matches!(self.kind, Kind::Icon | Kind::Component(Component::User)) && !self.label.is_empty() {
            r.max.y += self.style.font_size * 1.6;
        }
        r
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub enum End {
    Shape(Id),
    Point([f32; 2]),
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Route {
    Straight,
    /// Right angles only, going around other shapes.
    #[default]
    Elbow,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Arrow {
    pub id: Id,
    pub from: End,
    pub to: End,
    pub label: String,
    #[serde(default)]
    pub route: Route,
    #[serde(default = "Style::for_arrow")]
    pub style: Style,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Document {
    pub shapes: Vec<Shape>,
    pub arrows: Vec<Arrow>,
    pub next_id: Id,
    /// Icon files embedded in the document, by asset key: base64 SVG or PNG data.
    #[serde(default)]
    pub assets: BTreeMap<String, Arc<str>>,
}

impl Document {
    /// Brings documents from older versions up to date. Call after reading one.
    pub fn upgrade(&mut self) {
        for s in &mut self.shapes {
            if !s.styled {
                if let Kind::Component(c) = s.kind {
                    s.style = Style { font_size: s.style.font_size, ..Style::for_component(c) };
                }
                s.styled = true;
            }
        }
    }

    pub fn alloc_id(&mut self) -> Id {
        self.next_id += 1;
        self.next_id
    }

    pub fn shape(&self, id: Id) -> Option<&Shape> {
        self.shapes.iter().find(|s| s.id == id)
    }

    pub fn shape_mut(&mut self, id: Id) -> Option<&mut Shape> {
        self.shapes.iter_mut().find(|s| s.id == id)
    }

    pub fn arrow(&self, id: Id) -> Option<&Arrow> {
        self.arrows.iter().find(|a| a.id == id)
    }

    pub fn arrow_mut(&mut self, id: Id) -> Option<&mut Arrow> {
        self.arrows.iter_mut().find(|a| a.id == id)
    }

    /// Removes a shape or an arrow, and every arrow attached to a removed shape.
    pub fn remove(&mut self, id: Id) {
        self.shapes.retain(|s| s.id != id);
        self.arrows
            .retain(|a| a.id != id && a.from != End::Shape(id) && a.to != End::Shape(id));
    }

    /// Drops assets no shape uses any more.
    pub fn prune_assets(&mut self) {
        let used: std::collections::HashSet<&str> =
            self.shapes.iter().filter_map(|s| s.icon.as_deref()).collect();
        self.assets.retain(|k, _| used.contains(k.as_str()));
    }

    /// Shapes in paint order: containers at the back, then everything else.
    pub fn paint_order(&self) -> Vec<&Shape> {
        let mut v: Vec<&Shape> = self.shapes.iter().filter(|s| s.kind.is_container()).collect();
        v.extend(self.shapes.iter().filter(|s| !s.kind.is_container()));
        v
    }

    pub fn end_rect(&self, end: End) -> Option<Rect> {
        match end {
            End::Point(p) => Some(Rect::from_center_size(pos2(p[0], p[1]), Vec2::ZERO)),
            End::Shape(id) => self.shape(id).map(|s| s.rect()),
        }
    }

    /// The point an arrow end sits at; for a shape, where the line toward `toward` leaves it.
    pub fn end_point(&self, end: End, toward: Pos2) -> Option<Pos2> {
        match end {
            End::Point(p) => Some(pos2(p[0], p[1])),
            End::Shape(id) => Some(boundary_point(self.shape(id)?, toward)),
        }
    }

    pub fn end_center(&self, end: End) -> Option<Pos2> {
        self.end_rect(end).map(|r| r.center())
    }

    /// Both endpoints of a straight arrow, clipped to the shapes' borders.
    pub fn straight_points(&self, a: &Arrow) -> Option<(Pos2, Pos2)> {
        let ca = self.end_center(a.from)?;
        let cb = self.end_center(a.to)?;
        Some((self.end_point(a.from, cb)?, self.end_point(a.to, ca)?))
    }

    /// Bounding box of the given shapes.
    pub fn bounds_of(&self, ids: &[Id]) -> Rect {
        self.shapes
            .iter()
            .filter(|s| ids.contains(&s.id))
            .fold(Rect::NOTHING, |b, s| b.union(s.hit_rect()))
    }

    /// A copy holding only the given shapes, the arrows among them, and their assets.
    pub fn subset(&self, shape_ids: &[Id], arrow_ids: &[Id]) -> Document {
        let shapes: Vec<Shape> = self.shapes.iter().filter(|s| shape_ids.contains(&s.id)).cloned().collect();
        let inside = |e: &End| match e {
            End::Shape(id) => shape_ids.contains(id),
            End::Point(_) => true,
        };
        let arrows = self
            .arrows
            .iter()
            // Arrows between two included shapes come along; loose ones only when selected.
            .filter(|a| {
                inside(&a.from)
                    && inside(&a.to)
                    && (arrow_ids.contains(&a.id) || matches!((a.from, a.to), (End::Shape(_), End::Shape(_))))
            })
            .cloned()
            .collect();
        let mut d = Document { shapes, arrows, next_id: self.next_id, assets: self.assets.clone() };
        d.prune_assets();
        d
    }

    /// Adds every shape and arrow of `other` with fresh ids, shifted by `offset`.
    /// Returns the new shape and arrow ids.
    pub fn paste(&mut self, other: &Document, offset: Vec2) -> (Vec<Id>, Vec<Id>) {
        let mut map = std::collections::HashMap::new();
        let mut shape_ids = Vec::new();
        for s in &other.shapes {
            let mut s = s.clone();
            let id = self.alloc_id();
            map.insert(s.id, id);
            s.id = id;
            s.translate(offset);
            shape_ids.push(id);
            self.shapes.push(s);
        }
        let remap = |e: End| match e {
            End::Shape(id) => map.get(&id).map(|n| End::Shape(*n)),
            End::Point(p) => Some(End::Point([p[0] + offset.x, p[1] + offset.y])),
        };
        let mut arrow_ids = Vec::new();
        for a in &other.arrows {
            let (Some(from), Some(to)) = (remap(a.from), remap(a.to)) else { continue };
            let id = self.alloc_id();
            arrow_ids.push(id);
            self.arrows.push(Arrow { id, from, to, ..a.clone() });
        }
        for (k, v) in &other.assets {
            self.assets.entry(k.clone()).or_insert_with(|| v.clone());
        }
        (shape_ids, arrow_ids)
    }
}

/// Where the ray from the shape's center toward `toward` crosses its outline.
fn boundary_point(s: &Shape, toward: Pos2) -> Pos2 {
    let r = s.rect().expand(4.0);
    let c = r.center();
    let d = toward - c;
    if d.length_sq() < 1e-6 {
        return c;
    }
    let h = r.size() / 2.0;
    match s.kind {
        Kind::Ellipse => c + d / ((d.x / h.x).powi(2) + (d.y / h.y).powi(2)).sqrt(),
        Kind::Diamond => c + d / (d.x.abs() / h.x + d.y.abs() / h.y),
        _ => {
            let tx = if d.x.abs() > 1e-6 { h.x / d.x.abs() } else { f32::INFINITY };
            let ty = if d.y.abs() > 1e-6 { h.y / d.y.abs() } else { f32::INFINITY };
            c + d * tx.min(ty)
        }
    }
}

/// Distance from point `p` to the segment `a`–`b`.
pub fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 < 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

pub fn dist_to_polyline(p: Pos2, pts: &[Pos2]) -> f32 {
    pts.windows(2).map(|w| dist_to_segment(p, w[0], w[1])).fold(f32::INFINITY, f32::min)
}

/// Where an arrow's label goes: the middle of its longest segment, so labels of
/// arrows that share a short first stretch do not pile up.
pub fn label_point(pts: &[Pos2]) -> Pos2 {
    pts.windows(2)
        .max_by(|a, b| a[0].distance(a[1]).total_cmp(&b[0].distance(b[1])))
        .map(|w| w[0].lerp(w[1], 0.5))
        .unwrap_or_else(|| polyline_midpoint(pts))
}

/// The point halfway along a polyline, measured by length.
pub fn polyline_midpoint(pts: &[Pos2]) -> Pos2 {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total / 2.0;
    for w in pts.windows(2) {
        let l = w[0].distance(w[1]);
        if l >= left && l > 0.0 {
            return w[0].lerp(w[1], left / l);
        }
        left -= l;
    }
    pts.first().copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect_shape(id: Id, x: f32, y: f32) -> Shape {
        Shape::new(id, Kind::Rect, Rect::from_min_size(pos2(x, y), vec2(100.0, 50.0)), "")
    }

    #[test]
    fn arrow_ends_stop_at_shape_borders() {
        let mut d = Document::default();
        d.shapes.push(rect_shape(1, 0.0, 0.0));
        d.shapes.push(rect_shape(2, 300.0, 0.0));
        let a = Arrow { id: 3, from: End::Shape(1), to: End::Shape(2), label: String::new(), route: Route::Straight, style: Style::for_arrow() };
        let (p, q) = d.straight_points(&a).unwrap();
        assert!((p.x - 104.0).abs() < 0.01 && (p.y - 25.0).abs() < 0.01);
        assert!((q.x - 296.0).abs() < 0.01 && (q.y - 25.0).abs() < 0.01);
    }

    #[test]
    fn removing_a_shape_removes_its_arrows() {
        let mut d = crate::sample::rag_architecture();
        let agent = d.shapes.iter().find(|s| s.label == "RAG Agent").unwrap().id;
        let before = d.arrows.len();
        d.remove(agent);
        assert_eq!(d.arrows.len(), before - 3);
        assert!(d.shape(agent).is_none());
    }

    #[test]
    fn document_round_trips_through_json() {
        let d = crate::sample::rag_architecture();
        let back: Document = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(back.shapes.len(), d.shapes.len());
        assert_eq!(back.arrows.len(), d.arrows.len());
        assert_eq!(back.next_id, d.next_id);
    }

    #[test]
    fn subset_and_paste_keep_connections() {
        let mut d = crate::sample::rag_architecture();
        let ids: Vec<Id> = d.shapes.iter().filter(|s| !s.kind.is_container()).map(|s| s.id).collect();
        let sub = d.subset(&ids, &[]);
        assert_eq!(sub.arrows.len(), d.arrows.len());
        let (new_shapes, new_arrows) = d.paste(&sub, vec2(10.0, 10.0));
        assert_eq!(new_shapes.len(), ids.len());
        assert_eq!(new_arrows.len(), sub.arrows.len());
        for id in new_arrows {
            let a = d.arrow(id).unwrap();
            for e in [a.from, a.to] {
                if let End::Shape(s) = e {
                    assert!(new_shapes.contains(&s), "pasted arrow points at an old shape");
                }
            }
        }
    }

    #[test]
    fn svg_export_contains_every_label() {
        let d = crate::sample::rag_architecture();
        let svg = crate::svg::export(&d, &crate::routing::route_all(&d));
        assert!(svg.starts_with("<svg"));
        for s in &d.shapes {
            assert!(svg.contains(&s.label.replace('&', "&amp;")), "missing {}", s.label);
        }
    }

    #[test]
    fn styles_from_older_files_get_defaults() {
        let st: Style = serde_json::from_str(r#"{"stroke":[1,2,3,255],"fill":[0,0,0,0],"stroke_width":2.0,"dashed":true,"font_size":16.0}"#).unwrap();
        assert_eq!(st.opacity, 1.0);
        assert_eq!((st.head_start, st.head_end), (Head::None, Head::Arrow));
        assert!(!st.sharp && !st.dotted);
        assert_eq!(st.pattern(), Some((4.0, 3.0)));
    }

    #[test]
    fn svg_export_carries_style_options() {
        let mut d = Document::default();
        let mut a = rect_shape(1, 0.0, 0.0);
        a.style = Style { sharp: true, opacity: 0.5, dotted: true, ..a.style };
        d.shapes.push(a);
        d.shapes.push(rect_shape(2, 300.0, 0.0));
        let style = Style { head_start: Head::Dot, head_end: Head::None, ..Style::for_arrow() };
        d.arrows.push(Arrow { id: 3, from: End::Shape(1), to: End::Shape(2), label: String::new(), route: Route::Straight, style });
        let svg = crate::svg::export(&d, &crate::routing::route_all(&d));
        assert!(svg.contains(r#"<g opacity="0.500">"#), "opacity group");
        assert!(svg.contains(r#"rx="0""#), "sharp corners");
        assert!(svg.contains(r#"stroke-dasharray="2 4""#), "dotted pattern");
        assert!(svg.contains("<circle"), "dot at the arrow start");
        assert!(!svg.contains("Z\" fill="), "no arrowhead at the end");
    }

    #[test]
    fn components_from_older_files_get_their_own_look() {
        use crate::components::Component;
        let json = r#"{"shapes":[{"id":1,"kind":{"Component":"Vpc"},"pos":[0,0],"size":[400,300],"label":"VPC",
            "style":{"stroke":[30,30,30,255],"fill":[0,0,0,0],"stroke_width":2.0,"dashed":false,"font_size":14.0}}],
            "arrows":[],"next_id":2}"#;
        let mut d: Document = serde_json::from_str(json).unwrap();
        d.upgrade();
        let st = d.shapes[0].style;
        assert_eq!(st, Style { font_size: 14.0, ..Style::for_component(Component::Vpc) });
        // Once upgraded, an edited style is kept.
        d.shapes[0].style.stroke = [255, 0, 0, 255];
        let mut back: Document = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        back.upgrade();
        assert_eq!(back.shapes[0].style.stroke, [255, 0, 0, 255]);
    }
}
