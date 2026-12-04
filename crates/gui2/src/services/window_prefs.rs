//! Fenster-Einstellungen von gui2 (nicht Teil des Profils, gelten für die App):
//! ob sich die Breite automatisch an alle Kanäle anpasst, und die selbst
//! gezogene Breite für den Fall, dass nicht. `~/.config/linuxmeeter/window.json`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowPrefs {
    /// Breite folgt dem Inhalt (Kanäle dazu/weg). Standard wie bisher: an.
    pub auto_width: bool,
    /// Zuletzt selbst gezogene Breite; gilt nur bei `auto_width = false`.
    pub width: Option<f32>,
    /// Kompaktansicht (Schalter ↕): nur Kopf, Fader, Pegel, Ausgänge.
    pub compact: bool,
    /// Gewähltes Theme (Kennung, `theme::presets::BUILTIN`); unbekannt →
    /// Dark Amber (docs/PlanThemes.md).
    pub theme: String,
}

impl Default for WindowPrefs {
    fn default() -> Self {
        Self { auto_width: true, width: None, compact: false, theme: crate::theme::DEFAULT_ID.to_string() }
    }
}

impl WindowPrefs {
    /// Startgröße: Inhaltsgröße, bei fester Breite die gespeicherte Breite
    /// (nie schmaler als `min_width`).
    pub fn startup_size(&self, content: iced::Size, min_width: f32) -> iced::Size {
        match (self.auto_width, self.width) {
            (false, Some(w)) if w.is_finite() => iced::Size::new(w.max(min_width), content.height),
            _ => content,
        }
    }
}

fn path() -> PathBuf {
    let config = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
    config.join("linuxmeeter").join("window.json")
}

pub fn load() -> WindowPrefs {
    std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(prefs: &WindowPrefs) {
    let path = path();
    let res = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|_| std::fs::write(&path, serde_json::to_string_pretty(prefs).unwrap_or_default()));
    if let Err(e) = res {
        tracing::warn!("{}: {e}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTENT: iced::Size = iced::Size::new(1050.0, 670.0);

    #[test]
    fn automatic_width_uses_the_content() {
        let p = WindowPrefs { auto_width: true, width: Some(700.0), compact: false, ..WindowPrefs::default() };
        assert_eq!(p.startup_size(CONTENT, 400.0), CONTENT);
        assert_eq!(WindowPrefs::default().startup_size(CONTENT, 400.0), CONTENT);
    }

    #[test]
    fn fixed_width_keeps_the_saved_width_not_below_the_minimum() {
        let p = WindowPrefs { auto_width: false, width: Some(700.0), compact: false, ..WindowPrefs::default() };
        assert_eq!(p.startup_size(CONTENT, 400.0), iced::Size::new(700.0, 670.0));
        let p = WindowPrefs { auto_width: false, width: Some(100.0), compact: false, ..WindowPrefs::default() };
        assert_eq!(p.startup_size(CONTENT, 400.0).width, 400.0);
        let p = WindowPrefs { auto_width: false, width: None, compact: false, ..WindowPrefs::default() };
        assert_eq!(p.startup_size(CONTENT, 400.0), CONTENT, "nothing saved yet");
    }

    #[test]
    fn theme_defaults_for_old_files_and_round_trips() {
        let old: WindowPrefs = serde_json::from_str(r#"{"auto_width":false,"width":800.0,"compact":true}"#).unwrap();
        assert_eq!(old.theme, "dark-amber", "window.json from before themes");
        assert!(old.compact && !old.auto_width);
        let p = WindowPrefs { theme: "light".into(), ..WindowPrefs::default() };
        let back: WindowPrefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn old_or_partial_files_read_with_defaults() {
        let p: WindowPrefs = serde_json::from_str("{}").unwrap();
        assert_eq!(p, WindowPrefs::default());
        let p: WindowPrefs = serde_json::from_str(r#"{"auto_width":false}"#).unwrap();
        assert!(!p.auto_width && p.width.is_none());
    }
}
