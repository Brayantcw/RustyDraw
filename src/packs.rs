//! Official icon packs (AWS, Azure, Google Cloud, Kubernetes), downloaded on request into
//! `~/Library/Application Support/RustyDraw/packs/<Provider>`.
//!
//! The packs are not bundled with the app: their licenses allow using the icons in
//! architecture diagrams, not redistributing them, so each user downloads them from
//! the provider. Downloads use the system `curl` and `ditto`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Provider {
    Aws,
    Azure,
    Gcp,
    K8s,
}

impl Provider {
    pub const ALL: [Provider; 4] = [Provider::Aws, Provider::Azure, Provider::Gcp, Provider::K8s];

    /// Also the pack's folder and library name.
    pub fn name(self) -> &'static str {
        match self {
            Provider::Aws => "AWS",
            Provider::Azure => "Azure",
            Provider::Gcp => "Google Cloud",
            Provider::K8s => "Kubernetes",
        }
    }

    pub fn urls(self) -> &'static [&'static str] {
        match self {
            Provider::Aws => &["https://d1.awsstatic.com/onedam/marketing-channels/website/public/shared/architecture-icon-release/Icon-package_07312026.5846e92413caa21490223536cc97f1269e44fa92.zip"],
            Provider::Azure => &["https://arch-center.azureedge.net/icons/Azure_Public_Service_Icons_V25.zip"],
            Provider::Gcp => &[
                "https://services.google.com/fh/files/misc/core-products-icons.zip",
                "https://services.google.com/fh/files/misc/category-icons.zip",
            ],
            // Single SVG files, listed in K8S_ICONS.
            Provider::K8s => &[],
        }
    }

    /// The official page, with the terms and the newest download if the link above moves.
    pub fn page(self) -> &'static str {
        match self {
            Provider::Aws => "https://aws.amazon.com/architecture/icons/",
            Provider::Azure => "https://learn.microsoft.com/azure/architecture/icons/",
            Provider::Gcp => "https://cloud.google.com/icons",
            Provider::K8s => "https://github.com/kubernetes/community/tree/master/icons",
        }
    }

    pub fn size(self) -> &'static str {
        match self {
            Provider::Aws => "14 MB",
            Provider::Azure => "1 MB",
            Provider::Gcp => "1.1 MB",
            Provider::K8s => "0.3 MB",
        }
    }

    pub fn terms(self) -> &'static str {
        match self {
            Provider::Aws => "AWS allows customers and partners to use these icons to create architecture diagrams.",
            Provider::Azure => "By downloading you agree to Microsoft's icon terms: use only in architecture diagrams, training materials or documentation.",
            Provider::Gcp => "Google Cloud's official product and category icons.",
            Provider::K8s => "The Kubernetes project's official icons (Apache-2.0): resources, infrastructure and control plane.",
        }
    }
}

const K8S_BASE: &str = "https://raw.githubusercontent.com/kubernetes/community/master/icons/svg/";

/// Kubernetes icons: path under `K8S_BASE`, category, name. The files are named by
/// kubectl abbreviation, so the names are spelled out here.
const K8S_ICONS: &[(&str, &str, &str)] = &[
    ("resources/unlabeled/pod.svg", "Workloads", "Pod"),
    ("resources/unlabeled/deploy.svg", "Workloads", "Deployment"),
    ("resources/unlabeled/rs.svg", "Workloads", "ReplicaSet"),
    ("resources/unlabeled/sts.svg", "Workloads", "StatefulSet"),
    ("resources/unlabeled/ds.svg", "Workloads", "DaemonSet"),
    ("resources/unlabeled/job.svg", "Workloads", "Job"),
    ("resources/unlabeled/cronjob.svg", "Workloads", "CronJob"),
    ("resources/unlabeled/hpa.svg", "Workloads", "Horizontal Pod Autoscaler"),
    ("resources/unlabeled/vpa.svg", "Workloads", "Vertical Pod Autoscaler"),
    ("resources/unlabeled/svc.svg", "Networking", "Service"),
    ("resources/unlabeled/ing.svg", "Networking", "Ingress"),
    ("resources/unlabeled/ep.svg", "Networking", "Endpoints"),
    ("resources/unlabeled/netpol.svg", "Networking", "Network Policy"),
    ("resources/unlabeled/cm.svg", "Config & Storage", "ConfigMap"),
    ("resources/unlabeled/secret.svg", "Config & Storage", "Secret"),
    ("resources/unlabeled/pv.svg", "Config & Storage", "Persistent Volume"),
    ("resources/unlabeled/pvc.svg", "Config & Storage", "Persistent Volume Claim"),
    ("resources/unlabeled/sc.svg", "Config & Storage", "Storage Class"),
    ("resources/unlabeled/vol.svg", "Config & Storage", "Volume"),
    ("resources/unlabeled/ns.svg", "Cluster", "Namespace"),
    ("resources/unlabeled/quota.svg", "Cluster", "Resource Quota"),
    ("resources/unlabeled/limits.svg", "Cluster", "Limit Range"),
    ("resources/unlabeled/crd.svg", "Cluster", "Custom Resource Definition"),
    ("resources/unlabeled/psp.svg", "Cluster", "Pod Security Policy"),
    ("resources/unlabeled/sa.svg", "Access Control", "Service Account"),
    ("resources/unlabeled/user.svg", "Access Control", "User"),
    ("resources/unlabeled/group.svg", "Access Control", "Group"),
    ("resources/unlabeled/role.svg", "Access Control", "Role"),
    ("resources/unlabeled/rb.svg", "Access Control", "Role Binding"),
    ("resources/unlabeled/c-role.svg", "Access Control", "Cluster Role"),
    ("resources/unlabeled/crb.svg", "Access Control", "Cluster Role Binding"),
    ("infrastructure_components/unlabeled/node.svg", "Infrastructure", "Node"),
    ("infrastructure_components/unlabeled/control-plane.svg", "Infrastructure", "Control Plane"),
    ("infrastructure_components/unlabeled/etcd.svg", "Infrastructure", "etcd"),
    ("infrastructure_components/unlabeled/ca.svg", "Infrastructure", "Certificate Authority"),
    ("control_plane_components/labeled/api.svg", "Control Plane", "API Server"),
    ("control_plane_components/labeled/sched.svg", "Control Plane", "Scheduler"),
    ("control_plane_components/labeled/c-m.svg", "Control Plane", "Controller Manager"),
    ("control_plane_components/labeled/c-c-m.svg", "Control Plane", "Cloud Controller Manager"),
    ("control_plane_components/labeled/kubelet.svg", "Control Plane", "Kubelet"),
    ("control_plane_components/labeled/k-proxy.svg", "Control Plane", "Kube Proxy"),
];

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Working(String),
    Failed(String),
}

#[derive(Default, Clone)]
pub struct Downloads {
    status: Arc<Mutex<HashMap<Provider, Status>>>,
    finished: Arc<Mutex<Vec<(Provider, PathBuf)>>>,
}

pub fn packs_dir() -> PathBuf {
    crate::icons::config_dir().join("packs")
}

impl Downloads {
    pub fn status(&self, p: Provider) -> Option<Status> {
        self.status.lock().ok()?.get(&p).cloned()
    }

    pub fn busy(&self, p: Provider) -> bool {
        matches!(self.status(p), Some(Status::Working(_)))
    }

    /// Packs whose download finished since the last call, with their folders.
    pub fn take_finished(&self) -> Vec<(Provider, PathBuf)> {
        self.finished.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
    }

    /// Starts downloading a pack in the background.
    pub fn start(&self, p: Provider, ctx: &eframe::egui::Context) {
        if self.busy(p) {
            return;
        }
        let (status, finished, ctx) = (self.status.clone(), self.finished.clone(), ctx.clone());
        let set = move |s: Status| {
            if let Ok(mut m) = status.lock() {
                m.insert(p, s);
            }
        };
        set(Status::Working("Starting…".into()));
        std::thread::spawn(move || {
            let result = fetch(p, &|msg: &str| {
                set(Status::Working(msg.to_owned()));
                ctx.request_repaint();
            });
            match result {
                Ok(dir) => {
                    set(Status::Working("Adding to the library…".into()));
                    if let Ok(mut f) = finished.lock() {
                        f.push((p, dir));
                    }
                }
                Err(e) => set(Status::Failed(e)),
            }
            ctx.request_repaint();
        });
    }

    pub fn clear(&self, p: Provider) {
        if let Ok(mut m) = self.status.lock() {
            m.remove(&p);
        }
    }
}

fn run(cmd: &mut Command) -> Result<(), String> {
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("failed").to_owned())
    }
}

/// Downloads and unpacks every zip of a provider into its pack folder.
fn fetch(p: Provider, progress: &dyn Fn(&str)) -> Result<PathBuf, String> {
    let root = packs_dir();
    let dest = root.join(p.name());
    let work = root.join(format!(".download-{}", p.name()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(work.join("out")).map_err(|e| e.to_string())?;

    if p == Provider::K8s {
        progress(&format!("Downloading {} icons…", K8S_ICONS.len()));
        // One curl run fetches every file in parallel, each to `<category>/<name>.svg`.
        let mut cmd = Command::new("curl");
        cmd.args(["-fsSL", "--retry", "2", "--max-time", "300", "--parallel", "--create-dirs"]);
        for (path, category, name) in K8S_ICONS {
            cmd.arg("-o").arg(work.join("out").join(category).join(format!("{name}.svg")));
            cmd.arg(format!("{K8S_BASE}{path}"));
        }
        run(&mut cmd).map_err(|e| format!("Download failed ({e}). Try again, or get the icons from the official page."))?;
    }
    let urls = p.urls();
    for (i, url) in urls.iter().enumerate() {
        progress(&if urls.len() > 1 { format!("Downloading {}/{}…", i + 1, urls.len()) } else { "Downloading…".to_owned() });
        let zip = work.join(format!("{i}.zip"));
        run(Command::new("curl").args(["-fsSL", "--retry", "2", "--max-time", "600", "-o"]).arg(&zip).arg(url))
            .map_err(|e| format!("Download failed ({e}). Try again, or get the pack from the official page."))?;
        progress("Unpacking…");
        run(Command::new("ditto").args(["-x", "-k"]).arg(&zip).arg(work.join("out")))?;
        let _ = std::fs::remove_file(&zip);
    }
    // Some packs ship zips inside the zip.
    for _ in 0..2 {
        let mut inner = Vec::new();
        find_zips(&work.join("out"), &mut inner);
        if inner.is_empty() {
            break;
        }
        for z in inner {
            let target = z.with_extension("");
            run(Command::new("ditto").args(["-x", "-k"]).arg(&z).arg(&target))?;
            let _ = std::fs::remove_file(&z);
        }
    }
    let _ = std::fs::remove_dir_all(&dest);
    std::fs::rename(work.join("out"), &dest).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(dest)
}

fn find_zips(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            find_zips(&p, out);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")) {
            out.push(p);
        }
    }
}
