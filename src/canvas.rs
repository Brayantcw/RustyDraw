//! The drawing canvas: pointer interaction, previews and painting.

use crate::app::{RustyDraw, Sel, Tool};
use crate::icons;
use crate::model::{Arrow, End, Id, Kind, Shape, Style, dist_to_polyline};
use crate::render::{self, HANDLE, INK, SELECT, View};
use crate::routing;
use crate::ui::LibItem;
use eframe::egui::{
    self, Color32, CursorIcon, FontId, Key, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, TextureId, Vec2,
    pos2, vec2,
};
use std::collections::HashMap;

pub enum Drag {
    None,
    Pan,
    Marquee { start: Pos2, additive: bool },
    Move { shapes: Vec<Id>, arrows: Vec<Id> },
    Resize { id: Id },
    Create { start: Pos2 },
    Arrow { from: End, start: Pos2 },
    /// Dragging one end of an arrow to reattach it; `head` is the pointed end.
    ArrowEnd { id: Id, head: bool },
}

impl RustyDraw {
    // ---------- hit testing (world coordinates) ----------

    pub fn hit_shape(&self, p: Pos2, include_groups: bool) -> Option<Id> {
        let tol = 4.0 / self.zoom;
        let hit = |s: &&Shape| s.hit_rect().expand(tol).contains(p);
        if let Some(s) = self.doc.shapes.iter().rev().filter(|s| !s.kind.is_container()).find(hit) {
            return Some(s.id);
        }
        if include_groups {
            return self.doc.shapes.iter().rev().filter(|s| s.kind.is_container()).find(hit).map(|s| s.id);
        }
        None
    }

    fn hit_arrow(&self, p: Pos2) -> Option<Id> {
        let tol = 7.0 / self.zoom;
        self.doc.arrows.iter().rev().find_map(|a| {
            let pts = self.routes.get(&a.id)?;
            (dist_to_polyline(p, pts) < tol).then_some(a.id)
        })
    }

    pub fn hit(&self, p: Pos2) -> Option<Sel> {
        if let Some(id) = self.hit_shape(p, false) {
            return Some(Sel::Shape(id));
        }
        if let Some(id) = self.hit_arrow(p) {
            return Some(Sel::Arrow(id));
        }
        self.hit_shape(p, true).map(Sel::Shape)
    }

    fn on_resize_handle(&self, view: &View, screen: Pos2) -> Option<Id> {
        let Some(Sel::Shape(id)) = self.sel.single() else { return None };
        let s = self.doc.shape(id)?;
        if s.kind == Kind::Text {
            return None;
        }
        let corner = view.rect(s.rect()).expand(5.0).max;
        (corner.distance(screen) <= HANDLE).then_some(id)
    }

    fn on_arrow_handle(&self, view: &View, screen: Pos2) -> Option<(Id, bool)> {
        let Some(Sel::Arrow(id)) = self.sel.single() else { return None };
        let pts = self.routes.get(&id)?;
        let (first, last) = (view.to_screen(*pts.first()?), view.to_screen(*pts.last()?));
        if last.distance(screen) <= HANDLE {
            Some((id, true))
        } else if first.distance(screen) <= HANDLE {
            Some((id, false))
        } else {
            None
        }
    }

    // ---------- creating ----------

    /// Creates a shape for the current tool; `default_size` centers a default-sized one on `r`.
    fn create_at(&mut self, r: Rect, default_size: bool) {
        let (kind, label, size) = match self.tool {
            Tool::Rect => (Kind::Rect, String::new(), [160.0, 90.0]),
            Tool::Diamond => (Kind::Diamond, String::new(), [150.0, 100.0]),
            Tool::Ellipse => (Kind::Ellipse, String::new(), [150.0, 90.0]),
            _ => return,
        };
        let r = if default_size { Rect::from_center_size(r.center(), vec2(size[0], size[1])) } else { r };
        self.add_shape(kind, r, &label);
        if !self.tool_locked {
            self.tool = Tool::Select;
        }
    }

    pub fn place_icon(&mut self, key: &str, name: &str, path: &std::path::Path, r: Rect) {
        let data = self.doc.assets.get(key).cloned().or_else(|| icons::file_to_data_uri(path).map(Into::into));
        let Some(data) = data else { return };
        let id = self.add_shape(Kind::Icon, r, name);
        self.doc.assets.insert(key.to_owned(), data);
        if let Some(s) = self.doc.shape_mut(id) {
            s.icon = Some(key.to_owned());
        }
    }

    pub fn place_library_item(&mut self, item: &LibItem, at: Pos2) {
        match item {
            LibItem::Component(c) => {
                let [w, h] = c.default_size();
                self.add_shape(Kind::Component(*c), Rect::from_center_size(at, vec2(w, h)), c.name());
            }
            LibItem::Icon(i) => {
                if let Some(e) = self.icons.entries.get(*i).cloned() {
                    self.place_icon(&e.key, &e.name, &e.path, Rect::from_center_size(at, vec2(64.0, 64.0)));
                }
            }
        }
    }

    fn new_arrow(&mut self, from: End, to: End) {
        self.checkpoint();
        let id = self.doc.alloc_id();
        let style = Style { font_size: 14.0, ..self.new_style };
        self.doc.arrows.push(Arrow { id, from, to, label: String::new(), route: self.new_route, style });
        self.sel.set(Sel::Arrow(id));
        if !self.tool_locked {
            self.tool = Tool::Select;
        }
    }

    // ---------- the canvas ----------

    pub fn canvas(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = resp.rect;
        self.canvas_rect = rect;
        if self.fit_pending && rect.is_positive() {
            self.fit_pending = false;
            self.zoom_to_fit();
        }

        // Pan with scroll, zoom with pinch or ⌘-scroll around the pointer.
        if resp.hovered() {
            let (scroll, zoom, hover) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.hover_pos()));
            if zoom != 1.0 {
                if let Some(p) = hover {
                    self.zoom_at(p, zoom);
                }
            } else {
                self.offset += scroll;
            }
        }

        if self.presenting() {
            self.present_canvas(ui, &resp, &painter, rect);
            return;
        }

        let view = self.view(rect);
        let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
        let world = pointer.map(|p| view.to_world(p));
        self.hover_world = resp.hover_pos().map(|p| view.to_world(p));
        let typing = self.editing.is_some() || ui.ctx().egui_wants_keyboard_input();
        let space = !typing && ui.input(|i| i.key_down(Key::Space));
        let shift = ui.input(|i| i.modifiers.shift);

        if resp.dragged_by(PointerButton::Middle) {
            self.offset += resp.drag_delta();
        }

        // Drop from the library.
        if let Some(item) = resp.dnd_release_payload::<LibItem>()
            && let Some(w) = world
        {
            self.place_library_item(&item, w);
            self.tool = Tool::Select;
        }

        if resp.drag_started_by(PointerButton::Primary) {
            self.commit_edit();
            let press = ui.input(|i| i.pointer.press_origin()).or(pointer).unwrap_or(rect.center());
            let start = view.to_world(press);
            self.drag = if self.tool == Tool::Hand || space {
                Drag::Pan
            } else {
                match self.tool {
                    Tool::Select => self.begin_select_drag(&view, press, start, shift),
                    Tool::Rect | Tool::Diamond | Tool::Ellipse => Drag::Create { start },
                    Tool::Arrow => Drag::Arrow {
                        from: self.hit_shape(start, true).map(End::Shape).unwrap_or(End::Point([start.x, start.y])),
                        start,
                    },
                    Tool::Text | Tool::Hand => Drag::None,
                }
            };
        }

        if resp.dragged_by(PointerButton::Primary) {
            let delta = resp.drag_delta();
            match &self.drag {
                Drag::Pan => self.offset += delta,
                Drag::Move { shapes, arrows } => {
                    let (s, a) = (shapes.clone(), arrows.clone());
                    self.translate(&s, &a, delta / self.zoom);
                }
                Drag::Resize { id } => {
                    if let (Some(s), Some(w)) = (self.doc.shape_mut(*id), world) {
                        let min = s.rect().min;
                        let mut max = pos2(w.x.max(min.x + 24.0), w.y.max(min.y + 24.0));
                        // Icons keep their proportions.
                        if s.kind == Kind::Icon {
                            let side = (max.x - min.x).max(max.y - min.y);
                            max = min + vec2(side, side);
                        }
                        s.set_rect(Rect::from_min_max(min, max));
                    }
                }
                _ => {}
            }
        }

        if resp.drag_stopped_by(PointerButton::Primary) {
            let drag = std::mem::replace(&mut self.drag, Drag::None);
            if let Some(end) = world {
                self.finish_drag(drag, end);
            }
        }

        if resp.double_clicked() {
            if let Some(w) = world {
                match self.hit(w) {
                    Some(sel) => self.start_edit(sel),
                    None => {
                        let id = self.add_shape(Kind::Text, Rect::from_min_size(w, vec2(40.0, 28.0)), "");
                        self.start_edit(Sel::Shape(id));
                    }
                }
            }
        } else if resp.clicked()
            && let Some(w) = world
        {
            self.commit_edit();
            match self.tool {
                Tool::Select => match self.hit(w) {
                    Some(s) if shift => self.sel.toggle(s),
                    Some(s) => self.sel.set(s),
                    None if !shift => self.sel.clear(),
                    None => {}
                },
                Tool::Rect | Tool::Diamond | Tool::Ellipse => {
                    self.create_at(Rect::from_center_size(w, Vec2::ZERO), true);
                }
                Tool::Text => {
                    let id = self.add_shape(Kind::Text, Rect::from_min_size(w, vec2(40.0, 28.0)), "");
                    if !self.tool_locked {
                        self.tool = Tool::Select;
                    }
                    self.start_edit(Sel::Shape(id));
                }
                Tool::Arrow | Tool::Hand => {}
            }
        }

        self.update_routes();
        self.set_cursor(ui, &view, pointer, world, space, &resp);
        self.paint(ui.ctx(), &painter, rect, &view, world);
        self.edit_overlay(ui, &view);
    }

    fn begin_select_drag(&mut self, view: &View, press: Pos2, start: Pos2, shift: bool) -> Drag {
        if let Some(id) = self.on_resize_handle(view, press) {
            self.checkpoint();
            return Drag::Resize { id };
        }
        if let Some((id, head)) = self.on_arrow_handle(view, press) {
            self.checkpoint();
            return Drag::ArrowEnd { id, head };
        }
        match self.hit(start) {
            Some(s) => {
                if shift {
                    self.sel.toggle(s);
                } else if !self.sel.contains(s) {
                    self.sel.set(s);
                }
                if !self.sel.contains(s) {
                    return Drag::None;
                }
                let shapes = self.moving_ids();
                // Only arrows with a loose end can move on their own.
                let arrows: Vec<Id> = self
                    .sel
                    .arrows
                    .iter()
                    .copied()
                    .filter(|id| self.doc.arrow(*id).is_some_and(|a| matches!(a.from, End::Point(_)) || matches!(a.to, End::Point(_))))
                    .collect();
                if shapes.is_empty() && arrows.is_empty() {
                    return Drag::None;
                }
                self.checkpoint();
                Drag::Move { shapes, arrows }
            }
            None => {
                if !shift {
                    self.sel.clear();
                }
                Drag::Marquee { start, additive: shift }
            }
        }
    }

    fn finish_drag(&mut self, drag: Drag, end: Pos2) {
        match drag {
            Drag::Create { start } => {
                let r = Rect::from_two_pos(start, end);
                if r.width() > 8.0 && r.height() > 8.0 {
                    self.create_at(r, false);
                } else {
                    self.create_at(Rect::from_center_size(start, Vec2::ZERO), true);
                }
            }
            Drag::Arrow { from, start } => {
                let to = match self.hit_shape(end, true) {
                    Some(id) if from != End::Shape(id) => End::Shape(id),
                    _ => End::Point([end.x, end.y]),
                };
                if start.distance(end) > 10.0 || matches!(to, End::Shape(_)) {
                    self.new_arrow(from, to);
                }
            }
            Drag::Marquee { start, additive } => {
                let r = Rect::from_two_pos(start, end);
                if !additive {
                    self.sel.clear();
                }
                for s in &self.doc.shapes {
                    if r.contains_rect(s.hit_rect()) {
                        self.sel.add(Sel::Shape(s.id));
                    }
                }
                for (id, pts) in &self.routes {
                    if pts.iter().all(|p| r.contains(*p)) {
                        self.sel.add(Sel::Arrow(*id));
                    }
                }
            }
            Drag::ArrowEnd { id, head } => {
                let other = self.doc.arrow(id).map(|a| if head { a.from } else { a.to });
                let target = match self.hit_shape(end, true) {
                    Some(s) if other != Some(End::Shape(s)) => End::Shape(s),
                    _ => End::Point([end.x, end.y]),
                };
                if let Some(a) = self.doc.arrow_mut(id) {
                    if head {
                        a.to = target;
                    } else {
                        a.from = target;
                    }
                }
            }
            _ => {}
        }
    }

    pub fn view(&self, rect: Rect) -> View {
        View { origin: rect.min, offset: self.offset, zoom: self.zoom }
    }

    fn set_cursor(&self, ui: &egui::Ui, view: &View, pointer: Option<Pos2>, world: Option<Pos2>, space: bool, resp: &egui::Response) {
        if !resp.hovered() && !resp.dragged() {
            return;
        }
        let (Some(p), Some(w)) = (pointer, world) else { return };
        let icon = match (&self.drag, self.tool) {
            (Drag::Pan, _) | (Drag::Move { .. }, _) => CursorIcon::Grabbing,
            (Drag::Resize { .. }, _) => CursorIcon::ResizeNwSe,
            (Drag::ArrowEnd { .. }, _) => CursorIcon::Crosshair,
            (_, Tool::Hand) => CursorIcon::Grab,
            _ if space => CursorIcon::Grab,
            (_, Tool::Select) => {
                if self.on_resize_handle(view, p).is_some() {
                    CursorIcon::ResizeNwSe
                } else if self.on_arrow_handle(view, p).is_some() {
                    CursorIcon::PointingHand
                } else if self.hit(w).is_some() {
                    CursorIcon::Move
                } else {
                    CursorIcon::Default
                }
            }
            (_, Tool::Text) => CursorIcon::Text,
            _ => CursorIcon::Crosshair,
        };
        ui.ctx().set_cursor_icon(icon);
    }

    pub fn paint(&mut self, ctx: &egui::Context, p: &egui::Painter, rect: Rect, view: &View, world: Option<Pos2>) {
        let p = p.with_clip_rect(rect);
        render::draw_grid(&p, rect, view);

        // Text shapes take the size of their text so they can be hit and selected.
        for s in self.doc.shapes.iter_mut().filter(|s| s.kind == Kind::Text) {
            let text = if s.label.is_empty() { " ".to_owned() } else { s.label.clone() };
            let g = p.layout_no_wrap(text, FontId::proportional(s.style.font_size), INK);
            s.size = [g.size().x + 8.0, g.size().y + 4.0];
        }

        // Icon images.
        let mut tex: HashMap<Id, TextureId> = HashMap::new();
        for s in self.doc.shapes.iter().filter(|s| s.kind == Kind::Icon) {
            if let Some(key) = &s.icon
                && let Some(data) = self.doc.assets.get(key)
                && let Some(t) = self.icons.texture_for_asset(ctx, key, data)
            {
                tex.insert(s.id, t);
            }
        }

        let editing_shape = match self.editing {
            Some(Sel::Shape(id)) => Some(id),
            _ => None,
        };
        let order = self.doc.paint_order();
        let (groups, nodes): (Vec<&Shape>, Vec<&Shape>) = order.into_iter().partition(|s| s.kind.is_container());
        for s in groups {
            render::draw_shape(&p, view, s, editing_shape != Some(s.id), tex.get(&s.id).copied());
        }
        for a in &self.doc.arrows {
            if let Some(pts) = self.routes.get(&a.id) {
                let selected = self.sel.arrows.contains(&a.id);
                render::draw_arrow(&p, view, a, pts, self.labels.get(&a.id).copied(), selected, self.editing != Some(Sel::Arrow(a.id)));
            }
        }
        for s in nodes {
            render::draw_shape(&p, view, s, editing_shape != Some(s.id), tex.get(&s.id).copied());
        }

        self.paint_selection(&p, view);
        self.paint_previews(&p, view, world);
    }

    fn paint_selection(&self, p: &egui::Painter, view: &View) {
        let single = self.sel.single();
        for &id in &self.sel.shapes {
            if let Some(s) = self.doc.shape(id) {
                let handle = single == Some(Sel::Shape(id)) && s.kind != Kind::Text;
                render::draw_selection(p, view.rect(s.hit_rect()), handle && s.hit_rect() == s.rect());
                if handle && s.hit_rect() != s.rect() {
                    let h = Rect::from_center_size(view.rect(s.rect()).expand(5.0).max, vec2(HANDLE, HANDLE));
                    p.rect(h, 2.0, Color32::WHITE, Stroke::new(1.5, SELECT), StrokeKind::Middle);
                }
            }
        }
        if self.sel.len() > 1 {
            let b = self.doc.bounds_of(&self.sel.shapes);
            if b.is_positive() {
                let r = view.rect(b).expand(10.0);
                let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
                p.extend(egui::epaint::Shape::dashed_line(&pts, Stroke::new(1.0, SELECT), 5.0, 4.0));
            }
        }
        if let Some(Sel::Arrow(id)) = single
            && let Some(pts) = self.routes.get(&id)
            && let (Some(a), Some(b)) = (pts.first(), pts.last())
        {
            render::draw_handle(p, view.to_screen(*a));
            render::draw_handle(p, view.to_screen(*b));
        }
    }

    fn outline_shape(&self, p: &egui::Painter, view: &View, id: Id) {
        if let Some(s) = self.doc.shape(id) {
            p.rect_stroke(view.rect(s.hit_rect()).expand(6.0), 6.0, Stroke::new(2.0, SELECT.gamma_multiply(0.6)), StrokeKind::Middle);
        }
    }

    /// Path of a not-yet-created arrow, routed like a real one.
    fn preview_route(&self, from: End, to: End) -> Option<Vec<Pos2>> {
        let tmp = Arrow { id: 0, from, to, label: String::new(), route: self.new_route, style: Style::for_arrow() };
        routing::route(&self.doc, &tmp)
    }

    fn paint_previews(&self, p: &egui::Painter, view: &View, world: Option<Pos2>) {
        match (&self.drag, world) {
            (Drag::Create { start }, Some(w)) => {
                let r = view.rect(Rect::from_two_pos(*start, w));
                p.rect_stroke(r, 4.0, Stroke::new(1.0, SELECT), StrokeKind::Middle);
            }
            (Drag::Marquee { start, .. }, Some(w)) => {
                let r = view.rect(Rect::from_two_pos(*start, w));
                p.rect(r, 2.0, SELECT.gamma_multiply(0.08), Stroke::new(1.0, SELECT), StrokeKind::Middle);
            }
            (Drag::Arrow { from, .. }, Some(w)) => {
                let target = self.hit_shape(w, true).filter(|id| End::Shape(*id) != *from);
                if let Some(id) = target {
                    self.outline_shape(p, view, id);
                }
                if let End::Shape(id) = from {
                    self.outline_shape(p, view, *id);
                }
                let to = target.map(End::Shape).unwrap_or(End::Point([w.x, w.y]));
                if let Some(pts) = self.preview_route(*from, to) {
                    let screen: Vec<Pos2> = pts.iter().map(|q| view.to_screen(*q)).collect();
                    render::draw_arrow_path(p, &screen, view.zoom, SELECT, &self.new_style);
                }
            }
            (Drag::ArrowEnd { id, head }, Some(w)) => {
                let Some(a) = self.doc.arrow(*id) else { return };
                let fixed = if *head { a.from } else { a.to };
                let target = self.hit_shape(w, true).filter(|s| End::Shape(*s) != fixed);
                if let Some(t) = target {
                    self.outline_shape(p, view, t);
                }
                let moving = target.map(End::Shape).unwrap_or(End::Point([w.x, w.y]));
                let (from, to) = if *head { (fixed, moving) } else { (moving, fixed) };
                let tmp = Arrow { from, to, ..a.clone() };
                if let Some(pts) = routing::route(&self.doc, &tmp) {
                    let screen: Vec<Pos2> = pts.iter().map(|q| view.to_screen(*q)).collect();
                    render::draw_arrow_path(p, &screen, view.zoom, SELECT, &a.style);
                }
            }
            (Drag::None, Some(w)) if self.tool == Tool::Arrow => {
                if let Some(id) = self.hit_shape(w, true) {
                    self.outline_shape(p, view, id);
                }
            }
            _ => {}
        }
    }

    /// The text box shown over a shape or arrow while its label is edited.
    fn edit_overlay(&mut self, ui: &mut egui::Ui, view: &View) {
        let Some(sel) = self.editing else { return };
        let z = self.zoom;
        let (r, size, align) = match sel {
            Sel::Shape(id) => {
                let Some(s) = self.doc.shape(id) else {
                    self.editing = None;
                    return;
                };
                let sr = view.rect(s.rect());
                let fs = s.style.font_size * z;
                match s.kind {
                    Kind::Text => (
                        Rect::from_min_size(sr.min, vec2(sr.width().max(260.0 * z), sr.height().max(fs * 1.5) + fs * 2.0)),
                        fs,
                        egui::Align2::LEFT_TOP,
                    ),
                    Kind::Component(c) if c.is_container() => (
                        Rect::from_min_size(sr.min + vec2(38.0, 8.0) * z, vec2(sr.width() - 48.0 * z, fs * 2.0)),
                        fs,
                        egui::Align2::LEFT_TOP,
                    ),
                    Kind::Icon | Kind::Component(crate::components::Component::User) => (
                        Rect::from_center_size(pos2(sr.center().x, sr.bottom() + fs), vec2((sr.width() * 2.2).max(160.0 * z), fs * 2.0)),
                        fs,
                        egui::Align2::CENTER_CENTER,
                    ),
                    _ => (sr.shrink(6.0 * z), fs, egui::Align2::CENTER_CENTER),
                }
            }
            Sel::Arrow(id) => {
                let (Some(a), Some(pts)) = (self.doc.arrow(id), self.routes.get(&id)) else {
                    self.editing = None;
                    return;
                };
                let mid = view.to_screen(self.labels.get(&id).copied().unwrap_or_else(|| crate::model::label_point(pts)));
                (Rect::from_center_size(mid, vec2(200.0 * z, a.style.font_size * 2.2 * z)), a.style.font_size * z, egui::Align2::CENTER_CENTER)
            }
        };
        ui.painter().rect(r, 4.0, Color32::from_white_alpha(240), Stroke::new(1.0, SELECT), StrokeKind::Outside);
        let te = egui::TextEdit::multiline(&mut self.edit_buf)
            .font(FontId::proportional(size.max(8.0)))
            .text_color(INK)
            .frame(egui::Frame::NONE)
            .align(align)
            .desired_width(r.width());
        let resp = ui.put(r, te);
        if self.edit_focus {
            resp.request_focus();
            self.edit_focus = false;
        } else if resp.lost_focus() || !resp.has_focus() {
            self.commit_edit();
        }
    }
}
