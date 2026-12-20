//! Presentation mode: full screen, no editing UI, a laser pointer and ink to draw on
//! top of the diagram. Ink lives only for the presentation and is never saved.

use crate::app::RustyDraw;
use eframe::egui::{self, Color32, CursorIcon, Key, KeyboardShortcut, Modifiers, PointerButton, Pos2, Rect, Response, Stroke, Vec2, epaint};
use std::collections::VecDeque;

/// How long the laser trail stays visible, in seconds.
const TRAIL: f64 = 0.6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PTool {
    Laser,
    Pen,
    Highlighter,
}

impl PTool {
    pub fn tip(self) -> &'static str {
        match self {
            PTool::Laser => "Laser pointer (1 or L)",
            PTool::Pen => "Pen (2 or P)",
            PTool::Highlighter => "Highlighter (3 or H)",
        }
    }
}

pub const INK_COLORS: [Color32; 5] = [
    Color32::from_rgb(0xe0, 0x31, 0x31),
    Color32::from_rgb(0xf5, 0x9f, 0x00),
    Color32::from_rgb(0x2f, 0x9e, 0x44),
    Color32::from_rgb(0x19, 0x71, 0xc2),
    Color32::from_rgb(0x1e, 0x1e, 0x1e),
];

/// A freehand stroke in world coordinates, so it stays on the diagram when panning.
pub struct Ink {
    pts: Vec<Pos2>,
    color: Color32,
    highlight: bool,
}

impl Ink {
    fn width(&self) -> f32 {
        if self.highlight { 18.0 } else { 3.5 }
    }
    fn paint_color(&self) -> Color32 {
        if self.highlight { self.color.gamma_multiply(0.35) } else { self.color }
    }
}

pub struct Presentation {
    pub tool: PTool,
    pub color: Color32,
    pub strokes: Vec<Ink>,
    current: Option<Ink>,
    /// Recent laser positions (world) with their time.
    trail: VecDeque<(Pos2, f64)>,
    last_size: Vec2,
    was_fullscreen: bool,
    show_library: bool,
    /// Last time the pointer moved, to fade the presenter bar.
    pub last_move: f64,
}

impl RustyDraw {
    pub fn presenting(&self) -> bool {
        self.present.is_some()
    }

    pub fn start_presenting(&mut self, ctx: &egui::Context) {
        if self.present.is_some() {
            return;
        }
        self.commit_edit();
        self.sel.clear();
        self.drag = crate::canvas::Drag::None;
        let was_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        self.present = Some(Presentation {
            tool: PTool::Laser,
            color: INK_COLORS[0],
            strokes: Vec::new(),
            current: None,
            trail: VecDeque::new(),
            last_size: Vec2::ZERO,
            was_fullscreen,
            show_library: self.show_library,
            last_move: ctx.input(|i| i.time),
        });
        self.show_library = false;
        if !was_fullscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
        self.notify(ctx, "Presenting · 1 laser · 2 pen · 3 highlighter · C clear · Esc to exit");
    }

    pub fn stop_presenting(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.present.take() {
            self.show_library = p.show_library;
            if !p.was_fullscreen {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
            self.fit_pending = true;
        }
    }

    pub fn clear_ink(&mut self) {
        if let Some(p) = &mut self.present {
            p.strokes.clear();
            p.current = None;
        }
    }

    pub fn undo_ink(&mut self) {
        if let Some(p) = &mut self.present {
            p.strokes.pop();
        }
    }

    /// Keys while presenting; editing shortcuts are off.
    pub fn present_shortcuts(&mut self, ctx: &egui::Context) {
        let plain = |k| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if plain(Key::Escape) {
            self.stop_presenting(ctx);
            return;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Z))) {
            self.undo_ink();
        }
        if plain(Key::C) || plain(Key::Backspace) || plain(Key::Delete) {
            self.clear_ink();
        }
        if plain(Key::F) || ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Num1)) {
            self.zoom_to_fit();
        }
        let Some(p) = &mut self.present else { return };
        for (keys, tool) in [([Key::Num1, Key::L], PTool::Laser), ([Key::Num2, Key::P], PTool::Pen), ([Key::Num3, Key::H], PTool::Highlighter)] {
            if keys.into_iter().any(plain) {
                p.tool = tool;
            }
        }
    }

    /// The canvas while presenting: pan and zoom, draw ink, point with the laser.
    pub fn present_canvas(&mut self, ui: &mut egui::Ui, resp: &Response, painter: &egui::Painter, rect: Rect) {
        let ctx = ui.ctx().clone();
        let now = ui.input(|i| i.time);

        // Fit again when the window changes size, e.g. once full screen kicks in.
        if let Some(p) = &mut self.present
            && p.last_size != rect.size()
        {
            p.last_size = rect.size();
            self.zoom_to_fit();
        }
        let view = self.view(rect);
        let zoom = self.zoom;
        let hover = resp.hover_pos();
        let space = ui.input(|i| i.key_down(Key::Space));

        if resp.dragged_by(PointerButton::Middle) || (space && resp.dragged_by(PointerButton::Primary)) {
            self.offset += resp.drag_delta();
        }
        let Some(p) = &mut self.present else { return };
        if ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
            p.last_move = now;
        }

        // Ink.
        let drawing = matches!(p.tool, PTool::Pen | PTool::Highlighter) && !space;
        if drawing && resp.drag_started_by(PointerButton::Primary) {
            let start = ui.input(|i| i.pointer.press_origin()).or(hover).unwrap_or(rect.center());
            p.current = Some(Ink { pts: vec![view.to_world(start)], color: p.color, highlight: p.tool == PTool::Highlighter });
        }
        if let (Some(ink), Some(pos)) = (&mut p.current, resp.interact_pointer_pos()) {
            let w = view.to_world(pos);
            if ink.pts.last().is_none_or(|last| (*last - w).length() * zoom > 1.5) {
                ink.pts.push(w);
            }
        }
        if resp.drag_stopped_by(PointerButton::Primary)
            && let Some(ink) = p.current.take()
        {
            p.strokes.push(ink);
        }
        // A click with the pen leaves a dot.
        if drawing
            && resp.clicked()
            && let Some(pos) = hover
        {
            let w = view.to_world(pos);
            p.strokes.push(Ink { pts: vec![w, w], color: p.color, highlight: p.tool == PTool::Highlighter });
        }

        // Laser trail.
        if p.tool == PTool::Laser
            && let Some(pos) = hover
        {
            let w = view.to_world(pos);
            if p.trail.back().is_none_or(|(last, _)| (*last - w).length() * zoom > 1.0) {
                p.trail.push_back((w, now));
            }
        }
        while p.trail.front().is_some_and(|(_, t)| now - t > TRAIL) {
            p.trail.pop_front();
        }
        if !p.trail.is_empty() {
            ctx.request_repaint();
        }
        if hover.is_some() && !space {
            ctx.set_cursor_icon(CursorIcon::None);
        } else if space {
            ctx.set_cursor_icon(CursorIcon::Grab);
        }

        // The diagram, then the ink and the pointer on top.
        self.update_routes();
        self.paint(&ctx, painter, rect, &view, None);
        let painter = painter.with_clip_rect(rect);
        let Some(p) = &self.present else { return };
        for ink in p.strokes.iter().chain(p.current.as_ref()) {
            paint_ink(&painter, &view, ink, zoom);
        }
        if let Some(pos) = hover.filter(|_| !space) {
            match p.tool {
                PTool::Laser => paint_laser(&painter, &view, &p.trail, now, pos, p.color),
                PTool::Pen => {
                    painter.circle(pos, 3.0, p.color, Stroke::new(1.5, Color32::WHITE));
                }
                PTool::Highlighter => {
                    painter.circle_filled(pos, 9.0 * zoom.max(0.4), p.color.gamma_multiply(0.35));
                }
            }
        }
    }
}

fn paint_ink(p: &egui::Painter, view: &crate::render::View, ink: &Ink, zoom: f32) {
    let pts: Vec<Pos2> = ink.pts.iter().map(|w| view.to_screen(*w)).collect();
    let width = ink.width() * zoom;
    let color = ink.paint_color();
    if pts.len() < 2 || pts.windows(2).all(|w| (w[0] - w[1]).length() < 0.5) {
        if let Some(c) = pts.first() {
            p.circle_filled(*c, width / 2.0, color);
        }
        return;
    }
    if ink.highlight {
        // One path, so overlapping segments don't darken the translucent ink.
        p.add(epaint::PathShape::line(pts, Stroke::new(width, color)));
    } else {
        p.add(epaint::Shape::line(pts.clone(), Stroke::new(width, color)));
        // Round ends and joins.
        for c in pts.iter().step_by(3).chain(pts.last()) {
            p.circle_filled(*c, width / 2.0, color);
        }
    }
}

fn paint_laser(p: &egui::Painter, view: &crate::render::View, trail: &VecDeque<(Pos2, f64)>, now: f64, at: Pos2, color: Color32) {
    let pts: Vec<(Pos2, f64)> = trail.iter().map(|(w, t)| (view.to_screen(*w), *t)).collect();
    for w in pts.windows(2) {
        let fade = (1.0 - (now - w[0].1) / TRAIL).clamp(0.0, 1.0) as f32;
        p.line_segment([w[0].0, w[1].0], Stroke::new(1.0 + 5.0 * fade, color.gamma_multiply(0.15 + 0.6 * fade)));
    }
    p.circle_filled(at, 12.0, color.gamma_multiply(0.18));
    p.circle_filled(at, 7.0, color.gamma_multiply(0.45));
    p.circle_filled(at, 4.0, color);
    p.circle_filled(at, 1.6, Color32::WHITE);
}
