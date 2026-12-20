//! Icon packs (official AWS, Azure, GCP… icon folders the user imports) and the
//! texture cache that turns SVG/PNG icons into images egui can draw.

use base64::Engine;
use eframe::egui::{self, ColorImage, TextureHandle, TextureId, TextureOptions};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// How many icons may be rasterized per frame, so scrolling a big pack stays smooth.
const PER_FRAME: usize = 10;
const PREVIEW_LIMIT: usize = 256;
const ASSET_LIMIT: usize = 64;

#[derive(Default)]
struct TextureCache {
    entries: HashMap<String, (Option<TextureHandle>, u64)>,
    frame: u64,
}

impl TextureCache {
    fn begin_frame(&mut self, limit: usize) {
        if self.entries.len() > limit {
            self.entries.retain(|_, (_, last_seen)| *last_seen == self.frame);
        }
        self.frame = self.frame.wrapping_add(1);
    }

    fn texture(&mut self, ctx: &egui::Context, key: &str, px: u32, budget: &mut usize, load: impl FnOnce() -> Option<Vec<u8>>) -> Option<TextureId> {
        if let Some((texture, last_seen)) = self.entries.get_mut(key) {
            *last_seen = self.frame;
            return texture.as_ref().map(TextureHandle::id);
        }
        if *budget == 0 {
            ctx.request_repaint();
            return None;
        }
        *budget -= 1;
        let texture = load()
            .and_then(|bytes| rasterize(&bytes, px))
            .map(|img| ctx.load_texture(key, img, TextureOptions::LINEAR));
        let id = texture.as_ref().map(TextureHandle::id);
        self.entries.insert(key.to_owned(), (texture, self.frame));
        id
    }
}

#[derive(Clone, Debug)]
pub struct IconEntry {
    /// `pack/relative/path.svg`; also the asset key inside documents.
    pub key: String,
    pub name: String,
    pub category: String,
    pub pack: String,
    pub path: PathBuf,
    search: String,
}

#[derive(Default)]
pub struct IconLibrary {
    pub folders: Vec<PathBuf>,
    pub entries: Vec<IconEntry>,
    previews: TextureCache,
    assets: TextureCache,
    budget: usize,
}

/// System fonts for SVG text, loaded once on first use.
pub fn fonts() -> &'static resvg::usvg::FontdbResolver {
    static FONTS: OnceLock<resvg::usvg::FontdbResolver> = OnceLock::new();
    FONTS.get_or_init(resvg::usvg::FontdbResolver::system)
}

pub fn config_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join("Library/Application Support/RustyDraw")
}

impl IconLibrary {
    pub fn load() -> Self {
        let mut lib = Self::default();
        if let Ok(s) = std::fs::read_to_string(config_dir().join("library.json"))
            && let Ok(folders) = serde_json::from_str::<Vec<PathBuf>>(&s)
        {
            for f in folders {
                lib.scan(&f);
                lib.folders.push(f);
            }
        }
        lib
    }

    fn save_config(&self) {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(json) = serde_json::to_string_pretty(&self.folders) {
            let _ = std::fs::write(dir.join("library.json"), json);
        }
    }

    pub fn packs(&self) -> Vec<String> {
        let mut packs = Vec::new();
        for entry in &self.entries {
            if packs.last() != Some(&entry.pack) {
                packs.push(entry.pack.clone());
            }
        }
        packs
    }

    /// Adds a folder of icons; returns how many icons it brought.
    pub fn import_folder(&mut self, folder: PathBuf) -> usize {
        if self.folders.contains(&folder) {
            return 0;
        }
        let n = self.scan(&folder);
        if n > 0 {
            self.folders.push(folder);
            self.save_config();
        }
        n
    }

    /// Adds or refreshes a folder (e.g. a pack that was just downloaded again).
    pub fn reimport_folder(&mut self, folder: PathBuf) -> usize {
        let n = self.scan(&folder);
        if !self.folders.contains(&folder) {
            self.folders.push(folder);
        }
        self.save_config();
        n
    }

    pub fn has_pack(&self, pack: &str) -> bool {
        self.entries.iter().any(|e| e.pack == pack)
    }

    pub fn remove_pack(&mut self, pack: &str) {
        self.entries.retain(|e| e.pack != pack);
        self.folders.retain(|f| pack_name(f) != pack);
        self.save_config();
    }

    fn scan(&mut self, folder: &Path) -> usize {
        let pack = pack_name(folder);
        let mut files = Vec::new();
        walk(folder, &mut files, 0);
        // Packs ship each icon in several sizes, themes and formats: keep the
        // largest light one, preferring SVG.
        let mut best: HashMap<String, (u32, PathBuf, String, String)> = HashMap::new();
        for f in files {
            let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if stem.contains("_Dark") || stem.to_lowercase().ends_with("-dark") || stem.starts_with('.') {
                continue;
            }
            let (name, category) = describe(&f, folder);
            let k = format!("{category}/{}", norm(&name));
            let is_svg = f.extension().is_some_and(|x| x.eq_ignore_ascii_case("svg"));
            let rank = split_size(&stem).1.max(path_size(&f)) * 2 + is_svg as u32;
            if best.get(&k).is_none_or(|(r, ..)| rank > *r) {
                best.insert(k, (rank, f, name, category));
            }
        }
        let mut added: Vec<IconEntry> = best
            .into_values()
            .map(|(_, path, name, category)| {
                let rel = path.strip_prefix(folder).unwrap_or(&path).to_string_lossy().into_owned();
                let search = format!("{} {} {}", name, category, pack).to_lowercase();
                IconEntry { key: format!("{pack}/{rel}"), name, category, pack: pack.clone(), path, search }
            })
            .collect();
        added.sort_by(|a, b| a.category.cmp(&b.category).then(a.name.cmp(&b.name)));
        let n = added.len();
        self.entries.retain(|e| e.pack != pack);
        self.entries.extend(added);
        n
    }

    pub fn search(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        (0..self.entries.len()).filter(|&i| words.iter().all(|w| self.entries[i].search.contains(w))).collect()
    }

    pub fn begin_frame(&mut self) {
        self.budget = PER_FRAME;
        self.previews.begin_frame(PREVIEW_LIMIT);
        self.assets.begin_frame(ASSET_LIMIT);
    }

    /// Texture for an icon file in the library, rasterized on first use.
    pub fn texture_for_file(&mut self, ctx: &egui::Context, entry: &IconEntry) -> Option<TextureId> {
        self.previews.texture(ctx, &entry.key, 96, &mut self.budget, || std::fs::read(&entry.path).ok())
    }

    /// Texture for an icon embedded in a document.
    pub fn texture_for_asset(&mut self, ctx: &egui::Context, key: &str, data_uri: &str) -> Option<TextureId> {
        self.assets.texture(ctx, key, 256, &mut self.budget, || decode_data_uri(data_uri))
    }
}

/// Reads an icon file and wraps it as a `data:` URI for embedding.
pub fn file_to_data_uri(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let mime = if is_svg(&bytes) { "image/svg+xml" } else { "image/png" };
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

pub fn decode_data_uri(uri: &str) -> Option<Vec<u8>> {
    let (_, b64) = uri.split_once(";base64,")?;
    base64::engine::general_purpose::STANDARD.decode(b64).ok()
}

fn is_svg(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_lowercase();
    head.contains("<svg") || head.contains("<?xml")
}

/// Renders SVG or PNG bytes to an image whose longer side is `px`.
pub fn rasterize(bytes: &[u8], px: u32) -> Option<ColorImage> {
    use resvg::tiny_skia;
    let pixmap = if is_svg(bytes) {
        let opts = resvg::usvg::Options::default();
        let res = resvg::usvg::Resolvers { font: fonts(), ..Default::default() };
        let tree = resvg::usvg::Tree::from_data(bytes, &opts, &res).ok()?;
        let size = tree.size();
        let scale = px as f32 / size.width().max(size.height());
        let w = (size.width() * scale).ceil().max(1.0) as u32;
        let h = (size.height() * scale).ceil().max(1.0) as u32;
        let mut pm = tiny_skia::Pixmap::new(w, h)?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
        pm
    } else {
        tiny_skia::Pixmap::decode_png(bytes).ok()?
    };
    Some(ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data()))
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 8 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("__MACOSX")) {
                walk(&p, out, depth + 1);
            }
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("svg") || x.eq_ignore_ascii_case("png")) {
            out.push(p);
        }
    }
}

fn pack_name(folder: &Path) -> String {
    folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Icons".into())
}

/// Splits a trailing size marker: `Arch_Amazon-S3_64` → (`Arch_Amazon-S3`, 64).
fn split_size(stem: &str) -> (String, u32) {
    let mut base = strip_scale(stem).trim_end_matches("_Light").to_owned();
    if let Some(pos) = base.rfind(['_', '-'])
        && let Ok(n) = base[pos + 1..].parse::<u32>()
        && n <= 512
    {
        base.truncate(pos);
        return (base, n);
    }
    (base, 0)
}

/// Size hinted by a folder name such as `64` or `Arch_64`.
fn path_size(p: &Path) -> u32 {
    p.parent()
        .and_then(|d| d.file_name())
        .map(|n| n.to_string_lossy().rsplit(['_', '-', ' ']).next().and_then(|s| s.parse().ok()).unwrap_or(0))
        .unwrap_or(0)
}

/// Lowercase letters and digits only, for comparing names.
fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// Drops a retina marker such as `@5x`.
fn strip_scale(s: &str) -> &str {
    match s.rfind('@') {
        Some(i) if s[i + 1..].trim_end_matches('x').chars().all(|c| c.is_ascii_digit()) && s.ends_with('x') => &s[..i],
        _ => s,
    }
}

/// Folders that only sort files by format, size or theme.
fn is_filing_dir(name: &str) -> bool {
    let lower = name.to_lowercase();
    let rest = pretty_dir(name);
    if rest.is_empty() || rest.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    if ["svg", "png", "light", "dark", "icons"].contains(&lower.as_str()) || lower.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let (base, size) = split_size(name);
    size > 0 && base.len() <= 5
}

/// The display name and category of an icon file.
/// A folder named like the icon (e.g. `Compute Engine/SVG/ComputeEngine-512-color.svg`)
/// gives the nicer name; the next meaningful folder up is the category.
fn describe(file: &Path, root: &Path) -> (String, String) {
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut name = pretty_name(&stem);
    let mut category = String::new();
    let mut d = file.parent();
    while let Some(cur) = d {
        if cur == root || !cur.starts_with(root) {
            break;
        }
        let dir = cur.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        d = cur.parent();
        if is_filing_dir(&dir) {
            continue;
        }
        let pretty = pretty_dir(&dir);
        if norm(&pretty) == norm(&name) {
            name = pretty;
            continue;
        }
        category = category_title(&dir);
        break;
    }
    (name, category)
}

/// Words of a file or folder name without vendor prefixes, sizes and style suffixes.
fn words(s: &str, noise: &[&str]) -> String {
    let mut s = strip_scale(s).to_owned();
    for prefix in ["Arch-Category_", "Arch-Group_", "Arch_", "Res_"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.to_owned();
        }
    }
    // Azure: "10021-icon-service-Virtual-Machine"
    if let Some(pos) = s.find("-icon-service-") {
        s = s[pos + "-icon-service-".len()..].to_owned();
    }
    let mut w: Vec<String> = s.replace(['_', '-'], " ").split_whitespace().map(str::to_owned).collect();
    while w.len() > 1 {
        let last = w.last().unwrap().to_lowercase();
        if last.chars().all(|c| c.is_ascii_digit()) || noise.contains(&last.as_str()) {
            w.pop();
        } else {
            break;
        }
    }
    w.join(" ")
}

/// `Arch_Amazon-Simple-Storage-Service_64` → `Amazon Simple Storage Service`.
pub fn pretty_name(stem: &str) -> String {
    words(stem, &["color", "rgb", "mono", "light", "dark", "white", "black", "icon"])
}

/// `Architecture-Service-Icons_07312026` → `Architecture Service Icons`.
fn pretty_dir(name: &str) -> String {
    words(name, &[])
}

/// A category title: capitalized words, and friendlier names for Google's folders.
fn category_title(dir: &str) -> String {
    let t = pretty_dir(dir);
    match t.as_str() {
        "Unique Icons" => return "Products".into(),
        "Category Icons" => return "Categories".into(),
        _ => {}
    }
    t.split(' ')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) if w.chars().all(|ch| !ch.is_uppercase()) => f.to_uppercase().chain(c).collect(),
                _ => w.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn texture_pressure_keeps_visible_entries() {
        let mut cache = super::TextureCache::default();
        let ctx = eframe::egui::Context::default();
        let mut budget = 2;
        for key in ["visible", "old"] {
            cache.texture(&ctx, key, 16, &mut budget, || None);
        }
        cache.begin_frame(2);
        cache.texture(&ctx, "visible", 16, &mut budget, || panic!("cache miss"));
        cache.begin_frame(1);
        assert!(cache.entries.contains_key("visible"));
        assert!(!cache.entries.contains_key("old"));
    }

    use super::*;

    #[test]
    fn names_are_cleaned_up() {
        assert_eq!(pretty_name("Arch_Amazon-Simple-Storage-Service_64"), "Amazon Simple Storage Service");
        assert_eq!(pretty_name("10021-icon-service-Virtual-Machine"), "Virtual Machine");
        assert_eq!(pretty_name("Res_Amazon-EC2_Instance_48_Light"), "Amazon EC2 Instance");
        assert_eq!(pretty_name("compute_engine"), "compute engine");
        assert_eq!(pretty_name("ComputeEngine-512-color-rgb"), "ComputeEngine");
        assert_eq!(pretty_dir("Architecture-Service-Icons_07312026"), "Architecture Service Icons");
        assert_eq!(pretty_name("Arch_AWS-Compute-Optimizer_64@5x"), "AWS Compute Optimizer");
        assert!(is_filing_dir("Arch-Category_16"));
        assert_eq!(category_title("ai + machine learning"), "Ai + Machine Learning");
    }

    #[test]
    fn largest_size_wins() {
        let dir = std::env::temp_dir().join(format!("rustydraw-icons-{}", std::process::id()));
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="red"/></svg>"#;
        for size in ["16", "64"] {
            let d = dir.join("AWS").join(format!("Arch_Compute_{size}"));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(format!("Arch_Amazon-EC2_{size}.svg")), svg).unwrap();
        }
        // Google-style layout: product folder, then one folder per format.
        for (fmt, file) in [("SVG", "ComputeEngine-512-color-rgb.svg"), ("PNG", "ComputeEngine-512-color.png")] {
            let d = dir.join("GCP").join("Unique Icons").join("Compute Engine").join(fmt);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(file), svg).unwrap();
        }
        let mut lib = IconLibrary::default();
        assert_eq!(lib.scan(&dir.join("GCP")), 1, "SVG and PNG copies merge");
        assert_eq!(lib.entries[0].name, "Compute Engine");
        assert_eq!(lib.entries[0].category, "Products");
        assert!(lib.entries[0].path.extension().unwrap() == "svg");
        let mut lib = IconLibrary::default();
        assert_eq!(lib.scan(&dir.join("AWS")), 1);
        assert_eq!(lib.entries[0].category, "Compute");
        // Names spelled out by the Kubernetes downloader stay as they are.
        assert_eq!(pretty_name("Persistent Volume Claim"), "Persistent Volume Claim");
        assert_eq!(pretty_name("etcd"), "etcd");
        assert!(lib.entries[0].path.to_string_lossy().contains("_64"));
        assert_eq!(lib.entries[0].name, "Amazon EC2");
        assert!(rasterize(svg.as_bytes(), 32).is_some());
        let uri = file_to_data_uri(&lib.entries[0].path).unwrap();
        assert!(uri.starts_with("data:image/svg+xml;base64,"));
        assert_eq!(decode_data_uri(&uri).unwrap(), svg.as_bytes());
        let _ = std::fs::remove_dir_all(dir);
    }
}


