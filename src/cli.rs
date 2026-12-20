use crate::components::Component;
use crate::model::{Arrow, Document, End, Kind, Shape, Style};
use crate::{layout, routing, svg};
use eframe::egui::{Pos2, Rect, vec2};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::io::{Read, Write};

const EXAMPLE: &str = include_str!("../examples/architecture.json");
const USAGE: &str = "rustydraw [schema | example | kinds | validate | generate | svg | edit]\nNo arguments: open the editor. validate, generate and svg read architecture JSON from stdin.\ngenerate outputs an editable document. svg outputs a vector image. edit reads {document, operations} and returns a new document.";

fn kinds() -> Vec<Component> {
    Component::ALL.to_vec()
}

fn schema() -> serde_json::Value {
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "RustyDraw architecture",
        "type": "object", "additionalProperties": false, "required": ["nodes"],
        "properties": {
            "direction": {"type": "string", "enum": ["right", "down"], "default": "right"},
            "nodes": {"type": "array", "minItems": 1, "items": {
                "type": "object", "additionalProperties": false, "required": ["id", "kind"],
                "properties": {
                    "id": {"type": "string", "pattern": "\\S", "description": "Unique node identifier"},
                    "kind": {"type": "string", "enum": kinds()},
                    "parent": {"type": "string", "description": "ID of a containing Region, Vpc or Cluster"},
                    "label": {"type": ["string", "null"]}
                }
            }},
            "edges": {"type": "array", "items": {
                "type": "object", "additionalProperties": false, "required": ["from", "to"],
                "properties": {
                    "from": {"type": "string", "description": "Source node id"},
                    "to": {"type": "string", "description": "Target node id, different from source"},
                    "label": {"type": "string"}
                }
            }}
        }
    })
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Direction {
    #[default]
    Right,
    Down,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Architecture {
    #[serde(default)]
    direction: Direction,
    nodes: Vec<Node>,
    #[serde(default)]
    edges: Vec<Edge>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    id: String,
    kind: Component,
    parent: Option<String>,
    label: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edge {
    from: String,
    to: String,
    #[serde(default)]
    label: String,
}

pub fn build(input: &str) -> Result<Document, String> {
    let spec: Architecture = serde_json::from_str(input).map_err(|error| error.to_string())?;
    if spec.nodes.is_empty() {
        return Err("nodes must not be empty".into());
    }
    let mut doc = Document::default();
    let mut ids = HashMap::new();
    for (index, node) in spec.nodes.iter().enumerate() {
        if node.id.trim().is_empty() {
            return Err(format!("nodes[{index}] needs a nonblank id"));
        }
        let id = doc.alloc_id();
        if ids.insert(node.id.clone(), id).is_some() {
            return Err(format!("nodes[{index}] duplicate id: {}", node.id));
        }
        let label = node.label.as_deref().unwrap_or(node.kind.name());
        let [width, height] = node.kind.default_size();
        let width = if node.kind == Component::User {
            width
        } else {
            width.max(64.0 + label.chars().count() as f32 * 9.0)
        };
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
        doc.shapes
            .push(Shape::new(id, Kind::Component(node.kind), rect, label));
    }
    let mut parents = HashMap::new();
    for node in &spec.nodes {
        if let Some(parent) = &node.parent {
            let parent_id = ids
                .get(parent)
                .ok_or_else(|| format!("unknown parent: {parent}"))?;
            if !spec.nodes[*parent_id as usize - 1].kind.is_container() {
                return Err(format!("{parent} is not a container"));
            }
            parents.insert(ids[&node.id], *parent_id);
        }
    }
    for (index, edge) in spec.edges.into_iter().enumerate() {
        let resolve = |name: &str| {
            ids.get(name)
                .copied()
                .map(End::Shape)
                .ok_or_else(|| format!("edges[{index}] unknown node: {name}"))
        };
        let from = resolve(&edge.from)?;
        let to = resolve(&edge.to)?;
        if from == to {
            return Err(format!("edges[{index}] self-loops are unsupported"));
        }
        let id = doc.alloc_id();
        doc.arrows.push(Arrow {
            id,
            from,
            to,
            label: edge.label,
            route: Default::default(),
            style: Style::for_arrow(),
        });
    }
    layout::grouped(&mut doc, &parents, matches!(spec.direction, Direction::Down))?;
    Ok(doc)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    document: Document,
    operations: Vec<Operation>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Operation {
    Rename {
        id: u64,
        label: String,
    },
    Remove {
        id: u64,
    },
    Add {
        kind: Component,
        label: String,
        pos: Option<[f32; 2]>,
    },
    Connect {
        from: u64,
        to: u64,
        #[serde(default)]
        label: String,
    },
}

fn edit(input: &str) -> Result<Document, String> {
    let Edit {
        document: mut doc,
        operations,
    } = serde_json::from_str(input).map_err(|error| error.to_string())?;
    let mut ids = std::collections::HashSet::new();
    for id in doc
        .shapes
        .iter()
        .map(|shape| shape.id)
        .chain(doc.arrows.iter().map(|arrow| arrow.id))
    {
        if !ids.insert(id) || id > doc.next_id {
            return Err(format!("invalid document id: {id}"));
        }
    }
    doc.next_id
        .checked_add(operations.len() as u64)
        .ok_or("document id overflow")?;
    doc.upgrade();
    for (index, operation) in operations.into_iter().enumerate() {
        match operation {
            Operation::Rename { id, label } => {
                if let Some(shape) = doc.shape_mut(id) {
                    shape.label = label;
                } else if let Some(arrow) = doc.arrow_mut(id) {
                    arrow.label = label;
                } else {
                    return Err(format!("operations[{index}] unknown id: {id}"));
                }
            }
            Operation::Remove { id } => {
                if doc.shape(id).is_none() && doc.arrow(id).is_none() {
                    return Err(format!("operations[{index}] unknown id: {id}"));
                }
                doc.remove(id);
            }
            Operation::Add { kind, label, pos } => {
                let pos = pos.unwrap_or_else(|| {
                    let bounds = doc
                        .shapes
                        .iter()
                        .fold(Rect::NOTHING, |rect, shape| rect.union(shape.hit_rect()));
                    if bounds.is_positive() {
                        [bounds.right() + 144.0, bounds.top()]
                    } else {
                        [0.0, 0.0]
                    }
                });
                let id = doc.alloc_id();
                let rect = Rect::from_min_size(pos.into(), kind.default_size().into());
                doc.shapes
                    .push(Shape::new(id, Kind::Component(kind), rect, &label));
            }
            Operation::Connect { from, to, label } => {
                if from == to || doc.shape(from).is_none() || doc.shape(to).is_none() {
                    return Err(format!(
                        "operations[{index}] expected two distinct existing shape ids"
                    ));
                }
                let id = doc.alloc_id();
                doc.arrows.push(Arrow {
                    id,
                    from: End::Shape(from),
                    to: End::Shape(to),
                    label,
                    route: Default::default(),
                    style: Style::for_arrow(),
                });
            }
        }
    }
    Ok(doc)
}

pub fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let command = args.next().unwrap_or_default();
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    let output = match command.to_str().unwrap_or_default() {
        "--help" | "-h" => USAGE.to_owned(),
        "example" => EXAMPLE.trim_end().to_owned(),
        "kinds" => json!(kinds()).to_string(),
        "schema" => schema().to_string(),
        action @ ("validate" | "generate" | "svg" | "edit") => {
            let mut input = String::new();
            std::io::stdin()
                .read_to_string(&mut input)
                .map_err(|error| error.to_string())?;
            let doc = if action == "edit" {
                edit(&input)?
            } else {
                build(&input)?
            };
            match action {
                "validate" => {
                    json!({"valid": true, "nodes": doc.shapes.len(), "edges": doc.arrows.len()}).to_string()
                }
                "svg" => svg::export(&doc, &routing::route_all(&doc)),
                _ => serde_json::to_string_pretty(&doc).map_err(|error| error.to_string())?,
            }
        }
        _ => return Err(USAGE.into()),
    };
    writeln!(std::io::stdout().lock(), "{output}").map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_round_trips_and_renders() {
        let doc = build(EXAMPLE).unwrap();
        let saved = serde_json::to_string(&doc).unwrap();
        let mut opened: Document = serde_json::from_str(&saved).unwrap();
        opened.upgrade();
        assert_eq!(opened.alloc_id(), 10);
        let routes = routing::route_all(&opened);
        assert_eq!(routes.len(), 4);
        let image = svg::export(&opened, &routes);
        assert!(image.contains("Support agent"));
        assert!(crate::icons::rasterize(image.as_bytes(), 512).is_some());
    }

    #[test]
    fn rejects_invalid_graphs() {
        for input in [
            EXAMPLE.replace("\"id\": \"api\"", "\"id\": \"web\""),
            EXAMPLE.replace("\"to\": \"api\"", "\"to\": \"missing\""),
            EXAMPLE.replace("\"to\": \"api\"", "\"to\": \"web\""),
            EXAMPLE.replace(
                "\"kind\": \"Client\"",
                "\"kind\": \"Client\", \"parent\": \"api\"",
            ),
            EXAMPLE.replace("direction", "directon"),
        ] {
            assert!(build(&input).is_err());
        }
    }

    #[test]
    fn nested_groups_fit_and_reject_cycles() {
        let spec = r#"{"nodes":[{"id":"app","kind":"Service","parent":"net"},
            {"id":"net","kind":"Vpc","parent":"region"},{"id":"region","kind":"Region"},
            {"id":"user","kind":"User"}],"edges":[{"from":"user","to":"app"}]}"#;
        let doc = build(spec).unwrap();
        let rect = |id| doc.shape(id).unwrap().rect();
        assert!(rect(2).contains_rect(rect(1)));
        assert!(rect(3).contains_rect(rect(2)));
        assert!(rect(4).right() < rect(3).left());
        assert_eq!(doc.paint_order()[0].id, 3);
        assert_eq!(layout::containers(&doc), HashMap::from([(1, 2), (2, 3)]));
        assert!(build(&spec.replace("\"Region\"", "\"Region\",\"parent\":\"net\"")).is_err());
    }

    #[test]
    fn edits_preserve_manual_geometry_and_bound_links() {
        let mut doc = build(EXAMPLE).unwrap();
        doc.shapes[0].pos = [11.0, 22.0];
        doc.shapes[0].style.dashed = true;
        let edited = edit(
            &json!({"document": doc, "operations": [
                {"op":"rename", "id":1, "label":"Browser"},
                {"op":"add", "kind":"Cache", "label":"Redis"},
                {"op":"connect", "from":1, "to":10},
                {"op":"remove", "id":2}
            ]})
            .to_string(),
        )
        .unwrap();
        assert_eq!(edited.shape(1).unwrap().pos, [11.0, 22.0]);
        assert!(edited.shape(1).unwrap().style.dashed);
        assert_eq!(edited.shape(1).unwrap().label, "Browser");
        assert_eq!(edited.arrow(11).unwrap().to, End::Shape(10));
        assert_eq!(edited.arrows.len(), 3);
        assert!(
            edit(&json!({"document": doc, "operations": [{"op":"remove", "id":77}]}).to_string()).is_err()
        );
    }
}
