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
    /// Bedienknöpfe (Routing, M/S, EQ/DYN/FX, Dialogknöpfe …).
    pub button: ButtonStyle,
    /// Bedienknöpfe voll gerundet (Radius = halbe Höhe).
    pub pill: bool,
    /// Drehregler (GATE, COMP, LIM, Dialoge).
    pub knob: KnobStyle,
    /// Kappe des Faders.
    pub fader_cap: CapStyle,
    /// Pegelanzeige durchgehend oder in Segmenten.
    pub meter_segmented: bool,
    /// Titel der Dialoge.
    pub header: HeaderStyle,
    /// Rahmen von Kanälen, Bussen und Dialogen.
    pub frame: FrameStyle,
    /// Schrift der Beschriftungen (Zahlen bleiben monospace).
    pub font: FontStyle,
    /// Feste Beschriftungen in Großbuchstaben (`theme::label`); Namen,
    /// Pfade und Meldungen bleiben, wie sie sind.
    pub uppercase: bool,
    /// Kleines Dreieck (▶) vor den Routing-Knöpfen A1 … B2.
    pub route_arrow: bool,
    /// dB-Wert unter dem Fader anzeigen. `false` lässt die Zeile leer (die
    /// Höhe bleibt), sinnvoll mit `CapStyle::Round`, das den Wert im Knopf zeigt.
    pub fader_readout: bool,
    /// dB-Skala zwischen Meter und Fader. `false`: keine Skala, der Fader
    /// bekommt ihre Breite (`scale::freed_width`); die Kanalbreite bleibt.
    pub fader_scale: bool,
}

/// Stil der Bedienknöpfe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    /// Rand und getönter Grund (heute).
    Outline,
    /// Farbfläche ohne Rand: Die Randfarbe des Outline-Stils wird zur
    /// Füllung, der Text nimmt die kontrastreichere von `text_on_color` und
    /// `text_1`.
    Filled,
}

/// Form der Drehregler (gleiche Fläche und Bedienung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobStyle {
    /// Bogen mit Knopf und Zeiger (heute).
    Arc,
    /// Waagerechter Balken, gefüllt bis zum Wert.
    Bar,
    /// Voller Ring mit Punkt als Zeiger; der Ring nimmt die Akzentfarbe an,
    /// sobald der Regler aus der Ruhestellung bewegt ist.
    Ring,
}

/// Form der Fader-Kappe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapStyle {
    /// Rechteck mit Mittellinie (heute).
    Classic,
    /// Pille in der Bedienfarbe.
    Pill,
    /// Breite Bahn (unter dem Knopf gefüllt, darüber nur umrandet), runder
    /// Knopf mit Ring und dem dB-Wert darin.
    Round,
}

/// Rahmen von Kanälen, Bussen und Dialogen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameStyle {
    /// Kasten mit Rand (heute).
    Box,
    /// Farbbalken oben, links, unten (`components/elbow.rs`); der Kanalname
    /// steht im oberen Balken.
    Elbow,
}

/// Titel der Dialoge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderStyle {
    /// Text (heute).
    Line,
    /// Text in einem Farbbalken mit gerundeter Endkappe.
    Bar,
}

/// Schrift eines Themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontStyle {
    /// Die Standardschrift von iced (heute).
    System,
    /// Mitgelieferte schmale Schrift (Antonio, `assets/fonts`).
    Condensed,
}

/// Das heutige Aussehen; gilt für alle bisherigen Themes.
pub const SHAPES_DEFAULT: Shapes = Shapes {
    radius_small: 2.0,
    radius_mid: 3.0,
    radius_large: 4.0,
    radius_dialog: 6.0,
    border: 1.0,
    button: ButtonStyle::Outline,
    pill: false,
    knob: KnobStyle::Arc,
    fader_cap: CapStyle::Classic,
    // LED-Kette in allen Kanälen und Bussen (vorher nur Hardware-Eingänge).
    meter_segmented: true,
    header: HeaderStyle::Line,
    frame: FrameStyle::Box,
    font: FontStyle::System,
    uppercase: false,
    route_arrow: false,
    fader_readout: true,
    fader_scale: true,
};
