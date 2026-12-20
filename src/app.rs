//! Application state, history, editing operations, files and shortcuts.
//! The canvas lives in `canvas.rs` and the floating panels in `ui.rs`.

use crate::icons::IconLibrary;
use crate::model::{Document, End, Id, Kind, Shape, Style};
use crate::{export, routing, sample, svg};
use eframe::egui::{self, Event, Key, KeyboardShortcut, Modifiers, Pos2, Rect, Vec2, vec2};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

const MAX_UNDO: usize = 200;
const CLIP_PREFIX: &str = "rustydraw-clip:";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Hand,
    Select,
    Rect,
    Diamond,
    Ellipse,
    Arrow,
    Text,
}

impl Tool {
    pub fn draws(self) -> bool {
        !matches!(self, Tool::Hand | Tool::Select)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sel {
    Shape(Id),
    Arrow(Id),
}

/// What is selected: any number of shapes and arrows.
#[derive(Clone, Default, Debug)]
pub struct Selection {
    pub shapes: Vec<Id>,
    pub arrows: Vec<Id>,
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty() && self.arrows.is_empty()
    }
    pub fn len(&self) -> usize {
        self.shapes.len() + self.arrows.len()
    }
    pub fn clear(&mut self) {
        self.shapes.clear();
        self.arrows.clear();
    }
    pub fn contains(&self, s: Sel) -> bool {
        match s {
            Sel::Shape(id) => self.shapes.contains(&id),
            Sel::Arrow(id) => self.arrows.contains(&id),
        }
    }
    pub fn set(&mut self, s: Sel) {
        self.clear();
        self.add(s);
    }
    pub fn add(&mut self, s: Sel) {
        if !self.contains(s) {
            match s {
                Sel::Shape(id) => self.shapes.push(id),
                Sel::Arrow(id) => self.arrows.push(id),
            }
        }
    }
    pub fn toggle(&mut self, s: Sel) {
        if self.contains(s) {
            match s {
                Sel::Shape(id) => self.shapes.retain(|x| *x != id),
                Sel::Arrow(id) => self.arrows.retain(|x| *x != id),
            }
        } else {
            self.add(s);
        }
    }
    /// The single selected item, if exactly one is selected.
    pub fn single(&self) -> Option<Sel> {
        match (self.shapes.as_slice(), self.arrows.as_slice()) {
            ([id], []) => Some(Sel::Shape(*id)),
            ([], [id]) => Some(Sel::Arrow(*id)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    CenterX,
    Right,
    Top,
    CenterY,
    Bottom,
}

pub struct RustyDraw {
    pub doc: Document,
    pub undo: Vec<Document>,
    pub redo: Vec<Document>,
    pub tool: Tool,
    pub tool_locked: bool,
    pub sel: Selection,
    pub offset: Vec2,
    pub zoom: f32,
    pub(crate) drag: crate::canvas::Drag,
    pub editing: Option<Sel>,
    pub edit_buf: String,
    pub edit_before: Option<Document>,
    pub edit_focus: bool,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    title: String,
    pub canvas_rect: Rect,
    pub fit_pending: bool,
    pub toast: Option<(String, f64)>,
    pub last_prop_edit: f64,
    /// Arrow paths in world coordinates, recomputed when the geometry changes.
    pub routes: HashMap<Id, Vec<Pos2>>,
    /// Where each arrow's label sits.
    pub labels: HashMap<Id, Pos2>,
    routes_key: u64,
    labels_key: u64,
    /// Style given to new shapes; follows the last style the user picked.
    pub new_style: Style,
    pub new_route: crate::model::Route,
    pub icons: IconLibrary,
    pub show_library: bool,
    pub library_query: String,
    /// Library category shown: None for everything, else "Basic" or a pack name.
    pub library_tab: Option<String>,
    pub focus_search: bool,
    pub downloads: crate::packs::Downloads,
    pub hover_world: Option<Pos2>,
    /// Presentation mode, when on.
    pub present: Option<crate::present::Presentation>,
}

impl RustyDraw {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Light);
        let mut app = Self {
            doc: sample::rag_architecture(),
            undo: Vec::new(),
            redo: Vec::new(),
            tool: Tool::Select,
            tool_locked: false,
            sel: Selection::default(),
            offset: Vec2::ZERO,
            zoom: 1.0,
            drag: crate::canvas::Drag::None,
            editing: None,
            edit_buf: String::new(),
            edit_before: None,
            edit_focus: false,
            path: None,
            dirty: false,
            title: String::new(),
            canvas_rect: Rect::NOTHING,
            fit_pending: true,
            toast: None,
            last_prop_edit: 0.0,
            routes: HashMap::new(),
            labels: HashMap::new(),
            routes_key: 0,
            labels_key: 0,
            new_style: Style::default(),
            new_route: crate::model::Route::Elbow,
            icons: IconLibrary::load(),
            show_library: true,
            library_query: String::new(),
            library_tab: None,
            focus_search: false,
            downloads: Default::default(),
            hover_world: None,
            present: None,
        };
        app.update_routes();
        app
    }

    pub fn notify(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        self.toast = Some((msg.into(), ctx.input(|i| i.time)));
    }

    // ---------- history ----------

    /// Saves the current document so the next change can be undone.
    pub fn checkpoint(&mut self) {
        self.undo.push(self.doc.clone());
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.doc, prev));
            self.after_history();
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.doc, next));
            self.after_history();
        }
    }

    fn after_history(&mut self) {
        self.editing = None;
        self.dirty = true;
        let doc = &self.doc;
        self.sel.shapes.retain(|id| doc.shape(*id).is_some());
        self.sel.arrows.retain(|id| doc.arrow(*id).is_some());
    }

    // ---------- routes ----------

    /// Recomputes arrow paths when any shape or arrow moved or changed.
    pub fn update_routes(&mut self) {
        if self.doc.arrows.is_empty() {
            self.routes.clear();
            self.labels.clear();
            return;
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut label_hash = std::collections::hash_map::DefaultHasher::new();
        for s in &self.doc.shapes {
            s.id.hash(&mut h);
            for v in [s.pos[0], s.pos[1], s.size[0], s.size[1], s.hit_rect().max.y] {
                v.to_bits().hash(&mut h);
            }
            s.kind.hash(&mut h);
        }
        for a in &self.doc.arrows {
            a.id.hash(&mut h);
            for end in [a.from, a.to] {
                std::mem::discriminant(&end).hash(&mut h);
                match end {
                    End::Shape(id) => id.hash(&mut h),
                    End::Point(point) => point.map(f32::to_bits).hash(&mut h),
                }
            }
            std::mem::discriminant(&a.route).hash(&mut h);
            if !a.label.is_empty() {
                a.id.hash(&mut label_hash);
                a.label.hash(&mut label_hash);
                a.style.font_size.to_bits().hash(&mut label_hash);
            }
        }
        let key = h.finish();
        let labels_key = label_hash.finish();
        let reroute = key != self.routes_key || self.routes.len() != self.doc.arrows.len();
        if reroute {
            self.routes_key = key;
            self.routes = routing::route_all(&self.doc);
        }
        if reroute || labels_key != self.labels_key {
            self.labels_key = labels_key;
            self.labels = routing::label_positions(&self.doc, &self.routes);
        }
    }

    // ---------- editing operations ----------

    pub fn auto_layout(&mut self, ctx: &egui::Context, vertical: bool) {
        if self.doc.arrows.iter().any(|arrow| !matches!((arrow.from, arrow.to), (End::Shape(_), End::Shape(_)))) {
            self.notify(ctx, "Auto layout requires attached arrows");
            return;
        }
        let parents = crate::layout::containers(&self.doc);
        let mut arranged = self.doc.clone();
        if let Err(error) = crate::layout::grouped(&mut arranged, &parents, vertical) {
            self.notify(ctx, error);
            return;
        }
        self.checkpoint();
        self.doc = arranged;
        self.fit_pending = true;
    }

    pub fn add_shape(&mut self, kind: Kind, rect: Rect, label: &str) -> Id {
        self.checkpoint();
        let id = self.doc.alloc_id();
        let mut s = Shape::new(id, kind, rect, label);
        // Plain shapes take the last style picked; components keep their own look.
        if kind.uses_colors() && !matches!(kind, Kind::Component(_)) {
            s.style = Style { font_size: s.style.font_size, ..self.new_style };
        }
        self.doc.shapes.push(s);
        self.sel.set(Sel::Shape(id));
        id
    }

    pub fn delete_selected(&mut self) {
        if self.sel.is_empty() {
            return;
        }
        self.checkpoint();
        for id in self.sel.shapes.drain(..).chain(self.sel.arrows.drain(..)) {
            self.doc.remove(id);
        }
        self.doc.prune_assets();
    }

    pub fn duplicate_selected(&mut self) {
        if self.sel.is_empty() {
            return;
        }
        let sub = self.doc.subset(&self.sel.shapes, &self.sel.arrows);
        self.checkpoint();
        let (s, a) = self.doc.paste(&sub, vec2(24.0, 24.0));
        self.sel = Selection { shapes: s, arrows: a };
    }

    pub fn select_all(&mut self) {
        self.sel.shapes = self.doc.shapes.iter().map(|s| s.id).collect();
        self.sel.arrows = self.doc.arrows.iter().map(|a| a.id).collect();
    }

    /// Moves the selected shapes, and loose ends of selected arrows.
    pub fn nudge(&mut self, d: Vec2) {
        if self.sel.is_empty() {
            return;
        }
        self.checkpoint();
        let ids = self.moving_ids();
        self.translate(&ids, &self.sel.arrows.clone(), d);
    }

    /// The selected shapes plus whatever sits inside selected groups.
    pub fn moving_ids(&self) -> Vec<Id> {
        let mut ids: Vec<Id> = Vec::new();
        for &id in &self.sel.shapes {
            for c in self.with_children(id) {
                if !ids.contains(&c) {
                    ids.push(c);
                }
            }
        }
        ids
    }

    pub fn translate(&mut self, shapes: &[Id], arrows: &[Id], d: Vec2) {
        for s in self.doc.shapes.iter_mut().filter(|s| shapes.contains(&s.id)) {
            s.translate(d);
        }
        for a in self.doc.arrows.iter_mut().filter(|a| arrows.contains(&a.id)) {
            for e in [&mut a.from, &mut a.to] {
                if let End::Point(p) = e {
                    p[0] += d.x;
                    p[1] += d.y;
                }
            }
        }
    }

    /// A group and every shape lying fully inside it.
    pub fn with_children(&self, id: Id) -> Vec<Id> {
        let mut ids = vec![id];
        if let Some(s) = self.doc.shape(id)
            && s.kind.is_container()
        {
            let r = s.rect();
            ids.extend(self.doc.shapes.iter().filter(|o| o.id != id && r.contains_rect(o.rect())).map(|o| o.id));
        }
        ids
    }

    pub fn align(&mut self, how: Align) {
        let ids = self.sel.shapes.clone();
        if ids.len() < 2 {
            return;
        }
        let b = self.doc.shapes.iter().filter(|s| ids.contains(&s.id)).fold(Rect::NOTHING, |b, s| b.union(s.rect()));
        self.checkpoint();
        for id in ids {
            let r = self.doc.shape(id).map(|s| s.rect()).unwrap_or(Rect::NOTHING);
            let d = match how {
                Align::Left => vec2(b.left() - r.left(), 0.0),
                Align::CenterX => vec2(b.center().x - r.center().x, 0.0),
                Align::Right => vec2(b.right() - r.right(), 0.0),
                Align::Top => vec2(0.0, b.top() - r.top()),
                Align::CenterY => vec2(0.0, b.center().y - r.center().y),
                Align::Bottom => vec2(0.0, b.bottom() - r.bottom()),
            };
            let moving = self.with_children(id);
            self.translate(&moving, &[], d);
        }
    }

    /// Spreads the selected shapes so the gaps between them are equal.
    pub fn distribute(&mut self, horizontal: bool) {
        let mut items: Vec<(Id, Rect)> =
            self.doc.shapes.iter().filter(|s| self.sel.shapes.contains(&s.id)).map(|s| (s.id, s.rect())).collect();
        if items.len() < 3 {
            return;
        }
        let key = |r: &Rect| if horizontal { r.left() } else { r.top() };
        items.sort_by(|a, b| key(&a.1).total_cmp(&key(&b.1)));
        let span = |r: &Rect| if horizontal { r.width() } else { r.height() };
        let first = items.first().unwrap().1;
        let last = items.last().unwrap().1;
        let total = if horizontal { last.right() - first.left() } else { last.bottom() - first.top() };
        let gap = (total - items.iter().map(|(_, r)| span(r)).sum::<f32>()) / (items.len() - 1) as f32;
        self.checkpoint();
        let mut cursor = key(&first);
        for (id, r) in items {
            let d = cursor - key(&r);
            let moving = self.with_children(id);
            self.translate(&moving, &[], if horizontal { vec2(d, 0.0) } else { vec2(0.0, d) });
            cursor += span(&r) + gap;
        }
    }

    /// Moves the selected shapes in the stacking order: `to_end` moves them all the way.
    pub fn reorder(&mut self, forward: bool, to_end: bool) {
        if self.sel.shapes.is_empty() {
            return;
        }
        self.checkpoint();
        let sel = self.sel.shapes.clone();
        let shapes = &mut self.doc.shapes;
        if to_end {
            let (mut picked, rest): (Vec<Shape>, Vec<Shape>) = shapes.drain(..).partition(|s| sel.contains(&s.id));
            *shapes = if forward {
                let mut v = rest;
                v.append(&mut picked);
                v
            } else {
                picked.extend(rest);
                picked
            };
        } else if forward {
            for i in (0..shapes.len().saturating_sub(1)).rev() {
                if sel.contains(&shapes[i].id) && !sel.contains(&shapes[i + 1].id) {
                    shapes.swap(i, i + 1);
                }
            }
        } else {
            for i in 1..shapes.len() {
                if sel.contains(&shapes[i].id) && !sel.contains(&shapes[i - 1].id) {
                    shapes.swap(i, i - 1);
                }
            }
        }
    }

    /// Applies a style change to every selected shape and arrow, as one undo step.
    pub fn restyle(&mut self, f: impl Fn(&mut Style)) {
        f(&mut self.new_style);
        if self.sel.is_empty() {
            return;
        }
        self.checkpoint();
        let (shapes, arrows) = (self.sel.shapes.clone(), self.sel.arrows.clone());
        for s in self.doc.shapes.iter_mut().filter(|s| shapes.contains(&s.id)) {
            f(&mut s.style);
        }
        for a in self.doc.arrows.iter_mut().filter(|a| arrows.contains(&a.id)) {
            f(&mut a.style);
        }
    }

    /// Gives the selected built-in components their original look back.
    pub fn reset_component_styles(&mut self) {
        self.checkpoint();
        let ids = self.sel.shapes.clone();
        for s in self.doc.shapes.iter_mut().filter(|s| ids.contains(&s.id)) {
            if let Kind::Component(c) = s.kind {
                s.style = Style { font_size: s.style.font_size, ..Style::for_component(c) };
            }
        }
    }

    /// Restyles while a control is dragged: one undo step per burst of changes.
    pub fn restyle_live(&mut self, now: f64, f: impl Fn(&mut Style)) {
        if now - self.last_prop_edit > 1.0 {
            self.restyle(f);
        } else {
            f(&mut self.new_style);
            let (shapes, arrows) = (self.sel.shapes.clone(), self.sel.arrows.clone());
            for s in self.doc.shapes.iter_mut().filter(|s| shapes.contains(&s.id)) {
                f(&mut s.style);
            }
            for a in self.doc.arrows.iter_mut().filter(|a| arrows.contains(&a.id)) {
                f(&mut a.style);
            }
            self.dirty |= !self.sel.is_empty();
        }
        self.last_prop_edit = now;
    }

    pub fn set_route(&mut self, route: crate::model::Route) {
        self.new_route = route;
        if self.sel.arrows.is_empty() {
            return;
        }
        self.checkpoint();
        let ids = self.sel.arrows.clone();
        for a in self.doc.arrows.iter_mut().filter(|a| ids.contains(&a.id)) {
            a.route = route;
        }
    }

    pub fn start_edit(&mut self, sel: Sel) {
        let label = match sel {
            Sel::Shape(id) => self.doc.shape(id).map(|s| s.label.clone()),
            Sel::Arrow(id) => self.doc.arrow(id).map(|a| a.label.clone()),
        };
        if let Some(label) = label {
            self.edit_before = Some(self.doc.clone());
            self.edit_buf = label;
            self.editing = Some(sel);
            self.edit_focus = true;
            self.sel.set(sel);
        }
    }

    pub fn commit_edit(&mut self) {
        let Some(sel) = self.editing.take() else { return };
        let text = std::mem::take(&mut self.edit_buf);
        let before = self.edit_before.take();
        let mut changed = false;
        match sel {
            Sel::Shape(id) => {
                let is_text = self.doc.shape(id).is_some_and(|s| s.kind == Kind::Text);
                if is_text && text.trim().is_empty() {
                    self.doc.remove(id);
                    self.sel.clear();
                    changed = true;
                } else if let Some(s) = self.doc.shape_mut(id)
                    && s.label != text
                {
                    s.label = text;
                    changed = true;
                }
            }
            Sel::Arrow(id) => {
                if let Some(a) = self.doc.arrow_mut(id)
                    && a.label != text
                {
                    a.label = text;
                    changed = true;
                }
            }
        }
        if changed && let Some(before) = before {
            self.undo.push(before);
            self.redo.clear();
            self.dirty = true;
        }
    }

    // ---------- clipboard ----------

    fn copy(&mut self, ctx: &egui::Context, cut: bool) {
        if self.sel.is_empty() {
            return;
        }
        let sub = self.doc.subset(&self.sel.shapes, &self.sel.arrows);
        if let Ok(json) = serde_json::to_string(&sub) {
            ctx.copy_text(format!("{CLIP_PREFIX}{json}"));
            let n = self.sel.len();
            if cut {
                self.delete_selected();
            }
            self.notify(ctx, format!("{} {n} item{}", if cut { "Cut" } else { "Copied" }, if n == 1 { "" } else { "s" }));
        }
    }

    fn paste(&mut self, ctx: &egui::Context, text: &str) {
        if let Some(json) = text.strip_prefix(CLIP_PREFIX) {
            let Ok(mut sub) = serde_json::from_str::<Document>(json) else { return };
            sub.upgrade();
            let b = sub.shapes.iter().fold(Rect::NOTHING, |b, s| b.union(s.rect()));
            let offset = match (self.hover_world, b.is_positive()) {
                (Some(p), true) => p - b.center(),
                _ => vec2(24.0, 24.0),
            };
            self.checkpoint();
            let (s, a) = self.doc.paste(&sub, offset);
            self.sel = Selection { shapes: s, arrows: a };
        } else if !text.trim().is_empty() {
            // Plain text becomes a text element.
            let at = self.hover_world.unwrap_or_else(|| self.view_center());
            let id = self.add_shape(Kind::Text, Rect::from_min_size(at, vec2(40.0, 28.0)), text.trim());
            self.sel.set(Sel::Shape(id));
        }
        let _ = ctx;
    }

    /// The selection (or the whole document when nothing is selected) for image export.
    fn export_doc(&self) -> Document {
        if self.sel.is_empty() {
            self.doc.clone()
        } else {
            self.doc.subset(&self.sel.shapes, &self.sel.arrows)
        }
    }

    pub fn copy_png(&mut self, ctx: &egui::Context) {
        let doc = self.export_doc();
        let routes = routing::route_all(&doc);
        let what = if self.sel.is_empty() { "diagram" } else { "selection" };
        let msg = match export::copy_png(&doc, &routes) {
            Ok(()) => format!("Copied the {what} as an image"),
            Err(e) => format!("Could not copy image: {e}"),
        };
        self.notify(ctx, msg);
    }

    // ---------- files ----------

    pub fn new_doc(&mut self) {
        self.checkpoint();
        self.doc = Document::default();
        self.sel.clear();
        self.path = None;
        self.dirty = false;
        self.zoom = 1.0;
        self.offset = Vec2::ZERO;
    }

    pub fn load_example(&mut self, ctx: &egui::Context, ex: sample::Example) {
        self.checkpoint();
        self.doc = ex.build(&self.icons);
        self.sel.clear();
        self.path = None;
        self.fit_pending = true;
        if let Some(pack) = ex.pack()
            && !self.icons.has_pack(pack)
        {
            self.notify(ctx, format!("Using built-in shapes: download the {pack} icons in the library for the official ones"));
        }
    }

    pub fn import_architecture(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("Architecture", &["json"]).pick_file() else {
            return;
        };
        match std::fs::read_to_string(path).map_err(|error| error.to_string()).and_then(|input| crate::cli::build(&input)) {
            Ok(doc) => {
                self.checkpoint();
                self.doc = doc;
                self.sel.clear();
                self.editing = None;
                self.path = None;
                self.fit_pending = true;
            }
            Err(error) => self.notify(ctx, format!("Could not import: {error}")),
        }
    }

    pub fn open(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("RustyDraw", &["rdraw", "json"]).pick_file() else {
            return;
        };
        let loaded = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_json::from_str::<Document>(&s).map_err(|e| e.to_string()))
            .map(|mut d| {
                d.upgrade();
                d
            });
        match loaded {
            Ok(doc) => {
                self.checkpoint();
                self.doc = doc;
                self.sel.clear();
                self.path = Some(path);
                self.dirty = false;
                self.fit_pending = true;
            }
            Err(e) => self.notify(ctx, format!("Could not open: {e}")),
        }
    }

    pub fn save(&mut self, ctx: &egui::Context, save_as: bool) {
        let path = match (&self.path, save_as) {
            (Some(p), false) => p.clone(),
            _ => match rfd::FileDialog::new().add_filter("RustyDraw", &["rdraw"]).set_file_name("diagram.rdraw").save_file() {
                Some(p) => p,
                None => return,
            },
        };
        self.doc.prune_assets();
        let json = serde_json::to_string_pretty(&self.doc).expect("document serializes");
        match std::fs::write(&path, json) {
            Ok(()) => {
                self.notify(ctx, format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy()));
                self.path = Some(path);
                self.dirty = false;
            }
            Err(e) => self.notify(ctx, format!("Could not save: {e}")),
        }
    }

    fn export_name(&self, ext: &str) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_stem())
            .map(|s| format!("{}.{ext}", s.to_string_lossy()))
            .unwrap_or_else(|| format!("diagram.{ext}"))
    }

    pub fn export_svg(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("SVG", &["svg"]).set_file_name(self.export_name("svg")).save_file() else {
            return;
        };
        let doc = self.export_doc();
        let msg = match std::fs::write(&path, svg::export(&doc, &routing::route_all(&doc))) {
            Ok(()) => format!("Exported {}", path.file_name().unwrap_or_default().to_string_lossy()),
            Err(e) => format!("Could not export: {e}"),
        };
        self.notify(ctx, msg);
    }

    pub fn export_png(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name(self.export_name("png")).save_file() else {
            return;
        };
        let doc = self.export_doc();
        let msg = match export::save_png(&doc, &routing::route_all(&doc), &path) {
            Ok(()) => format!("Exported {}", path.file_name().unwrap_or_default().to_string_lossy()),
            Err(e) => format!("Could not export: {e}"),
        };
        self.notify(ctx, msg);
    }

    pub fn import_icons(&mut self, ctx: &egui::Context) {
        let Some(folder) = rfd::FileDialog::new().set_title("Choose an icon folder (e.g. the unzipped AWS Architecture Icons)").pick_folder() else {
            return;
        };
        let n = self.icons.import_folder(folder);
        self.show_library = true;
        self.notify(ctx, if n == 0 { "No new SVG or PNG icons found there".to_owned() } else { format!("Imported {n} icons") });
    }

    // ---------- library ----------

    /// Adds a library item right away: next to the selected shape, or in the middle
    /// of the visible canvas, moving down until it does not cover anything.
    pub fn insert_item(&mut self, item: &crate::ui::LibItem) {
        let size = match item {
            crate::ui::LibItem::Component(c) => vec2(c.default_size()[0], c.default_size()[1]),
            crate::ui::LibItem::Icon(_) => vec2(64.0, 64.0),
        };
        let anchor = match self.sel.single() {
            Some(Sel::Shape(id)) => self.doc.shape(id).filter(|s| !s.kind.is_container()).map(|s| {
                let r = s.hit_rect();
                Pos2::new(r.right() + 80.0 + size.x / 2.0, s.rect().center().y)
            }),
            _ => None,
        };
        let start = anchor.unwrap_or_else(|| self.visible_center());
        let free = |c: Pos2| {
            let r = Rect::from_center_size(c, size).expand(16.0);
            !self.doc.shapes.iter().any(|s| !s.kind.is_container() && s.hit_rect().intersects(r))
        };
        let mut at = start;
        for i in 0..40 {
            // Walk down, then fan out sideways.
            let c = start + vec2((i / 8) as f32 * (size.x + 40.0), (i % 8) as f32 * (size.y + 40.0));
            if free(c) {
                at = c;
                break;
            }
        }
        self.place_library_item(item, at);
        self.tool = Tool::Select;
    }

    /// Picks up packs that finished downloading.
    fn poll_downloads(&mut self, ctx: &egui::Context) {
        for (p, dir) in self.downloads.take_finished() {
            let n = self.icons.reimport_folder(dir);
            self.downloads.clear(p);
            self.library_tab = Some(p.name().to_owned());
            self.notify(ctx, format!("Added {n} {} icons", p.name()));
        }
    }

    // ---------- view ----------

    /// Middle of the part of the canvas not covered by the side panels, in world coordinates.
    pub fn visible_center(&self) -> Pos2 {
        let c = self.canvas_rect;
        if !c.is_positive() {
            return Pos2::ZERO;
        }
        let left = c.left() + if self.sel.is_empty() { 0.0 } else { 230.0 };
        let right = c.right() - if self.show_library { 330.0 } else { 0.0 };
        let screen = Pos2::new((left + right) / 2.0, c.center().y);
        ((screen - c.min - self.offset) / self.zoom).to_pos2()
    }

    pub fn view_center(&self) -> Pos2 {
        let c = self.canvas_rect;
        if !c.is_positive() {
            return Pos2::ZERO;
        }
        ((c.center() - c.min - self.offset) / self.zoom).to_pos2()
    }

    pub fn zoom_to_fit(&mut self) {
        let b = self.doc.shapes.iter().fold(Rect::NOTHING, |b, s| b.union(s.hit_rect()));
        let c = self.canvas_rect;
        if !b.is_positive() || !c.is_positive() {
            self.zoom = 1.0;
            self.offset = Vec2::ZERO;
            return;
        }
        let b = b.expand(80.0);
        // Leave room for the floating panels.
        let usable = c.shrink2(vec2(if self.show_library { 180.0 } else { 40.0 }, 60.0));
        self.zoom = (usable.width() / b.width()).min(usable.height() / b.height()).clamp(0.1, 2.0);
        let target = if self.show_library { c.center() - vec2(140.0, 0.0) } else { c.center() };
        self.offset = target - c.min - b.center().to_vec2() * self.zoom;
    }

    /// Zooms by `factor` around a screen point.
    pub fn zoom_at(&mut self, screen: Pos2, factor: f32) {
        let c = self.canvas_rect;
        let world = (screen - c.min - self.offset) / self.zoom;
        self.zoom = (self.zoom * factor).clamp(0.1, 5.0);
        self.offset = screen - c.min - world * self.zoom;
    }

    // ---------- shortcuts ----------

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let cmd = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
        let cmd_shift = |k| KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, k);
        let take = |s: KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(&s));

        // File shortcuts work even while typing.
        if take(cmd_shift(Key::S)) {
            self.commit_edit();
            self.save(ctx, true);
        }
        if take(cmd(Key::S)) {
            self.commit_edit();
            self.save(ctx, false);
        }
        if take(cmd(Key::O)) {
            self.open(ctx);
        }
        if take(cmd_shift(Key::E)) {
            self.export_svg(ctx);
        }
        if take(cmd(Key::E)) {
            self.export_png(ctx);
        }

        if take(cmd_shift(Key::P)) || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F5)) {
            self.start_presenting(ctx);
            return;
        }

        if self.editing.is_some() || ctx.egui_wants_keyboard_input() {
            return;
        }
        let png_copy = take(cmd_shift(Key::C));
        if png_copy {
            self.copy_png(ctx);
        }
        // Copy, cut and paste arrive as events.
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            match e {
                Event::Copy if !png_copy => self.copy(ctx, false),
                Event::Cut => self.copy(ctx, true),
                Event::Paste(text) => self.paste(ctx, &text),
                _ => {}
            }
        }
        if take(cmd_shift(Key::Z)) || take(cmd(Key::Y)) {
            self.redo();
        }
        if take(cmd(Key::Z)) {
            self.undo();
        }
        if take(cmd(Key::D)) {
            self.duplicate_selected();
        }
        if take(cmd(Key::A)) {
            self.select_all();
        }
        if take(cmd(Key::Num0)) || take(KeyboardShortcut::new(Modifiers::SHIFT, Key::Num1)) {
            self.zoom_to_fit();
        }
        if take(cmd(Key::N)) {
            self.new_doc();
        }
        if take(cmd_shift(Key::CloseBracket)) {
            self.reorder(true, true);
        }
        if take(cmd_shift(Key::OpenBracket)) {
            self.reorder(false, true);
        }
        if take(cmd(Key::CloseBracket)) {
            self.reorder(true, false);
        }
        if take(cmd(Key::OpenBracket)) {
            self.reorder(false, false);
        }
        let zoom_center = self.canvas_rect.center();
        if take(cmd(Key::Equals)) || take(cmd(Key::Plus)) {
            self.zoom_at(zoom_center, 1.2);
        }
        if take(cmd(Key::Minus)) {
            self.zoom_at(zoom_center, 1.0 / 1.2);
        }

        // Nudge with the arrow keys; Shift moves further.
        for (k, d) in [(Key::ArrowLeft, vec2(-1.0, 0.0)), (Key::ArrowRight, vec2(1.0, 0.0)), (Key::ArrowUp, vec2(0.0, -1.0)), (Key::ArrowDown, vec2(0.0, 1.0))] {
            if take(KeyboardShortcut::new(Modifiers::SHIFT, k)) {
                self.nudge(d * 10.0);
            } else if take(KeyboardShortcut::new(Modifiers::NONE, k)) {
                self.nudge(d);
            }
        }

        let plain = |k: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::NONE, k)));
        if plain(Key::Delete) || plain(Key::Backspace) {
            self.delete_selected();
        }
        if plain(Key::Escape) {
            self.tool = Tool::Select;
            self.sel.clear();
        }
        if plain(Key::Enter)
            && let Some(sel) = self.sel.single()
        {
            self.start_edit(sel);
        }
        if plain(Key::L) {
            self.show_library = !self.show_library;
        }
        if take(cmd(Key::K)) || plain(Key::Slash) {
            self.show_library = true;
            self.focus_search = true;
        }
        if plain(Key::Q) {
            self.tool_locked = !self.tool_locked;
        }
        for (keys, t) in [
            ([Key::H, Key::H], Tool::Hand),
            ([Key::V, Key::Num1], Tool::Select),
            ([Key::R, Key::Num2], Tool::Rect),
            ([Key::D, Key::Num3], Tool::Diamond),
            ([Key::O, Key::Num4], Tool::Ellipse),
            ([Key::A, Key::Num5], Tool::Arrow),
            ([Key::T, Key::Num6], Tool::Text),
        ] {
            if keys.iter().any(|k| plain(*k)) {
                self.tool = t;
            }
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".into());
        let title = format!("{}{} — RustyDraw", if self.dirty { "• " } else { "" }, name);
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

impl eframe::App for RustyDraw {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.icons.begin_frame();
        self.poll_downloads(&ctx);
        capture_on_f12(&ctx);
        if self.presenting() {
            self.present_shortcuts(&ctx);
        } else {
            self.shortcuts(&ctx);
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.canvas(ui));
        if self.presenting() {
            self.present_bar(&ctx);
        } else {
            self.floating_ui(&ctx);
        }
        self.update_title(&ctx);
    }
}

/// Developer aid for documentation screenshots: when `RUSTYDRAW_CAPTURE_DIR` is set,
/// writing a file named `shoot` in that folder (its text is the image name) saves the
/// window there as a PNG; F12 does the same with a time-stamped name.
fn capture_on_f12(ctx: &egui::Context) {
    let Ok(dir) = std::env::var("RUSTYDRAW_CAPTURE_DIR") else { return };
    let dir = std::path::PathBuf::from(dir);
    ctx.request_repaint_after(std::time::Duration::from_millis(300));
    let trigger = dir.join("shoot");
    let name = if let Ok(text) = std::fs::read_to_string(&trigger) {
        let _ = std::fs::remove_file(&trigger);
        let t = text.trim();
        if t.is_empty() { None } else { Some(t.to_owned()) }
    } else if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F12)) {
        None
    } else {
        return;
    };
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let path = dir.join(name.unwrap_or_else(|| format!("capture-{stamp}.png")));
    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
        use resvg::tiny_skia::{IntSize, Pixmap};
        let [w, h] = img.resolution();
        let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
        if let Some(pm) = IntSize::from_wh(w as u32, h as u32).and_then(|size| Pixmap::from_vec(bytes, size)) {
            let _ = pm.save_png(&path);
        }
    })));
}
