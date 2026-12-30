//! Themes (docs/PlanThemes.md): der aktive Farbsatz und das daraus
//! abgeleitete iced-Theme.
//!
//! Das aktive Theme ist ein globaler Wert: Die Farben werden in hunderten
//! Style-Funktionen gebraucht, die keinen Zugriff auf `App` haben. Gesetzt
//! wird er nur auf dem GUI-Thread (`set`), gelesen über `t()`.

pub mod buttons;
pub mod images;
pub mod presets;
pub mod shapes;
pub mod style;
pub mod user;
pub mod tokens;

use std::sync::RwLock;

use iced::Theme;

pub use shapes::{ButtonStyle, CapStyle, FontStyle, FrameStyle, GroupFrame, HeaderStyle, KnobStyle, MeterMode, MeterPeak, MeterStyle, Shapes, TabStyle, SHAPES_DEFAULT};
pub use tokens::{alpha, mix, Tokens, DARK_AMBER};

static CURRENT: RwLock<&'static Tokens> = RwLock::new(&DARK_AMBER);
/// Formen je Ansicht (normal, kompakt, ultrakompakt; BUG-040), `s()` nimmt
/// die von [`set_density`].
static CURRENT_SHAPES: RwLock<[&'static Shapes; 3]> = RwLock::new([&SHAPES_DEFAULT; 3]);
static DENSITY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static CURRENT_IMAGES: RwLock<&'static images::ThemeImages> = RwLock::new(&images::ThemeImages::NONE);
static CURRENT_BUTTONS: RwLock<&'static buttons::Buttons> = RwLock::new(&buttons::NONE);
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
    shapes_for(DENSITY.load(std::sync::atomic::Ordering::Relaxed))
}

/// Formen einer Ansicht: 0 normal, 1 kompakt, 2 ultrakompakt.
pub fn shapes_for(layer: usize) -> &'static Shapes {
    CURRENT_SHAPES.read().unwrap_or_else(|e| e.into_inner())[layer.min(2)]
}

/// Aktuelle Ansicht (0 normal, 1 kompakt, 2 ultrakompakt): wählt, welche
/// Formen `s()` liefert.
pub fn set_density(layer: usize) {
    let layer = layer.min(2);
    if DENSITY.swap(layer, std::sync::atomic::Ordering::Relaxed) != layer {
        GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Die Grafiken des aktiven Themes (`[images]`; eingebaute: keine).
pub fn images() -> &'static images::ThemeImages {
    *CURRENT_IMAGES.read().unwrap_or_else(|e| e.into_inner())
}

/// Die Knopfgruppen des aktiven Themes (`[buttons_…]`; eingebaute: keine).
pub fn buttons() -> &'static buttons::Buttons {
    *CURRENT_BUTTONS.read().unwrap_or_else(|e| e.into_inner())
}

/// Zählt jeden `set` hoch; zwischengespeicherte Zeichnungen
/// (`components::cached`) zeichnen danach neu.
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Stand des Themes für Zwischenspeicher: ändert sich bei jedem `set`.
pub fn generation() -> u64 {
    GENERATION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Zeichnet alle zwischengespeicherten Canvases neu, ohne das Theme zu
/// wechseln (z. B. nach einem Sprachwechsel).
pub fn invalidate_caches() {
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Setzt Farb- und Formsatz (GUI-Thread).
pub fn set(tokens: &'static Tokens, shapes: &'static Shapes) {
    // Kompakt wie normal, ultrakompakt schmal (`shapes::ultra_layer`).
    let ultra: &'static Shapes = Box::leak(Box::new(shapes::ultra_layer(shapes)));
    set_layers(tokens, [shapes, shapes, ultra]);
}

/// Wie [`set`], mit eigenen Formen je Ansicht (`[shape.compact]`,
/// `[shape.ultra]` eines eigenen Themes).
pub fn set_layers(tokens: &'static Tokens, layers: [&'static Shapes; 3]) {
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = tokens;
    *CURRENT_SHAPES.write().unwrap_or_else(|e| e.into_inner()) = layers;
    *CURRENT_IMAGES.write().unwrap_or_else(|e| e.into_inner()) = &images::ThemeImages::NONE;
    *CURRENT_BUTTONS.write().unwrap_or_else(|e| e.into_inner()) = &buttons::NONE;
}

/// Setzt die Grafiken (nach `set`, nur für eigene Themes).
fn set_images(images: &'static images::ThemeImages, buttons: &'static buttons::Buttons) {
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    *CURRENT_IMAGES.write().unwrap_or_else(|e| e.into_inner()) = images;
    *CURRENT_BUTTONS.write().unwrap_or_else(|e| e.into_inner()) = buttons;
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
        .and_then(|u| u.tokens.map(|t| (t, [u.shapes, u.layers[0], u.layers[1]], u.images, u.buttons)));
    if let Some((tokens, layers, images, buttons)) = found {
        set_layers(tokens, layers);
        set_images(images, buttons);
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

/// Die mitgelieferte schmale Schrift (SIL OFL, `assets/fonts/README.md`);
/// beim Start an iced übergeben (`main.rs`).
pub const FONT_BYTES: &[u8] = include_bytes!("../../assets/fonts/Antonio-Variable.ttf");
const CONDENSED: iced::Font = iced::Font::with_name("Antonio");

/// Schrift der Beschriftungen im aktiven Theme. `None`: die Standardschrift
/// (dann wird gar keine Schrift gesetzt, wie bisher).
pub fn font() -> Option<iced::Font> {
    match s().font {
        FontStyle::System => None,
        FontStyle::Condensed => Some(CONDENSED),
    }
}

/// Wie `font()`, für Stellen, die immer eine Schrift brauchen (Canvas).
pub fn font_or_default() -> iced::Font {
    font().unwrap_or_default()
}

/// Text in der Schrift des Themes; ersetzt `iced::widget::text` überall.
/// Reine Symbole (×, +, ↕, ⚙ …, kein Buchstabe und keine Ziffer) bleiben in
/// der Standardschrift: Die schmale Schrift hat sie nicht oder nur winzig.
pub fn text<'a>(content: impl iced::widget::text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    let content = content.into_fragment();
    let symbol = is_symbol(&content);
    let t = iced::widget::text(content);
    match font() {
        Some(f) if !symbol => t.font(f),
        _ => t,
    }
}

/// Kein Buchstabe und keine Ziffer: ein Symbol (×, +, ↕, ⚙, ●, –).
fn is_symbol(s: &str) -> bool {
    !s.chars().any(char::is_alphanumeric)
}

/// Feste Beschriftung: wie `text`, bei `Shapes::uppercase` in Großbuchstaben.
pub fn label<'a>(content: &'static str) -> iced::widget::Text<'a> {
    if s().uppercase {
        text(content.to_uppercase())
    } else {
        text(content)
    }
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
    Theme::custom("JAMMeeter", palette)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_keep_the_default_font() {
        for s in ["×", "+", "↕", "⚙", "●", "–", " ✓ ", ""] {
            assert!(is_symbol(s), "{s:?}");
        }
        for s in ["+A", "0.0", "A1", "ms", "Ä"] {
            assert!(!is_symbol(s), "{s:?}");
        }
    }

    /// `Font::with_name("Antonio")` findet die eingebaute Schrift nur, wenn
    /// ihr Familienname so lautet.
    #[test]
    fn built_in_font_is_antonio() {
        assert!(FONT_BYTES.len() > 10_000);
        assert!(FONT_BYTES.windows(7).any(|w| w == b"Antonio"));
        assert_eq!(CONDENSED.family, iced::font::Family::Name("Antonio"));
    }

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
