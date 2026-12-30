//! Fenster-Einstellungen von gui2 (nicht Teil des Profils, gelten für die App):
//! ob sich die Breite automatisch an alle Kanäle anpasst, und die selbst
//! gezogene Breite für den Fall, dass nicht. `~/.config/jammeeter/window.json`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowPrefs {
    /// Breite folgt dem Inhalt (Kanäle dazu/weg). Standard wie bisher: an.
    pub auto_width: bool,
    /// Zuletzt selbst gezogene Breite; gilt nur bei `auto_width = false`.
    pub width: Option<f32>,
    /// Kompaktansicht (Knopf ↓): nur Kopf, Fader, Pegel, Ausgänge.
    pub compact: bool,
    /// Mit `compact`: ultrakompakt, nur Name, Pegel und Fader (BUG-033).
    /// Eigenes Feld, damit ältere `window.json` gültig bleiben.
    pub ultra_compact: bool,
    /// Gewähltes Theme (Kennung, `theme::presets::BUILTIN`); unbekannt →
    /// Dark Amber (docs/PlanThemes.md).
    pub theme: String,
    /// Symbol im Infobereich (Tray) anzeigen.
    pub tray: bool,
    /// In der Fensterliste (Taskleiste) verstecken; nur mit `tray` wirksam.
    pub skip_taskbar: bool,
    /// Schließen (X, Alt+F4) versteckt das Fenster im Infobereich; nur mit `tray`.
    pub close_to_tray: bool,
    /// Aussehen des Symbols: farbig, einfarbig hell oder dunkel.
    pub tray_icon: crate::services::tray::IconStyle,
    /// Sprache der Oberfläche: "system" (Systemsprache, sonst Englisch) oder
    /// ein Sprachcode ("en", "de"; `lm_i18n::resolve`).
    pub language: String,
    /// Zuletzt benutzte Fensterposition (nur X11/XWayland,
    /// `services::window_position`).
    pub position: Option<crate::services::window_position::SavedPosition>,
    /// Natives Wayland: ID der Fenstersitzung beim Compositor
    /// (xdg-session-management, `services::wayland_session`); er merkt sich
    /// Lage und Größe, wir nur die ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wayland_session: Option<String>,
    /// Skalierung der Oberfläche relativ zur Systemeinstellung (BUG-048):
    /// 1.0 = wie das System, 1.25 = ein Viertel größer.
    pub ui_scale: f32,
}

impl WindowPrefs {
    /// Gewählte Ansicht der Kanäle.
    pub fn density(&self) -> crate::components::strip_rack::Density {
        use crate::components::strip_rack::Density;
        match (self.compact, self.ultra_compact) {
            (false, _) => Density::Normal,
            (true, false) => Density::Compact,
            (true, true) => Density::Ultra,
        }
    }

    /// Skalierung, auf einen sinnvollen Bereich begrenzt (Datei von Hand
    /// bearbeitet oder kaputt).
    pub fn scale(&self) -> f32 {
        if self.ui_scale.is_finite() { self.ui_scale.clamp(0.5, 3.0) } else { 1.0 }
    }

    pub fn set_density(&mut self, d: crate::components::strip_rack::Density) {
        self.compact = d.compact();
        self.ultra_compact = d.ultra();
    }
}

impl Default for WindowPrefs {
    fn default() -> Self {
        Self {
            auto_width: true,
            width: None,
            compact: false,
            ultra_compact: false,
            theme: crate::theme::DEFAULT_ID.to_string(),
            tray: false,
            skip_taskbar: false,
            close_to_tray: false,
            tray_icon: Default::default(),
            language: LANGUAGE_SYSTEM.to_string(),
            position: None,
            wayland_session: None,
            ui_scale: 1.0,
        }
    }
}

/// Wert von `language`, wenn die Systemsprache gelten soll.
pub const LANGUAGE_SYSTEM: &str = "system";

impl WindowPrefs {
    /// Fensterliste verstecken: nur mit Symbol im Infobereich.
    pub fn wants_skip_taskbar(&self) -> bool {
        self.tray && self.skip_taskbar
    }

    /// Schließen versteckt nur mit Symbol im Infobereich.
    pub fn wants_close_to_tray(&self) -> bool {
        self.tray && self.close_to_tray
    }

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
    lm_engine::persist::config_dir().join("window.json")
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
    fn language_defaults_to_the_system_and_round_trips() {
        let p: WindowPrefs = serde_json::from_str(r#"{"auto_width":true}"#).unwrap();
        assert_eq!(p.language, LANGUAGE_SYSTEM, "older window.json: follow the system");
        let p = WindowPrefs { language: "de".into(), ..WindowPrefs::default() };
        let back: WindowPrefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.language, "de");
        assert_eq!(lm_i18n::resolve(&back.language), lm_i18n::Lang::De);
    }

    #[test]
    fn tray_options_need_the_tray_and_old_files_load() {
        let p: WindowPrefs = serde_json::from_str(r#"{"auto_width":false,"compact":true}"#).unwrap();
        assert!(!p.tray && !p.skip_taskbar && !p.close_to_tray, "older window.json: all off");
        let p = WindowPrefs { tray: false, skip_taskbar: true, close_to_tray: true, ..WindowPrefs::default() };
        assert!(!p.wants_skip_taskbar() && !p.wants_close_to_tray(), "without the tray icon nothing hides");
        let p = WindowPrefs { tray: true, ..p };
        assert!(p.wants_skip_taskbar() && p.wants_close_to_tray());
    }

    #[test]
    fn tray_icon_style_defaults_to_color_and_is_stored_by_name() {
        use crate::services::tray::IconStyle;
        let old: WindowPrefs = serde_json::from_str(r#"{"tray":true}"#).unwrap();
        assert_eq!(old.tray_icon, IconStyle::Color, "older window.json: colored icon");
        for (style, name) in [(IconStyle::Color, "color"), (IconStyle::MonoLight, "mono_light"), (IconStyle::MonoDark, "mono_dark")] {
            let p = WindowPrefs { tray_icon: style, ..WindowPrefs::default() };
            let json = serde_json::to_string(&p).unwrap();
            assert!(json.contains(&format!(r#""tray_icon":"{name}""#)), "{json}");
            assert_eq!(serde_json::from_str::<WindowPrefs>(&json).unwrap(), p);
        }
    }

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
