//! Logo und Symbole (Vorlagen in `Assets/`, im Markenorange `SVG_ORANGE`,
//! dazu ein Leuchtfilter in eigener Farbe).
//!
//! In der Oberfläche wird das Orange durch die Theme-Rolle `logo` ersetzt
//! (im SVG-Text, damit Filter und Schein erhalten bleiben); das Tray-Symbol
//! rendert `services::tray` selbst.

use std::sync::Mutex;

use iced::widget::svg::{self, Svg};

/// Wortmarke „JAM|Meeter“ für die Titelleiste (Instrument, „jam|“ und „Meeter“).
pub const TITLEBAR_LOGO: &[u8] = include_bytes!("../../../Assets/TitlebarLogoText.svg");
/// Messinstrument plus „jam“ (About).
pub const LOGO: &[u8] = include_bytes!("../../../Assets/Logo.svg");
/// Infobereich-Symbol (`services::tray`).
pub const TASK_ICON: &[u8] = include_bytes!("../../../Assets/Taskicon.svg");
/// Die Markenfarbe der Vorlagen; ersetzt durch `logo` bzw. (Tray) hell/dunkel.
pub const SVG_ORANGE: &str = "#fb6125";

/// Breite / Höhe einer Vorlage aus ihrer viewBox.
pub fn aspect(svg: &[u8]) -> f32 {
    let text = String::from_utf8_lossy(svg);
    let Some(i) = text.find("viewBox=\"").map(|i| i + 9) else { return 1.0 };
    let Some(len) = text[i..].find('"') else { return 1.0 };
    let v: Vec<f32> = text[i..i + len].split([' ', ',']).filter(|n| !n.is_empty()).filter_map(|n| n.parse().ok()).collect();
    if v.len() == 4 && v[3] > 0.0 { v[2] / v[3] } else { 1.0 }
}

/// `svg` mit `SVG_ORANGE` durch `color` ersetzt (Groß-/Kleinschreibung egal).
pub fn recolor(svg: &[u8], color: iced::Color) -> String {
    let [r, g, b, _] = color.into_rgba8();
    let hex = format!("#{r:02x}{g:02x}{b:02x}");
    let text = String::from_utf8_lossy(svg);
    let lower = text.to_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (i, _) in lower.match_indices(SVG_ORANGE) {
        out.push_str(&text[last..i]);
        out.push_str(&hex);
        last = i + SVG_ORANGE.len();
    }
    out.push_str(&text[last..]);
    out
}

/// Griff der in `logo` eingefärbten Vorlage, je Theme-Stand einmal gebaut.
fn handle(which: usize, svg: &'static [u8]) -> svg::Handle {
    static CACHE: Mutex<[Option<(u64, svg::Handle)>; 2]> = Mutex::new([None, None]);
    let generation = crate::theme::generation();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    match &cache[which] {
        Some((g, h)) if *g == generation => h.clone(),
        _ => {
            let h = svg::Handle::from_memory(recolor(svg, crate::theme::t().logo).into_bytes());
            cache[which] = Some((generation, h.clone()));
            h
        }
    }
}

fn sized<'a>(handle: svg::Handle, height: f32, svg: &[u8]) -> Svg<'a> {
    iced::widget::svg(handle).height(height).width(height * aspect(svg))
}

/// Titelleisten-Wortmarke („JAM|Meeter“) in `height` Pixeln Höhe.
pub fn titlebar_logo<'a>(height: f32) -> Svg<'a> {
    sized(handle(0, TITLEBAR_LOGO), height, TITLEBAR_LOGO)
}

/// Logo („jam“) in `height` Pixeln Höhe.
pub fn logo<'a>(height: f32) -> Svg<'a> {
    sized(handle(1, LOGO), height, LOGO)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jede Vorlage trägt das Markenorange (sonst färbt `logo` nichts) und ist
    /// eine lesbare SVG; das Einfärben ersetzt jedes Vorkommen.
    #[test]
    fn templates_carry_the_brand_orange_and_recolor() {
        for (name, svg) in [("TitlebarLogoText", TITLEBAR_LOGO), ("Logo", LOGO), ("Taskicon", TASK_ICON)] {
            let text = std::str::from_utf8(svg).unwrap().to_lowercase();
            assert!(text.contains(SVG_ORANGE), "{name}: no brand orange to recolor");
            let out = recolor(svg, iced::Color::from_rgb8(0x12, 0x34, 0x56));
            assert!(!out.to_lowercase().contains(SVG_ORANGE) && out.contains("#123456"), "{name}");
            assert!(resvg::usvg::Tree::from_str(&out, &resvg::usvg::Options::default()).is_ok(), "{name}");
            assert!(aspect(svg) > 0.5, "{name}");
        }
        assert!(aspect(TITLEBAR_LOGO) > 4.0, "wordmark is wide");
    }
}
