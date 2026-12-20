//! The catalog of architecture components: cloud, AI and grouping containers.

use eframe::egui::Color32;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Component {
    // Software and cloud
    User,
    Client,
    Service,
    Function,
    ApiGateway,
    LoadBalancer,
    Database,
    Cache,
    Queue,
    Storage,
    Cdn,
    // AI
    Llm,
    Agent,
    VectorDb,
    Embeddings,
    Tool,
    // Containers (drawn behind, carry their children when moved)
    Region,
    Vpc,
    Cluster,
}

/// Pen attributes for glyphs: white rounded strokes on the colored badge.
pub const GLYPH_PEN: &str = r##"fill="none" stroke="#fff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round""##;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Cloud,
    Ai,
    Group,
}

/// How a component is outlined on the canvas.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outline {
    Box,
    Cylinder,
    Pill,
    Person,
    Dashed,
}

impl Component {
    pub const ALL: [Component; 19] = [
        Component::User,
        Component::Client,
        Component::Service,
        Component::Function,
        Component::ApiGateway,
        Component::LoadBalancer,
        Component::Database,
        Component::Cache,
        Component::Queue,
        Component::Storage,
        Component::Cdn,
        Component::Llm,
        Component::Agent,
        Component::VectorDb,
        Component::Embeddings,
        Component::Tool,
        Component::Region,
        Component::Vpc,
        Component::Cluster,
    ];

    pub fn name(self) -> &'static str {
        use Component::*;
        match self {
            User => "User",
            Client => "Client App",
            Service => "Service",
            Function => "Function",
            ApiGateway => "API Gateway",
            LoadBalancer => "Load Balancer",
            Database => "Database",
            Cache => "Cache",
            Queue => "Queue",
            Storage => "Object Storage",
            Cdn => "CDN",
            Llm => "LLM",
            Agent => "Agent",
            VectorDb => "Vector DB",
            Embeddings => "Embeddings",
            Tool => "Tool / MCP",
            Region => "Region",
            Vpc => "VPC / Network",
            Cluster => "Cluster",
        }
    }

    /// Line-art glyph drawn in white inside the component's badge: SVG elements on a
    /// 24×24 grid, stroked with the badge's pen (see `glyph_svg`).
    pub fn glyph(self) -> &'static str {
        use Component::*;
        match self {
            User => r##"<circle cx="12" cy="8" r="4"/><path d="M4.5 20.5c0-4.2 3.4-6.8 7.5-6.8s7.5 2.6 7.5 6.8"/>"##,
            Client => r##"<rect x="3" y="4" width="18" height="16" rx="2.5"/><path d="M3 9h18"/><circle cx="6.2" cy="6.5" r=".9" fill="#fff" stroke="none"/><circle cx="9" cy="6.5" r=".9" fill="#fff" stroke="none"/><path d="M7 13.5h6M7 16.5h10"/>"##,
            Service => r##"<path d="M12 2.8l8 4.6v9.2l-8 4.6-8-4.6V7.4z"/><path d="M4 7.4l8 4.6 8-4.6M12 12v9.2"/>"##,
            Function => r##"<path d="M5.5 3.5h2.8l8.4 17h2.3"/><path d="M12.4 11.5L6.8 20.5"/>"##,
            ApiGateway => r##"<path d="M8 3.5c-2 0-2.8 1-2.8 2.8v2.6c0 1.6-.9 3.1-2.2 3.1 1.3 0 2.2 1.5 2.2 3.1v2.6c0 1.8.8 2.8 2.8 2.8"/><path d="M16 3.5c2 0 2.8 1 2.8 2.8v2.6c0 1.6.9 3.1 2.2 3.1-1.3 0-2.2 1.5-2.2 3.1v2.6c0 1.8-.8 2.8-2.8 2.8"/><path d="M9 12h6M12.8 9.6l2.4 2.4-2.4 2.4"/>"##,
            LoadBalancer => r##"<circle cx="5" cy="12" r="2.2"/><circle cx="19" cy="5" r="2.2"/><circle cx="19" cy="12" r="2.2"/><circle cx="19" cy="19" r="2.2"/><path d="M7.2 12h9.6M7 11l10-5M7 13l10 5"/>"##,
            Database => r##"<ellipse cx="12" cy="5.5" rx="7.5" ry="2.8"/><path d="M4.5 5.5v13c0 1.5 3.4 2.8 7.5 2.8s7.5-1.3 7.5-2.8v-13"/><path d="M4.5 12c0 1.5 3.4 2.8 7.5 2.8s7.5-1.3 7.5-2.8"/>"##,
            Cache => r##"<path d="M13.5 2.5L5 13.5h6.2L10 21.5l8.8-11.3h-6.3z"/>"##,
            Queue => r##"<rect x="2" y="7" width="15" height="10" rx="1.8"/><path d="M7 7v10M12 7v10M19 12h3M20.3 10.2L22 12l-1.7 1.8"/>"##,
            Storage => r##"<ellipse cx="12" cy="5.5" rx="8" ry="2.6"/><path d="M4 5.5l2 13.4c.3 1.6 2.8 2.6 6 2.6s5.7-1 6-2.6l2-13.4"/><path d="M5.2 12.5c1.3 1 3.9 1.6 6.8 1.6s5.5-.6 6.8-1.6"/>"##,
            Cdn => r##"<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="3.8" ry="9"/><path d="M3.5 9h17M3.5 15h17"/>"##,
            Llm => r##"<path d="M10.5 3l1.9 5.6L18 10.5l-5.6 1.9L10.5 18l-1.9-5.6L3 10.5l5.6-1.9z"/><path d="M18.2 14.5l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8z"/>"##,
            Agent => r##"<rect x="4.5" y="8" width="15" height="12" rx="3.5"/><path d="M12 8V4.8"/><circle cx="12" cy="3.6" r="1.3"/><circle cx="9.2" cy="13.2" r="1.3" fill="#fff" stroke="none"/><circle cx="14.8" cy="13.2" r="1.3" fill="#fff" stroke="none"/><path d="M10 16.6h4M2.5 12.5v3M21.5 12.5v3"/>"##,
            VectorDb => r##"<path d="M5 19V4.5M5 19h14.5M5 19l9-9"/><path d="M3.2 6.3L5 4.5l1.8 1.8M17.7 17.2l1.8 1.8-1.8 1.8M10.8 10h3.2v3.2"/><circle cx="15.5" cy="6" r="1.2" fill="#fff" stroke="none"/><circle cx="9" cy="5.5" r="1.2" fill="#fff" stroke="none"/><circle cx="18.5" cy="12" r="1.2" fill="#fff" stroke="none"/>"##,
            Embeddings => r##"<path d="M7.5 3.5H5v17h2.5M16.5 3.5H19v17h-2.5"/><circle cx="12" cy="7.5" r="1.4" fill="#fff" stroke="none"/><circle cx="12" cy="12" r="1.4" fill="#fff" stroke="none"/><circle cx="12" cy="16.5" r="1.4" fill="#fff" stroke="none"/>"##,
            Tool => r##"<path d="M9 2.8v5M15 2.8v5"/><path d="M6 7.8h12v3.4a6 6 0 0 1-12 0z"/><path d="M12 17.2v4"/>"##,
            Region => r##"<path d="M12 21.5s-7-6.1-7-11.6a7 7 0 0 1 14 0c0 5.5-7 11.6-7 11.6z"/><circle cx="12" cy="9.8" r="2.6"/>"##,
            Vpc => r##"<path d="M7 18.5a4.5 4.5 0 0 1-.7-8.9 6 6 0 0 1 11.6 1.6 3.7 3.7 0 0 1-.4 7.3z"/><rect x="9.8" y="12.6" width="4.4" height="3.6" rx=".8"/><path d="M10.7 12.6v-1.1a1.3 1.3 0 0 1 2.6 0v1.1"/>"##,
            Cluster => r##"<path d="M12 2.5l8.2 4.75v9.5L12 21.5l-8.2-4.75v-9.5z"/><circle cx="12" cy="8.3" r="1.9"/><circle cx="8.6" cy="14.4" r="1.9"/><circle cx="15.4" cy="14.4" r="1.9"/><path d="M11 10l-1.4 2.6M13 10l1.4 2.6M10.5 14.4h3"/>"##,
        }
    }

    /// The glyph as a standalone SVG document, for rasterizing.
    pub fn glyph_svg(self) -> String {
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" {GLYPH_PEN}>{}</svg>"##,
            self.glyph()
        )
    }

    pub fn category(self) -> Category {
        use Component::*;
        match self {
            Llm | Agent | VectorDb | Embeddings | Tool => Category::Ai,
            Region | Vpc | Cluster => Category::Group,
            _ => Category::Cloud,
        }
    }

    /// Groups drawn with a dashed border; a VPC / network gets a solid one.
    pub fn dashed(self) -> bool {
        matches!(self, Component::Region | Component::Cluster)
    }

    pub fn is_container(self) -> bool {
        self.category() == Category::Group
    }

    pub fn outline(self) -> Outline {
        use Component::*;
        match self {
            Database | VectorDb | Cache => Outline::Cylinder,
            Queue => Outline::Pill,
            User => Outline::Person,
            Region | Vpc | Cluster => Outline::Dashed,
            _ => Outline::Box,
        }
    }

    pub fn color(self) -> Color32 {
        use Component::*;
        match self {
            User | Client => Color32::from_rgb(0x5b, 0x6b, 0x7f),
            Service => Color32::from_rgb(0x2f, 0x6f, 0xd6),
            ApiGateway => Color32::from_rgb(0x4f, 0x46, 0xe5),
            LoadBalancer => Color32::from_rgb(0x0e, 0x84, 0x8a),
            Cdn => Color32::from_rgb(0x02, 0x84, 0xc7),
            Function => Color32::from_rgb(0xe0, 0x7a, 0x1f),
            Database => Color32::from_rgb(0x2e, 0x8b, 0x57),
            Cache => Color32::from_rgb(0xd1, 0x4b, 0x3d),
            Queue => Color32::from_rgb(0xc2, 0x3b, 0x80),
            Storage => Color32::from_rgb(0x3f, 0x9a, 0x3f),
            Llm | Agent => Color32::from_rgb(0x7b, 0x4d, 0xd6),
            VectorDb | Embeddings => Color32::from_rgb(0x8e, 0x44, 0xad),
            Tool => Color32::from_rgb(0x6a, 0x5a, 0xcd),
            Region => Color32::from_rgb(0x88, 0x88, 0x88),
            Vpc => Color32::from_rgb(0x2f, 0x6f, 0xd6),
            Cluster => Color32::from_rgb(0x0d, 0x94, 0x88),
        }
    }

    pub fn default_size(self) -> [f32; 2] {
        if self.is_container() {
            [420.0, 280.0]
        } else if self == Component::User {
            [90.0, 100.0]
        } else {
            [150.0, 70.0]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Component;

    #[test]
    fn every_glyph_renders() {
        for c in Component::ALL {
            let img = crate::icons::rasterize(c.glyph_svg().as_bytes(), 32).expect("glyph parses");
            let ink = img.pixels().iter().filter(|p| p.a() > 0).count();
            assert!(ink > 40, "{c:?} glyph is nearly empty ({ink} px)");
        }
    }
}
