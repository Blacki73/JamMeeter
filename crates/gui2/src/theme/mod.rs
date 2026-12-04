//! Themes (docs/PlanThemes.md): der aktive Farbsatz und das daraus
//! abgeleitete iced-Theme.
//!
//! Das aktive Theme ist ein globaler Wert: Die Farben werden in hunderten
//! Style-Funktionen gebraucht, die keinen Zugriff auf `App` haben. Gesetzt
//! wird er nur auf dem GUI-Thread (`set`), gelesen über `t()`.

pub mod presets;
pub mod tokens;

use std::sync::RwLock;

use iced::Theme;

pub use tokens::{alpha, Tokens, DARK_AMBER};

static CURRENT: RwLock<&'static Tokens> = RwLock::new(&DARK_AMBER);
/// Kennung des aktiven Themes (leer = Standard).
static CURRENT_ID: RwLock<String> = RwLock::new(String::new());

/// Kennung des Standard-Themes.
pub const DEFAULT_ID: &str = "dark-amber";

/// Der aktive Farbsatz.
pub fn t() -> &'static Tokens {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

/// Setzt den aktiven Farbsatz (GUI-Thread).
pub fn set(tokens: &'static Tokens) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = tokens;
}

/// Setzt das Theme mit Kennung `id`; unbekannt → Dark Amber. Gibt die
/// tatsächlich gesetzte Kennung zurück.
pub fn select(id: &str) -> &'static str {
    match presets::by_id(id) {
        Some(b) => {
            set(b.tokens);
            set_id(b.id);
            b.id
        }
        None => {
            tracing::warn!("Theme {id:?} unbekannt, nehme Dark Amber");
            set(&DARK_AMBER);
            set_id(DEFAULT_ID);
            DEFAULT_ID
        }
    }
}

fn set_id(id: &str) {
    *CURRENT_ID.write().unwrap_or_else(|e| e.into_inner()) = id.to_string();
}

/// Kennung des aktiven Themes.
pub fn current_id() -> String {
    let id = CURRENT_ID.read().unwrap_or_else(|e| e.into_inner()).clone();
    if id.is_empty() { DEFAULT_ID.to_string() } else { id }
}

/// Theme vor dem ersten Frame (kein Aufblitzen): das gespeicherte aus
/// `window.json`; `LM_THEME=<id>` übersteuert es für Tests und Screenshots,
/// ohne es zu speichern.
pub fn apply_startup(saved: &str) {
    let id = std::env::var("LM_THEME").unwrap_or_else(|_| saved.to_string());
    select(&id);
}

/// iced-Theme aus dem aktiven Farbsatz: Auswahllisten, Scrollbalken,
/// Toggler und Texteingaben ohne eigenen Stil folgen damit dem Theme.
pub fn mixer_theme() -> Theme {
    let t = t();
    let palette = iced::theme::Palette {
        background: t.base_bg,
        text: t.base_text,
        primary: t.accent,
        success: t.base_success,
        warning: t.base_warning,
        danger: t.base_danger,
    };
    Theme::custom("LinuxMeeter", palette)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Einziger Test, der das globale Theme verändert.
    #[test]
    fn select_falls_back_to_dark_amber() {
        assert_eq!(select("light"), "light");
        assert_eq!(*t(), presets::LIGHT);
        assert_eq!(current_id(), "light");
        assert_eq!(select("purple-haze"), DEFAULT_ID);
        assert_eq!(*t(), DARK_AMBER);
        assert_eq!(current_id(), DEFAULT_ID);
    }
}
