//! Arrow routing: straight lines, or right-angle "elbow" paths that avoid shapes.
//!
//! Elbow routes use A* on a sparse grid made of the lines just outside every nearby
//! shape (plus the arrow's own exit points). Each bend costs extra, so routes stay simple.

use crate::model::{Arrow, Document, End, Id, Kind, Route};
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

/// Clearance kept between a route and the shapes it passes.
const CLEAR: f32 = 18.0;
/// Gap between an arrow's tip and the shape it points at.
const GAP: f32 = 4.0;
/// Extra cost of one bend, in world units.
const BEND: f32 = 45.0;
/// How far beyond the two ends to look for obstacles.
const SEARCH: f32 = 400.0;
/// Extra cost per unit of running along a path an earlier arrow already uses.
const SHARE: f32 = 2.5;

const DIRS: [Vec2; 4] = [vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0), vec2(0.0, -1.0)];

fn reverse(d: usize) -> usize {
    (d + 2) % 4
}

/// Where an arrow may leave or enter: `at` touches the shape, `stub` is the clear point
/// outside it, and `dir` points away from the shape (None for a free point).
struct Port {
    at: Pos2,
    stub: Pos2,
    dir: Option<usize>,
}

fn ports(doc: &Document, end: End) -> Vec<Port> {
    match end {
        End::Point(p) => vec![Port { at: pos2(p[0], p[1]), stub: pos2(p[0], p[1]), dir: None }],
        End::Shape(id) => {
            let Some(s) = doc.shape(id) else { return vec![] };
            let r = s.rect();
            let c = r.center();
            let half = r.size() / 2.0;
            // For a user or icon, the bottom port sits below the label.
            let bottom_extra = s.hit_rect().max.y - r.max.y;
            (0..4)
                .map(|d| {
                    let n = DIRS[d];
                    let reach = vec2(n.x * half.x, n.y * (half.y + if d == 1 { bottom_extra } else { 0.0 }));
                    Port { at: c + reach + n * GAP, stub: c + reach + n * CLEAR, dir: Some(d) }
                })
                .collect()
        }
    }
}

/// Every arrow's path in world coordinates, keyed by arrow id.
/// Later elbow arrows avoid running on top of earlier ones.
pub fn route_all(doc: &Document) -> HashMap<Id, Vec<Pos2>> {
    let mut used: Vec<(Pos2, Pos2)> = Vec::new();
    let mut out = HashMap::new();
    for a in &doc.arrows {
        if let Some(pts) = route_with(doc, a, &used) {
            used.extend(pts.windows(2).map(|w| (w[0], w[1])));
            out.insert(a.id, pts);
        }
    }
    out
}

pub fn route(doc: &Document, a: &Arrow) -> Option<Vec<Pos2>> {
    route_with(doc, a, &[])
}

fn route_with(doc: &Document, a: &Arrow, used: &[(Pos2, Pos2)]) -> Option<Vec<Pos2>> {
    let (p, q) = doc.straight_points(a)?;
    if a.route == Route::Straight {
        return Some(vec![p, q]);
    }
    Some(elbow(doc, a, used).unwrap_or_else(|| fallback(p, q)))
}

/// Length of the stretch where segment `p`–`q` runs along any used segment.
fn shared_length(p: Pos2, q: Pos2, used: &[(Pos2, Pos2)]) -> f32 {
    let horizontal = (p.y - q.y).abs() < 0.01;
    used.iter()
        .map(|&(a, b)| {
            let (lo, hi, alo, ahi) = if horizontal {
                if (a.y - p.y).abs() > 0.5 || (b.y - p.y).abs() > 0.5 {
                    return 0.0;
                }
                (p.x.min(q.x), p.x.max(q.x), a.x.min(b.x), a.x.max(b.x))
            } else {
                if (a.x - p.x).abs() > 0.5 || (b.x - p.x).abs() > 0.5 {
                    return 0.0;
                }
                (p.y.min(q.y), p.y.max(q.y), a.y.min(b.y), a.y.max(b.y))
            };
            (hi.min(ahi) - lo.max(alo)).max(0.0)
        })
        .sum()
}

/// Label positions for every arrow: the middle of the longest free stretch,
/// moved along the arrow when it would cover another label.
pub fn label_positions(doc: &Document, routes: &HashMap<Id, Vec<Pos2>>) -> HashMap<Id, Pos2> {
    let mut placed: Vec<Rect> = Vec::new();
    let mut out = HashMap::new();
    for a in doc.arrows.iter().filter(|a| !a.label.is_empty()) {
        let Some(pts) = routes.get(&a.id) else { continue };
        let fs = a.style.font_size;
        let size = vec2(a.label.chars().count() as f32 * fs * 0.55 + 10.0, fs * 1.5);
        let mut segs: Vec<(Pos2, Pos2)> = pts.windows(2).map(|w| (w[0], w[1])).collect();
        segs.sort_by(|x, y| y.0.distance(y.1).total_cmp(&x.0.distance(x.1)));
        let candidates = segs.iter().flat_map(|&(p, q)| [0.5, 0.3, 0.7, 0.15, 0.85].map(|t| p.lerp(q, t)));
        let mut best = None;
        let (start, tip) = (pts[0], pts[pts.len() - 1]);
        for c in candidates {
            let r = Rect::from_center_size(c, size);
            // Never hide the arrowhead or the start of the arrow.
            let covers_end = r.expand(14.0).contains(tip) || r.expand(4.0).contains(start);
            if !covers_end && !placed.iter().any(|o| o.intersects(r)) {
                best = Some(c);
                break;
            }
        }
        let c = best.unwrap_or_else(|| crate::model::label_point(pts));
        placed.push(Rect::from_center_size(c, size));
        out.insert(a.id, c);
    }
    out
}

/// A simple Z-shaped path, for when no clear route exists.
fn fallback(p: Pos2, q: Pos2) -> Vec<Pos2> {
    let mx = (p.x + q.x) / 2.0;
    simplify(vec![p, pos2(mx, p.y), pos2(mx, q.y), q])
}

#[derive(PartialEq)]
struct Node {
    f: f32,
    g: f32,
    state: (usize, usize, usize),
}
impl Eq for Node {}
impl Ord for Node {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.total_cmp(&self.f).then_with(|| o.g.total_cmp(&self.g))
    }
}
impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

fn elbow(doc: &Document, a: &Arrow, used: &[(Pos2, Pos2)]) -> Option<Vec<Pos2>> {
    let ra = doc.end_rect(a.from)?;
    let rb = doc.end_rect(a.to)?;
    let region = ra.union(rb).expand(SEARCH);

    // Obstacles: nearby shapes (groups excluded), including the two ends themselves.
    let solid: Vec<Rect> = doc
        .shapes
        .iter()
        .filter(|s| !s.kind.is_container() && s.kind != Kind::Text)
        .map(|s| s.hit_rect())
        .filter(|r| r.intersects(region))
        .collect();
    let blocks: Vec<Rect> = solid.iter().map(|r| r.expand(CLEAR - 1.0)).collect();
    let blocked = |p: Pos2| blocks.iter().any(|b| b.contains(p) && !on_edge(b, p));

    let starts: Vec<Port> = ports(doc, a.from).into_iter().filter(|p| !blocked(p.stub)).collect();
    let goals: Vec<Port> = ports(doc, a.to).into_iter().filter(|p| !blocked(p.stub)).collect();
    if starts.is_empty() || goals.is_empty() {
        return None;
    }

    // Grid lines.
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for r in &solid {
        let e = r.expand(CLEAR);
        xs.extend([e.min.x, e.max.x]);
        ys.extend([e.min.y, e.max.y]);
    }
    for p in starts.iter().chain(&goals) {
        xs.push(p.stub.x);
        ys.push(p.stub.y);
    }
    let (sa, sb) = (ra.center(), rb.center());
    xs.push((sa.x + sb.x) / 2.0);
    ys.push((sa.y + sb.y) / 2.0);
    let xs = dedup(xs);
    let ys = dedup(ys);
    let ix = |v: f32| xs.iter().position(|x| (x - v).abs() < 0.01);
    let iy = |v: f32| ys.iter().position(|y| (y - v).abs() < 0.01);
    let pt = |i: usize, j: usize| pos2(xs[i], ys[j]);

    let goal_cells: Vec<(usize, usize, &Port)> =
        goals.iter().filter_map(|g| Some((ix(g.stub.x)?, iy(g.stub.y)?, g))).collect();
    let h = |i: usize, j: usize| {
        let p = pt(i, j);
        goal_cells.iter().map(|(_, _, g)| (p.x - g.stub.x).abs() + (p.y - g.stub.y).abs()).fold(f32::INFINITY, f32::min)
    };

    let mut best: HashMap<(usize, usize, usize), f32> = HashMap::new();
    let mut parent: HashMap<(usize, usize, usize), (usize, usize, usize)> = HashMap::new();
    let mut open = BinaryHeap::new();
    for s in &starts {
        let (Some(i), Some(j)) = (ix(s.stub.x), iy(s.stub.y)) else { continue };
        let g0 = s.at.distance(s.stub);
        let dirs: Vec<usize> = s.dir.map(|d| vec![d]).unwrap_or_else(|| (0..4).collect());
        for d in dirs {
            let st = (i, j, d);
            if g0 < *best.get(&st).unwrap_or(&f32::INFINITY) {
                best.insert(st, g0);
                open.push(Node { f: g0 + h(i, j), g: g0, state: st });
            }
        }
    }

    let mut found: Option<((usize, usize, usize), f32, &Port)> = None;
    let mut expanded = 0;
    while let Some(Node { g, state, .. }) = open.pop() {
        if g > *best.get(&state).unwrap_or(&f32::INFINITY) {
            continue;
        }
        if let Some((_, fg, _)) = found
            && g >= fg
        {
            break;
        }
        expanded += 1;
        if expanded > 20_000 {
            break;
        }
        let (i, j, d) = state;
        // Arriving at a goal stub: finish by heading into the shape.
        for (gi, gj, port) in &goal_cells {
            if (*gi, *gj) == (i, j) {
                let turn = match port.dir {
                    Some(pd) if d != reverse(pd) => BEND,
                    _ => 0.0,
                };
                let total = g + turn + port.stub.distance(port.at);
                if found.as_ref().is_none_or(|(_, fg, _)| total < *fg) {
                    found = Some((state, total, port));
                }
            }
        }
        for nd in 0..4 {
            if nd == reverse(d) {
                continue;
            }
            let (ni, nj) = match nd {
                0 if i + 1 < xs.len() => (i + 1, j),
                1 if j + 1 < ys.len() => (i, j + 1),
                2 if i > 0 => (i - 1, j),
                3 if j > 0 => (i, j - 1),
                _ => continue,
            };
            let (p, np) = (pt(i, j), pt(ni, nj));
            if blocked(np) || blocked(p.lerp(np, 0.5)) {
                continue;
            }
            let ng = g + p.distance(np) + if nd != d { BEND } else { 0.0 } + SHARE * shared_length(p, np, used);
            let st = (ni, nj, nd);
            if ng < *best.get(&st).unwrap_or(&f32::INFINITY) {
                best.insert(st, ng);
                parent.insert(st, state);
                open.push(Node { f: ng + h(ni, nj), g: ng, state: st });
            }
        }
    }

    let (mut st, _, goal) = found?;
    let mut cells = vec![pt(st.0, st.1)];
    while let Some(&prev) = parent.get(&st) {
        st = prev;
        cells.push(pt(st.0, st.1));
    }
    cells.reverse();
    let start = starts.iter().find(|s| s.stub.distance(cells[0]) < 0.01)?;
    let mut path = vec![start.at];
    path.extend(cells);
    path.push(goal.at);
    Some(simplify(path))
}

fn on_edge(r: &Rect, p: Pos2) -> bool {
    (p.x - r.min.x).abs() < 0.01 || (p.x - r.max.x).abs() < 0.01 || (p.y - r.min.y).abs() < 0.01 || (p.y - r.max.y).abs() < 0.01
}

fn dedup(mut v: Vec<f32>) -> Vec<f32> {
    v.sort_by(f32::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    v
}

/// Drops repeated points and points in the middle of a straight run.
fn simplify(pts: Vec<Pos2>) -> Vec<Pos2> {
    let mut out: Vec<Pos2> = Vec::with_capacity(pts.len());
    for p in pts {
        if out.last().is_some_and(|l| l.distance(p) < 0.01) {
            continue;
        }
        if out.len() >= 2 {
            let a = out[out.len() - 2];
            let b = out[out.len() - 1];
            let cross = (b - a).x * (p - b).y - (b - a).y * (p - b).x;
            if cross.abs() < 0.01 && (b - a).dot(p - b) >= 0.0 {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Shape, Style};

    fn doc_with(rects: &[(f32, f32)]) -> Document {
        let mut d = Document::default();
        for &(x, y) in rects {
            let id = d.alloc_id();
            d.shapes.push(Shape::new(id, Kind::Rect, Rect::from_min_size(pos2(x, y), vec2(100.0, 60.0)), ""));
        }
        d
    }

    fn arrow(from: Id, to: Id) -> Arrow {
        Arrow { id: 99, from: End::Shape(from), to: End::Shape(to), label: String::new(), route: Route::Elbow, style: Style::for_arrow() }
    }

    fn crosses(path: &[Pos2], r: Rect) -> bool {
        path.windows(2).any(|w| (0..=20).any(|k| r.shrink(1.0).contains(w[0].lerp(w[1], k as f32 / 20.0))))
    }

    #[test]
    fn elbow_routes_are_orthogonal() {
        let d = doc_with(&[(0.0, 0.0), (300.0, 200.0)]);
        let path = route(&d, &arrow(1, 2)).unwrap();
        assert!(path.len() >= 3);
        for w in path.windows(2) {
            assert!((w[0].x - w[1].x).abs() < 0.01 || (w[0].y - w[1].y).abs() < 0.01, "diagonal segment {w:?}");
        }
    }

    #[test]
    fn elbow_routes_go_around_obstacles() {
        // A box sits right between the two ends.
        let d = doc_with(&[(0.0, 0.0), (500.0, 0.0), (250.0, -20.0)]);
        let path = route(&d, &arrow(1, 2)).unwrap();
        let obstacle = d.shape(3).unwrap().rect();
        assert!(!crosses(&path, obstacle), "route crosses the obstacle: {path:?}");
    }

    #[test]
    fn aligned_shapes_get_a_straight_elbow() {
        let d = doc_with(&[(0.0, 0.0), (400.0, 0.0)]);
        let path = route(&d, &arrow(1, 2)).unwrap();
        assert_eq!(path.len(), 2, "{path:?}");
    }

    #[test]
    fn fan_out_arrows_do_not_share_their_whole_path() {
        // One source, two targets stacked on the right.
        let mut d = doc_with(&[(0.0, 100.0), (400.0, 0.0), (400.0, 200.0)]);
        for (id, to) in [(10, 2), (11, 3)] {
            d.arrows.push(Arrow { id, ..arrow(1, to) });
        }
        let routes = route_all(&d);
        let (a, b) = (&routes[&10], &routes[&11]);
        let shared: f32 = a.windows(2).map(|w| shared_length(w[0], w[1], &b.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>())).sum();
        assert!(shared < 30.0, "arrows overlap for {shared}: {a:?} / {b:?}");
    }

    #[test]
    fn labels_do_not_overlap() {
        let d = crate::sample::rag_architecture();
        let routes = route_all(&d);
        let labels = label_positions(&d, &routes);
        let rects: Vec<Rect> = d
            .arrows
            .iter()
            .map(|a| Rect::from_center_size(labels[&a.id], vec2(a.label.chars().count() as f32 * a.style.font_size * 0.55 + 10.0, a.style.font_size * 1.5)))
            .collect();
        for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                assert!(!rects[i].intersects(rects[j]), "labels {i} and {j} overlap");
            }
        }
    }
}
