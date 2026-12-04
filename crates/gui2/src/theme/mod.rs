//! Themes (docs/PlanThemes.md): der aktive Farbsatz und das daraus
//! abgeleitete iced-Theme.
//!
//! Das aktive Theme ist ein globaler Wert: Die Farben werden in hunderten
//! Style-Funktionen gebraucht, die keinen Zugriff auf `App` haben. Gesetzt
//! wird er nur auf dem GUI-Thread (`set`), gelesen über `t()`.

pub mod presets;
pub mod tokens;

use std::sync::RwLock;
use std::sync::atomic::{AtomicU64, Ordering};

use iced::Theme;

pub use tokens::{alpha, Tokens, DARK_AMBER};

static CURRENT: RwLock<&'static Tokens> = RwLock::new(&DARK_AMBER);
/// Zählt Theme-Wechsel; Canvas-Caches vergleichen damit.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Der aktive Farbsatz.
pub fn t() -> &'static Tokens {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

/// Setzt den aktiven Farbsatz (GUI-Thread).
pub fn set(tokens: &'static Tokens) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = tokens;
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

/// Wechselzähler: ändert sich bei jedem `set`.
#[allow(dead_code)] // Phase 3: Canvas-Caches
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// Theme vor dem ersten Frame: `LM_THEME=<id>` (z. B. `light`) übersteuert
/// für Tests und Screenshots; sonst Dark Amber. (Phase 3: aus `window.json`.)
pub fn apply_startup() {
    if let Ok(id) = std::env::var("LM_THEME") {
        match presets::by_id(&id) {
            Some(b) => set(b.tokens),
            None => tracing::warn!("LM_THEME={id:?}: unbekanntes Theme, bleibe bei Dark Amber"),
        }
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
    Theme::custom("LinuxMeeter", palette)
}
