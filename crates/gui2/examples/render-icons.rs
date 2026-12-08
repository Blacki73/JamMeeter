//! Programmsymbole aus `Assets/Icon.svg` rendern (`make icons`): die PNGs in
//! `packaging/icons/`, die `packaging/stage.sh` installiert (Starter,
//! Fensterliste, .deb, AppImage, PKGBUILD).
//!
//! usage: render-icons <in.svg> <out dir>

use resvg::{tiny_skia, usvg};

/// Dateiname und Kantenlänge, wie stage.sh sie erwartet.
const OUTPUTS: [(&str, u32); 3] = [("icon.png", 512), ("128x128.png", 128), ("32x32.png", 32)];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, svg, dir] = args.as_slice() else {
        eprintln!("usage: render-icons <in.svg> <out dir>");
        std::process::exit(2);
    };
    let fail = |what: String| -> ! {
        eprintln!("render-icons: {what}");
        std::process::exit(1);
    };
    let data = std::fs::read(svg).unwrap_or_else(|e| fail(format!("{svg}: {e}")));
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).unwrap_or_else(|e| fail(format!("{svg}: {e}")));
    std::fs::create_dir_all(dir).unwrap_or_else(|e| fail(format!("{dir}: {e}")));
    let view = tree.size();
    for (name, size) in OUTPUTS {
        let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("size > 0");
        // Eingepasst und zentriert, durchsichtiger Grund.
        let scale = size as f32 / view.width().max(view.height());
        let (dx, dy) = ((size as f32 - view.width() * scale) / 2.0, (size as f32 - view.height() * scale) / 2.0);
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy), &mut pixmap.as_mut());
        let out = std::path::Path::new(dir).join(name);
        pixmap.save_png(&out).unwrap_or_else(|e| fail(format!("{}: {e}", out.display())));
        println!("  {} ({size}×{size})", out.display());
    }
}
