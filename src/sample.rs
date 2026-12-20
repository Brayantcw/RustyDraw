//! Example diagrams: a starter RAG service, plus reference architectures from the
//! AWS, Azure and Google Cloud documentation, rebuilt with RustyDraw shapes.
//!
//! The examples use the official icons when that pack is installed (the icons are
//! embedded in the document like any placed icon) and built-in components otherwise.

use crate::components::Component::{self, *};
use crate::icons::{IconLibrary, file_to_data_uri};
use crate::model::{Arrow, Document, End, Id, Kind, Route, Shape, Style};
use eframe::egui::{Rect, pos2, vec2};

pub fn rag_architecture() -> Document {
    let mut d = Document::default();
    let node = |d: &mut Document, c: Component, x: f32, y: f32, w: f32, h: f32, label: &str| -> Id {
        let id = d.alloc_id();
        d.shapes.push(Shape::new(id, Kind::Component(c), Rect::from_min_size(pos2(x, y), vec2(w, h)), label));
        id
    };
    node(&mut d, Vpc, 180.0, 60.0, 720.0, 440.0, "VPC · us-east-1");
    let user = node(&mut d, User, 20.0, 190.0, 90.0, 100.0, "User");
    let api = node(&mut d, ApiGateway, 220.0, 205.0, 150.0, 70.0, "API Gateway");
    let agent = node(&mut d, Agent, 450.0, 205.0, 160.0, 70.0, "RAG Agent");
    let llm = node(&mut d, Llm, 710.0, 110.0, 150.0, 70.0, "LLM");
    let vdb = node(&mut d, VectorDb, 710.0, 250.0, 150.0, 80.0, "Vector DB");
    let emb = node(&mut d, Embeddings, 450.0, 380.0, 160.0, 70.0, "Embeddings");
    let docs = node(&mut d, Storage, 220.0, 380.0, 150.0, 70.0, "Documents");

    let arrow = |d: &mut Document, a: Id, b: Id, label: &str, dashed: bool| {
        let id = d.alloc_id();
        let style = Style { dashed, ..Style::for_arrow() };
        d.arrows.push(Arrow { id, from: End::Shape(a), to: End::Shape(b), label: label.into(), route: Route::Elbow, style });
    };
    arrow(&mut d, user, api, "HTTPS", false);
    arrow(&mut d, api, agent, "REST", false);
    arrow(&mut d, agent, llm, "prompt", false);
    arrow(&mut d, agent, vdb, "top-k search", false);
    arrow(&mut d, docs, emb, "ingest", true);
    arrow(&mut d, emb, vdb, "upsert", true);
    d
}

/// The examples offered in the menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Example {
    Rag,
    AwsServerlessWeb,
    AzureBaselineWeb,
    GcpRag,
}

impl Example {
    pub const ALL: [Example; 4] = [Example::Rag, Example::AwsServerlessWeb, Example::AzureBaselineWeb, Example::GcpRag];

    pub fn title(self) -> &'static str {
        match self {
            Example::Rag => "RAG service (generic)",
            Example::AwsServerlessWeb => "AWS · Serverless web application",
            Example::AzureBaselineWeb => "Azure · Zone-redundant App Service web app",
            Example::GcpRag => "Google Cloud · RAG with Vertex AI & Vector Search",
        }
    }

    /// The pack whose icons the example uses, if any.
    pub fn pack(self) -> Option<&'static str> {
        match self {
            Example::Rag => None,
            Example::AwsServerlessWeb => Some("AWS"),
            Example::AzureBaselineWeb => Some("Azure"),
            Example::GcpRag => Some("Google Cloud"),
        }
    }

    /// The public reference the example follows.
    pub fn source(self) -> Option<&'static str> {
        match self {
            Example::Rag => None,
            Example::AwsServerlessWeb => Some("https://docs.aws.amazon.com/wellarchitected/latest/serverless-applications-lens/web-application.html"),
            Example::AzureBaselineWeb => {
                Some("https://learn.microsoft.com/azure/architecture/web-apps/app-service/architectures/baseline-zone-redundant")
            }
            Example::GcpRag => Some("https://cloud.google.com/architecture/gen-ai-rag-vertex-ai-vector-search"),
        }
    }

    pub fn build(self, lib: &IconLibrary) -> Document {
        match self {
            Example::Rag => rag_architecture(),
            Example::AwsServerlessWeb => aws_serverless_web(lib),
            Example::AzureBaselineWeb => azure_baseline_web(lib),
            Example::GcpRag => gcp_rag(lib),
        }
    }
}

/// Builds a diagram from icons of one pack, falling back to built-in components.
struct Builder<'a> {
    doc: Document,
    lib: &'a IconLibrary,
    pack: &'a str,
}

impl<'a> Builder<'a> {
    fn new(lib: &'a IconLibrary, pack: &'a str) -> Self {
        Self { doc: Document::default(), lib, pack }
    }

    /// A boundary box. `look` tweaks its style (color, dashes…).
    fn group(&mut self, c: Component, label: &str, min: [f32; 2], max: [f32; 2], look: impl Fn(&mut Style)) -> Id {
        let id = self.doc.alloc_id();
        let mut s = Shape::new(id, Kind::Component(c), Rect::from_min_max(pos2(min[0], min[1]), pos2(max[0], max[1])), label);
        look(&mut s.style);
        self.doc.shapes.push(s);
        id
    }

    /// A service centered at `at`: the pack's icon named `icon` ("Name" or "Name|Category"),
    /// or the built-in `fallback` component when the pack or the icon is missing.
    fn node(&mut self, at: [f32; 2], icon: &str, fallback: Component, label: &str) -> Id {
        let (name, category) = icon.split_once('|').unwrap_or((icon, ""));
        let entry = self
            .lib
            .entries
            .iter()
            .filter(|e| e.pack == self.pack && e.name.eq_ignore_ascii_case(name))
            .max_by_key(|e| !category.is_empty() && e.category.eq_ignore_ascii_case(category));
        let id = self.doc.alloc_id();
        let center = pos2(at[0], at[1]);
        if let Some(e) = entry
            && let Some(data) = self.doc.assets.get(&e.key).cloned().or_else(|| file_to_data_uri(&e.path).map(Into::into))
        {
            let mut s = Shape::new(id, Kind::Icon, Rect::from_center_size(center, vec2(64.0, 64.0)), label);
            s.icon = Some(e.key.clone());
            self.doc.assets.insert(e.key.clone(), data);
            self.doc.shapes.push(s);
        } else {
            let [w, h] = fallback.default_size();
            self.doc.shapes.push(Shape::new(id, Kind::Component(fallback), Rect::from_center_size(center, vec2(w, h)), label));
        }
        id
    }

    fn arrow(&mut self, a: Id, b: Id, label: &str, dashed: bool) -> Id {
        let id = self.doc.alloc_id();
        let style = Style { dashed, ..Style::for_arrow() };
        self.doc.arrows.push(Arrow { id, from: End::Shape(a), to: End::Shape(b), label: label.into(), route: Route::Elbow, style });
        id
    }

    /// A small note, e.g. the reference the diagram follows.
    fn note(&mut self, at: [f32; 2], text: &str) {
        let id = self.doc.alloc_id();
        let mut s = Shape::new(id, Kind::Text, Rect::from_min_size(pos2(at[0], at[1]), vec2(520.0, 24.0)), text);
        s.style.font_size = 14.0;
        s.style.stroke = [0x86, 0x86, 0x90, 255];
        self.doc.shapes.push(s);
    }
}

fn boundary(stroke: [u8; 4], dashed: bool) -> impl Fn(&mut Style) {
    move |s: &mut Style| {
        s.stroke = stroke;
        s.fill = [stroke[0], stroke[1], stroke[2], 10];
        s.dashed = dashed;
        s.sharp = true;
    }
}

/// AWS Well-Architected Serverless Applications Lens, "Web application" scenario:
/// static assets from S3 through CloudFront, sign-in with Cognito user pools,
/// a REST API on API Gateway backed by Lambda and DynamoDB.
pub fn aws_serverless_web(lib: &IconLibrary) -> Document {
    let mut b = Builder::new(lib, "AWS");
    b.group(Region, "AWS Cloud", [210.0, 90.0], [930.0, 580.0], boundary([0x23, 0x2f, 0x3e, 255], false));
    let users = b.node([90.0, 335.0], "Users", User, "Users");
    let cdn = b.node([340.0, 190.0], "Amazon CloudFront", Cdn, "Amazon CloudFront");
    let s3 = b.node([580.0, 190.0], "Amazon Simple Storage Service", Storage, "Amazon S3 · static web assets");
    let cognito = b.node([340.0, 335.0], "Amazon Cognito", Service, "Amazon Cognito user pools");
    let api = b.node([340.0, 480.0], "Amazon API Gateway", ApiGateway, "Amazon API Gateway");
    let lambda = b.node([580.0, 480.0], "AWS Lambda", Function, "AWS Lambda · CRUD");
    let ddb = b.node([820.0, 480.0], "Amazon DynamoDB", Database, "Amazon DynamoDB");
    b.arrow(users, cdn, "HTTPS", false);
    b.arrow(cdn, s3, "HTML / JS / CSS", false);
    b.arrow(users, cognito, "sign in", false);
    b.arrow(users, api, "REST + token", false);
    b.arrow(api, cognito, "authorize", true);
    b.arrow(api, lambda, "invoke", false);
    b.arrow(lambda, ddb, "read / write", false);
    b.note([210.0, 600.0], "After: AWS Well-Architected, Serverless Applications Lens · Web application");
    b.doc
}

/// Azure Architecture Center, "Baseline highly available zone-redundant web application":
/// Application Gateway with WAF in front of a zone-redundant App Service, which reaches
/// SQL Database, Key Vault and Storage through private endpoints in the virtual network.
pub fn azure_baseline_web(lib: &IconLibrary) -> Document {
    let mut b = Builder::new(lib, "Azure");
    let azure = [0x00, 0x78, 0xd4, 255];
    let subnet = [0x5b, 0x6b, 0x7f, 255];
    b.group(Region, "Azure region · zone-redundant (3 availability zones)", [200.0, 30.0], [1430.0, 850.0], boundary(azure, true));
    b.group(Vpc, "Virtual network · 10.0.0.0/16", [230.0, 90.0], [1110.0, 620.0], boundary(azure, false));
    b.group(Region, "GatewaySubnet", [255.0, 275.0], [475.0, 470.0], boundary(subnet, true));
    b.group(Region, "AppServiceSubnet", [510.0, 275.0], [830.0, 470.0], boundary(subnet, true));
    b.group(Region, "PrivateEndpointsSubnet", [845.0, 140.0], [1085.0, 590.0], boundary(subnet, true));

    let user = b.node([90.0, 345.0], "", User, "User");
    let appgw = b.node([365.0, 345.0], "Application Gateways", LoadBalancer, "Application Gateway · WAF");
    let app = b.node([725.0, 345.0], "App Services|Compute", Service, "App Service · zone-redundant");
    let pe_sql = b.node([965.0, 235.0], "Private Endpoints", Service, "Private endpoint");
    let pe_kv = b.node([965.0, 345.0], "Private Endpoints", Service, "Private endpoint");
    let pe_st = b.node([965.0, 485.0], "Private Endpoints", Service, "Private endpoint");
    let sql = b.node([1290.0, 235.0], "SQL Database", Database, "Azure SQL Database");
    let kv = b.node([1290.0, 345.0], "Key Vaults", Tool, "Key Vault · secrets & TLS cert");
    let st = b.node([1290.0, 485.0], "Storage Accounts", Storage, "Storage · deployment packages");
    b.node([365.0, 730.0], "DNS Zones", Cdn, "Private DNS zones · linked to the VNet");
    let insights = b.node([725.0, 730.0], "Application Insights|Monitor", Service, "Application Insights");
    let monitor = b.node([960.0, 730.0], "Monitor|Management + Governance", Service, "Azure Monitor");

    b.arrow(user, appgw, "HTTPS (public IP)", false);
    b.arrow(appgw, app, "HTTPS via private endpoint", false);
    b.arrow(app, pe_sql, "", false);
    b.arrow(app, pe_kv, "", false);
    b.arrow(app, pe_st, "", false);
    b.arrow(pe_sql, sql, "SQL", false);
    b.arrow(pe_kv, kv, "secrets", false);
    b.arrow(pe_st, st, "packages", false);
    b.arrow(app, insights, "telemetry", true);
    b.arrow(insights, monitor, "", true);
    b.note([200.0, 870.0], "After: Azure Architecture Center · Baseline highly available zone-redundant web application");
    b.doc
}

/// Google Cloud Architecture Center, "RAG infrastructure for generative AI using Vertex AI
/// and Vector Search": a data-ingestion subsystem that embeds uploaded documents into a
/// Vector Search index, and a serving subsystem that grounds Gemini answers with it.
pub fn gcp_rag(lib: &IconLibrary) -> Document {
    let mut b = Builder::new(lib, "Google Cloud");
    let google = [0x42, 0x85, 0xf4, 255];
    let sub = [0x5b, 0x6b, 0x7f, 255];
    b.group(Region, "Google Cloud project", [210.0, 30.0], [1180.0, 690.0], boundary(google, false));
    b.group(Region, "Data ingestion subsystem", [240.0, 80.0], [1150.0, 300.0], boundary(sub, true));
    b.group(Region, "Serving subsystem", [240.0, 430.0], [1150.0, 660.0], boundary(sub, true));

    let uploader = b.node([90.0, 190.0], "", User, "Data engineer");
    let bucket = b.node([350.0, 190.0], "Cloud Storage", Storage, "Cloud Storage · documents");
    let topic = b.node([560.0, 190.0], "", Queue, "Pub/Sub");
    let job = b.node([770.0, 190.0], "Cloud Run", Function, "Cloud Run job · parse & chunk");
    let embed = b.node([1000.0, 190.0], "Vertex AI", Embeddings, "Vertex AI · embeddings");
    let index = b.node([1000.0, 365.0], "", VectorDb, "Vector Search");

    let user = b.node([90.0, 545.0], "", User, "User");
    let front = b.node([350.0, 545.0], "Cloud Run", Client, "Cloud Run · frontend");
    let back = b.node([620.0, 545.0], "Cloud Run", Service, "Cloud Run · backend");
    let gemini = b.node([1000.0, 545.0], "Vertex AI", Llm, "Vertex AI · Gemini");

    b.arrow(uploader, bucket, "upload", false);
    b.arrow(bucket, topic, "object event", true);
    b.arrow(topic, job, "trigger", true);
    b.arrow(job, embed, "chunks", false);
    b.arrow(embed, index, "upsert vectors", false);
    b.arrow(user, front, "prompt", false);
    b.arrow(front, back, "query", false);
    b.arrow(back, index, "similarity search", false);
    b.arrow(back, gemini, "augmented prompt", false);
    b.note([210.0, 710.0], "After: Google Cloud Architecture Center · RAG infrastructure using Vertex AI and Vector Search");
    b.doc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_build_without_packs() {
        let lib = IconLibrary::default();
        for ex in Example::ALL {
            let d = ex.build(&lib);
            assert!(d.shapes.len() >= 6, "{ex:?}");
            assert!(d.assets.is_empty(), "no icons without packs");
            for a in &d.arrows {
                for end in [a.from, a.to] {
                    if let End::Shape(id) = end {
                        assert!(d.shape(id).is_some(), "{ex:?}: arrow to a missing shape");
                    }
                }
            }
            // Every node sits inside the groups drawn around it, so groups carry them.
            let routes = crate::routing::route_all(&d);
            assert_eq!(routes.len(), d.arrows.len());
        }
    }
}

