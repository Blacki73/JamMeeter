//! Themes (docs/PlanThemes.md): der aktive Farbsatz und das daraus
//! abgeleitete iced-Theme.
//!
//! Das aktive Theme ist ein globaler Wert: Die Farben werden in hunderten
//! Style-Funktionen gebraucht, die keinen Zugriff auf `App` haben. Gesetzt
//! wird er nur auf dem GUI-Thread (`set`), gelesen über `t()`.

pub mod presets;
pub mod shapes;
pub mod user;
pub mod tokens;

use std::sync::RwLock;

use iced::Theme;

pub use shapes::{Shapes, SHAPES_DEFAULT};
pub use tokens::{alpha, Tokens, DARK_AMBER};

static CURRENT: RwLock<&'static Tokens> = RwLock::new(&DARK_AMBER);
static CURRENT_SHAPES: RwLock<&'static Shapes> = RwLock::new(&SHAPES_DEFAULT);
/// Kennung des aktiven Themes (leer = Standard).
static CURRENT_ID: RwLock<String> = RwLock::new(String::new());
/// Zuletzt gelesene eigene Themes (`user::scan`).
static USER: RwLock<Vec<user::UserTheme>> = RwLock::new(Vec::new());

/// Kennung des Standard-Themes.
pub const DEFAULT_ID: &str = "dark-amber";

/// Der aktive Farbsatz.
pub fn t() -> &'static Tokens {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

/// Der aktive Formsatz.
pub fn s() -> &'static Shapes {
    *CURRENT_SHAPES.read().unwrap_or_else(|e| e.into_inner())
}

/// Setzt Farb- und Formsatz (GUI-Thread).
pub fn set(tokens: &'static Tokens, shapes: &'static Shapes) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = tokens;
    *CURRENT_SHAPES.write().unwrap_or_else(|e| e.into_inner()) = shapes;
}

/// Setzt das Theme mit Kennung `id` (eingebaut oder `user:…`); unbekannt
/// oder nicht lesbar → Dark Amber. Gibt die tatsächlich gesetzte Kennung
/// zurück.
pub fn select(id: &str) -> String {
    if let Some(b) = presets::by_id(id) {
        set(b.tokens, b.shapes);
        set_id(b.id);
        return b.id.to_string();
    }
    let found = USER
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|u| u.id == id)
        .and_then(|u| u.tokens.map(|t| (t, u.shapes)));
    if let Some((tokens, shapes)) = found {
        set(tokens, shapes);
        set_id(id);
        return id.to_string();
    }
    tracing::warn!("Theme {id:?} unbekannt oder nicht lesbar, nehme Dark Amber");
    set(&DARK_AMBER, &SHAPES_DEFAULT);
    set_id(DEFAULT_ID);
    DEFAULT_ID.to_string()
}

/// Liest die eigenen Themes neu (Start, Reiter geöffnet, RELOAD). Ist ein
/// eigenes Theme aktiv, gilt danach sein neuer Stand (Datei bearbeiten →
/// RELOAD → sichtbar); ist es weg, bleibt die Farbe bis zum nächsten Wechsel.
pub fn reload_user() {
    let found = user::scan(&user::dir());
    for u in &found {
        for e in &u.errors {
            tracing::warn!("{}: {e}", u.file.display());
        }
    }
    *USER.write().unwrap_or_else(|e| e.into_inner()) = found;
    let id = current_id();
    if id.starts_with(user::ID_PREFIX) && user_themes().iter().any(|u| u.id == id && u.tokens.is_some()) {
        select(&id);
    }
}

/// Die gelesenen eigenen Themes.
pub fn user_themes() -> Vec<user::UserTheme> {
    USER.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Name des aktiven Themes (für EXPORT).
pub fn current_name() -> String {
    let id = current_id();
    presets::by_id(&id)
        .map(|b| b.name.to_string())
        .or_else(|| user_themes().into_iter().find(|u| u.id == id).map(|u| u.name))
        .unwrap_or_else(|| "Theme".into())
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
    reload_user();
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
