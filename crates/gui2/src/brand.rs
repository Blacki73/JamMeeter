//! Logo und Symbole (Vorlagen in `Assets/`, einfarbig im Markenorange).
//!
//! In der Oberfläche werden sie in der Theme-Rolle `logo` eingefärbt, wie
//! jede andere Farbe; das Tray-Symbol rendert `services::tray` selbst.

use std::sync::LazyLock;

use iced::widget::svg::{self, Svg};

/// Messinstrument plus „jam|“: links in der Titelleiste, dahinter „Meeter“.
pub const TITLEBAR_LOGO: &[u8] = include_bytes!("../../../Assets/TitlebarLogo.svg");
/// Messinstrument plus „jam“ (About).
pub const LOGO: &[u8] = include_bytes!("../../../Assets/Logo.svg");
/// Infobereich-Symbol (`services::tray`).
pub const TASK_ICON: &[u8] = include_bytes!("../../../Assets/Taskicon.svg");
/// Die Füllfarbe aller Vorlagen; das Tray-Symbol ersetzt sie für hell/dunkel.
pub const SVG_ORANGE: &str = "#fb6125";

/// Breite / Höhe der Titelleisten-Vorlage (viewBox 103,02 × 37,81).
pub const TITLEBAR_ASPECT: f32 = 103.022 / 37.81;
/// Breite / Höhe von `Logo.svg` (viewBox 99,75 × 37,81).
pub const LOGO_ASPECT: f32 = 99.748 / 37.81;

static TITLEBAR_HANDLE: LazyLock<svg::Handle> = LazyLock::new(|| svg::Handle::from_memory(TITLEBAR_LOGO));
static LOGO_HANDLE: LazyLock<svg::Handle> = LazyLock::new(|| svg::Handle::from_memory(LOGO));

fn tinted<'a>(handle: &svg::Handle, height: f32, aspect: f32) -> Svg<'a> {
    iced::widget::svg(handle.clone())
        .height(height)
        .width(height * aspect)
        .style(|_, _| svg::Style { color: Some(crate::theme::t().logo) })
}

/// Titelleisten-Logo („jam|“) in `height` Pixeln Höhe.
pub fn titlebar_logo<'a>(height: f32) -> Svg<'a> {
    tinted(&TITLEBAR_HANDLE, height, TITLEBAR_ASPECT)
}

/// Logo („jam“) in `height` Pixeln Höhe.
pub fn logo<'a>(height: f32) -> Svg<'a> {
    tinted(&LOGO_HANDLE, height, LOGO_ASPECT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_is_one_orange_and_the_aspects_match() {
        for (name, svg) in [("TitlebarLogo", TITLEBAR_LOGO), ("Logo", LOGO), ("Taskicon", TASK_ICON)] {
            let text = std::str::from_utf8(svg).unwrap().to_lowercase();
            let fills: std::collections::BTreeSet<&str> = text
                .match_indices("fill=\"")
                .map(|(i, m)| &text[i + m.len()..i + m.len() + text[i + m.len()..].find('"').unwrap()])
                .filter(|f| *f != "none")
                .collect();
            assert_eq!(fills.into_iter().collect::<Vec<_>>(), [SVG_ORANGE], "{name}: tinting needs a single fill color");
        }
        let view_box = |svg: &[u8]| -> f32 {
            let text = std::str::from_utf8(svg).unwrap();
            let i = text.find("viewBox=\"").unwrap() + 9;
            let v: Vec<f32> = text[i..i + text[i..].find('"').unwrap()].split(' ').map(|n| n.parse().unwrap()).collect();
            v[2] / v[3]
        };
        assert!((view_box(TITLEBAR_LOGO) - TITLEBAR_ASPECT).abs() < 1e-3);
        assert!((view_box(LOGO) - LOGO_ASPECT).abs() < 1e-3);
    }
}
