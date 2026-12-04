//! Formen eines Themes (docs/PlanThemes.md, Phase 5): Radien und
//! Randstärken; später Stile der Bedienelemente. Komponenten benutzen nur
//! diese Werte (`crate::theme::s()`), nie eigene Zahlen. Die Geometrie
//! (Größen, Abstände) gehört nicht hierher: Sie ist in jedem Theme gleich.

/// Der Formsatz eines Themes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shapes {
    /// Knöpfe, Felder, Routing, Listeneinträge.
    pub radius_small: f32,
    /// Felder im Kanalkopf, Tooltips, Felder der Top-Bar, Reiter.
    pub radius_mid: f32,
    /// Kanal- und Buskasten, Profilmenü.
    pub radius_large: f32,
    /// Dialoge (EQ, DYN, FX, Upmix, Einstellungen).
    pub radius_dialog: f32,
    /// Randstärke von Knöpfen, Feldern und Kästen.
    pub border: f32,
    /// Schrift der Beschriftungen (Zahlen bleiben monospace).
    pub font: FontStyle,
    /// Feste Beschriftungen in Großbuchstaben (`theme::label`); Namen,
    /// Pfade und Meldungen bleiben, wie sie sind.
    pub uppercase: bool,
}

/// Schrift eines Themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontStyle {
    /// Die Standardschrift von iced (heute).
    System,
    /// Mitgelieferte schmale Schrift (Antonio, `assets/fonts`).
    #[allow(dead_code)] // 5e: Theme Starship Console
    Condensed,
}

/// Das heutige Aussehen; gilt für alle bisherigen Themes.
pub const SHAPES_DEFAULT: Shapes = Shapes {
    radius_small: 2.0,
    radius_mid: 3.0,
    radius_large: 4.0,
    radius_dialog: 6.0,
    border: 1.0,
    font: FontStyle::System,
    uppercase: false,
};
