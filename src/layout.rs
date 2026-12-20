use crate::model::{Document, End, Id};
use petgraph::{algo::kosaraju_scc, graph::DiGraph};
use std::collections::HashMap;

pub fn containers(doc: &Document) -> HashMap<Id, Id> {
    let groups: Vec<_> = doc
        .shapes
        .iter()
        .filter(|shape| shape.kind.is_container())
        .collect();
    doc.shapes
        .iter()
        .filter_map(|shape| {
            groups
                .iter()
                .filter(|group| group.rect() != shape.rect() && group.rect().contains_rect(shape.rect()))
                .min_by(|left, right| left.rect().area().total_cmp(&right.rect().area()))
                .map(|group| (shape.id, group.id))
        })
        .collect()
}

pub fn grouped(doc: &mut Document, parents: &HashMap<Id, Id>, vertical: bool) -> Result<(), String> {
    if parents.is_empty() {
        arrange(doc, vertical);
        return Ok(());
    }
    let mut paths = HashMap::new();
    for shape in &doc.shapes {
        let mut path = vec![shape.id];
        while let Some(&parent) = parents.get(path.last().unwrap()) {
            if path.contains(&parent) || path.len() >= 32 {
                return Err("container cycle or nesting deeper than 32 levels".into());
            }
            path.push(parent);
        }
        path.reverse();
        paths.insert(shape.id, path);
    }
    let mut scopes: HashMap<Option<Id>, Document> = HashMap::new();
    for shape in &doc.shapes {
        scopes
            .entry(parents.get(&shape.id).copied())
            .or_default()
            .shapes
            .push(shape.clone());
    }
    for arrow in &doc.arrows {
        let (End::Shape(from), End::Shape(to)) = (arrow.from, arrow.to) else {
            continue;
        };
        let (Some(start), Some(end)) = (paths.get(&from), paths.get(&to)) else {
            return Err("missing arrow endpoint".into());
        };
        if let Some((&source, &target)) = start.iter().zip(end).find(|(left, right)| left != right) {
            let mut link = arrow.clone();
            link.from = End::Shape(source);
            link.to = End::Shape(target);
            scopes
                .entry(parents.get(&source).copied())
                .or_default()
                .arrows
                .push(link);
        }
    }
    fn pack(
        scopes: &mut HashMap<Option<Id>, Document>,
        parent: Option<Id>,
        vertical: bool,
    ) -> Vec<crate::model::Shape> {
        use eframe::egui::{Rect, vec2};
        let Some(mut local) = scopes.remove(&parent) else {
            return Vec::new();
        };
        let mut children = HashMap::new();
        for shape in &mut local.shapes {
            let mut inner = pack(scopes, Some(shape.id), vertical);
            if inner.is_empty() {
                continue;
            }
            let bounds = inner
                .iter()
                .fold(Rect::NOTHING, |rect, child| rect.union(child.hit_rect()));
            shape.size = [
                shape.size[0].max(bounds.width() + 80.0),
                shape.size[1].max(bounds.height() + 104.0),
            ];
            for child in &mut inner {
                child.translate(vec2(40.0, 64.0) - bounds.min.to_vec2());
            }
            children.insert(shape.id, inner);
        }
        arrange(&mut local, vertical);
        let mut result = Vec::new();
        for shape in local.shapes {
            if let Some(mut inner) = children.remove(&shape.id) {
                for child in &mut inner {
                    child.translate(shape.rect().min.to_vec2());
                }
                result.extend(inner);
            }
            result.push(shape);
        }
        result
    }
    let mut placed: HashMap<_, _> = pack(&mut scopes, None, vertical)
        .into_iter()
        .map(|shape| (shape.id, shape))
        .collect();
    for shape in &mut doc.shapes {
        *shape = placed.remove(&shape.id).ok_or("missing container")?;
    }
    doc.shapes.sort_by_key(|shape| paths[&shape.id].len());
    Ok(())
}

pub fn arrange(doc: &mut Document, vertical: bool) {
    let mut graph = DiGraph::<(), ()>::new();
    let indices: HashMap<Id, _> = doc
        .shapes
        .iter()
        .map(|shape| (shape.id, graph.add_node(())))
        .collect();
    for arrow in &doc.arrows {
        if let (End::Shape(from), End::Shape(to)) = (arrow.from, arrow.to)
            && let (Some(&source), Some(&target)) = (indices.get(&from), indices.get(&to))
        {
            graph.add_edge(source, target, ());
        }
    }

    let mut ranks = vec![0; graph.node_count()];
    for group in kosaraju_scc(&graph).into_iter().rev() {
        let rank = group.iter().map(|node| ranks[node.index()]).max().unwrap();
        for &node in &group {
            for target in graph.neighbors(node) {
                ranks[target.index()] = ranks[target.index()].max(rank + 1);
            }
        }
        for node in group {
            ranks[node.index()] = rank;
        }
    }

    let axis = usize::from(vertical);
    let cross = 1 - axis;
    let mut layers: Vec<Vec<_>> = (0..=ranks.iter().max().copied().unwrap_or(0))
        .map(|_| Vec::new())
        .collect();
    for (shape, rank) in doc.shapes.iter_mut().zip(ranks) {
        layers[rank].push(shape);
    }
    let mut offset = 0.0;
    for layer in layers {
        let depth = layer
            .iter()
            .map(|shape| shape.hit_rect().size()[axis])
            .fold(0.0, f32::max);
        let mut cursor = -0.5
            * (layer
                .iter()
                .map(|shape| shape.hit_rect().size()[cross] + 72.0)
                .sum::<f32>()
                - 72.0);
        for shape in layer {
            let size = shape.hit_rect().size();
            shape.pos[axis] = offset + (depth - size[axis]) * 0.5;
            shape.pos[cross] = cursor;
            cursor += size[cross] + 72.0;
        }
        offset += depth + 144.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Arrow, Kind, Shape};
    use eframe::egui::{Pos2, Rect, vec2};

    #[test]
    fn branches_and_cycles_are_stable() {
        let mut doc = Document::default();
        for id in 1..=5 {
            doc.shapes.push(Shape::new(
                id,
                Kind::Rect,
                Rect::from_min_size(Pos2::ZERO, vec2(120.0, 80.0)),
                "",
            ));
        }
        for (from, to) in [(1, 2), (1, 3), (2, 4), (4, 2), (3, 5), (4, 5)] {
            doc.arrows.push(Arrow {
                id: 6 + doc.arrows.len() as Id,
                from: End::Shape(from),
                to: End::Shape(to),
                label: String::new(),
                route: Default::default(),
                style: Default::default(),
            });
        }
        for vertical in [false, true] {
            arrange(&mut doc, vertical);
            let positions = || doc.shapes.iter().map(|shape| shape.pos).collect::<Vec<_>>();
            let first = positions();
            let axis = usize::from(vertical);
            assert!(first[0][axis] < first[1][axis] && first[1][axis] < first[4][axis]);
            assert_eq!(first[1][axis], first[3][axis]);
            arrange(&mut doc, vertical);
            for (index, shape) in doc.shapes.iter().enumerate() {
                assert_eq!(first[index], shape.pos);
                assert!(
                    doc.shapes[..index]
                        .iter()
                        .all(|other| !shape.rect().intersects(other.rect()))
                );
            }
        }
    }
}
