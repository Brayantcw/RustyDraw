//! Renders assets/icon.svg into a macOS .iconset folder (all the sizes iconutil wants).
//! Used by scripts/bundle.sh:  cargo run --release --example app_icon -- <icon.svg> <out.iconset>

use resvg::{tiny_skia, usvg};

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(svg), Some(out)) = (args.next(), args.next()) else {
        eprintln!("usage: app_icon <icon.svg> <out.iconset>");
        std::process::exit(2);
    };
    let data = std::fs::read(&svg).expect("read svg");
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default(), &usvg::Resolvers::default()).expect("parse svg");
    std::fs::create_dir_all(&out).expect("create iconset folder");
    for base in [16u32, 32, 128, 256, 512] {
        for scale in [1u32, 2] {
            let px = base * scale;
            let mut pm = tiny_skia::Pixmap::new(px, px).expect("pixmap");
            let s = px as f32 / tree.size().width();
            resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
            let name = if scale == 1 { format!("icon_{base}x{base}.png") } else { format!("icon_{base}x{base}@2x.png") };
            pm.save_png(std::path::Path::new(&out).join(name)).expect("write png");
        }
    }
}
