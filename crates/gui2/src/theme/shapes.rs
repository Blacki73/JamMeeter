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
    /// Stil der Pegelanzeigen (`components/meter.rs`).
    pub meter: MeterStyle,
    /// Bereich zwischen RMS und Spitze: Zonenfarbe mit Deckkraft oder eigene
    /// Farben (`meter_peak_*`).
    pub meter_peak: MeterPeak,
    /// Was die Pegelanzeige hell zeigt (BUG-041): RMS (Standard) oder den
    /// Spitzenpegel, RMS dann als Linie in `meter_rms_line`.
    pub meter_mode: MeterMode,
    /// Deckkraft dieses Bereichs bei `MeterPeak::Opacity` (0…1).
    pub meter_peak_opacity: f32,
    /// Deckkraft nicht leuchtender LEDs (Zonenfarbe, 0…1).
    pub meter_unlit_opacity: f32,
    /// Breite einer Stereo-Pegelanzeige in px (Mehrkanal: mindestens so breit).
    pub meter_width: f32,
    /// Breite eines Eingangskanals in px (Fenster passt sich an).
    pub strip_width: f32,
    /// Breite eines Busses in px.
    pub bus_width: f32,
    /// Abstände im Kanalbereich in px (BUG-040; 0 = Kanäle schließen direkt
    /// an): nach der Hardware-Gruppe, zwischen Hardware-Kanälen, nach der
    /// virtuellen Gruppe, zwischen virtuellen Kanälen, nach den Bussen (rechter
    /// Rand), zwischen A-Bussen, zwischen B-Bussen, zwischen A und B.
    pub hardware_spacing: f32,
    pub hardware_channel_spacing: f32,
    pub virtual_spacing: f32,
    pub virtual_channel_spacing: f32,
    pub bus_spacing: f32,
    pub bus_a_spacing: f32,
    pub bus_b_spacing: f32,
    pub bus_ab_spacing: f32,
    /// Reihenfolge der Sektionen eines Eingangskanals und eines Busses
    /// (BUG-044): Indizes in [`STRIP_SECTIONS`] bzw. [`BUS_SECTIONS`], eine
    /// Permutation.
    pub strip_sections: [u8; 6],
    pub bus_sections: [u8; 4],
    /// Titel der Dialoge.
    pub header: HeaderStyle,
    /// Rahmen von Kanälen, Bussen und Dialogen.
    pub frame: FrameStyle,
    /// Rahmen um die Kanalgruppen (BUG-045): Hardware, virtuell, Busse
    /// (`bus_frame_split`: A und B getrennt); je Gruppe mit oder ohne linken
    /// Balken (ohne: nur oben und unten, schließt an die Gruppe davor an).
    pub group_frame: GroupFrame,
    pub bus_frame_split: bool,
    pub hardware_frame_left: bool,
    pub virtual_frame_left: bool,
    pub bus_frame_left: bool,
    pub bus_b_frame_left: bool,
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
    /// Versunkener Rahmen um den Fader (`fader::draw_well`): eine Mulde über
    /// die ganze Faderbreite, Schatten oben links, Lichtkante unten rechts;
    /// der Fader liegt darin (`fader::WELL_INSET` rundum, Skala rückt mit).
    pub fader_well: bool,
    /// Breite der Mulde in px (0 = Breite des Eingangs-Faders). Breiter als
    /// der Fader: die Fader-Fläche wächst mit, die Knöpfe daneben werden
    /// schmaler (`strip_width` gleicht das aus).
    pub fader_well_width: f32,
    /// Breite der Fader-Kappe in px bei `classic`, `pill`, `grip` und
    /// Kappen-Grafik (0 = Standard des Stils); höchstens so breit wie der Platz.
    pub fader_cap_width: f32,
    /// Durchmesser der Drehregler in px (GATE, COMP, LIM, DELAY; Standard 28):
    /// Bogen, Körper, Zeiger und `[images]`-Grafiken wachsen mit.
    pub knob_size: f32,
    /// Abstand der äußersten Wertmarken (Kappenmitte bei Minimum/Maximum) zu
    /// den Enden von Bahn bzw. Mulde in px; < 0 = automatisch (die Kappe
    /// bleibt ganz in der Bahn, wie bisher). Gesetzt steht die Kappenmitte
    /// immer auf dem Wert, die Marken rücken um die halbe Kappenhöhe nach
    /// innen und die Kappe ragt über die Enden der Bahn (BUG-028).
    pub fader_travel_inset: f32,
    /// Reiter der Einstellungen (Audio, Oberfläche …).
    pub tabs: TabStyle,
}

/// Reiter der Einstellungen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabStyle {
    /// Liste, der gewählte Reiter hell mit Akzentrand (heute).
    List,
    /// Farbblöcke über die ganze Breite mit schmalen Fugen, dunkle fette
    /// Schrift (`text_on_color`); Farben `tab_block`, gewählt `tab_block_active`.
    Blocks,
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
    /// Plastisch: Verlauf von hell (oben) nach unten, dunklerer Rand, kleiner
    /// Schatten. Ein eingeschalteter Knopf (farbiger Rand im Outline-Stil)
    /// wird in seiner Farbe gefüllt und leuchtet (farbiger Schein).
    Glow,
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
    /// Plastische Kuppel in `knob_body` (Licht von oben links, Schatten,
    /// Rand) mit Zeigerkerbe; kein Bogen. Die Kerbe ist in `knob_accent`,
    /// ausgeschaltet in `knob_label`.
    Dome,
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
    /// Breite Bahn, oben und unten rund, von unten bis zum Wert in der
    /// Bedienfarbe gefüllt; die obere Rundung der Füllung ist der Knopf
    /// (so breit wie die Bahn).
    Track,
    /// Schmale, vertiefte Rinne und eine plastische Kappe in `fader_cap`
    /// (Verlauf, Rand, Schatten) mit Griffrillen und einer Mittellinie.
    Grip,
}

/// Stil der Pegelanzeigen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterStyle {
    /// Durchgehender Balken in Zonen; Hardware-Eingänge zeigen trotzdem LEDs.
    Bar,
    /// LED-Kette (Standard).
    Led,
    /// Größere LEDs in einem dunklen, gerundeten Rahmen.
    LedFramed,
    /// Runde LEDs (Kreise so breit wie der Balken).
    LedRound,
    /// Durchgehender Balken mit weichem Farbverlauf grün → gelb → rot.
    Gradient,
    /// Nur eine leuchtende Linie am Pegel (dazu Peak-Hold).
    Line,
    /// Große Blöcke mit schmalen Fugen, die Kette oben und unten rund
    /// abgeschlossen (Konsolen-Optik).
    Blocks,
}

/// Was eine Pegelanzeige als hellen Balken zeigt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterMode {
    /// RMS hell, bis zur Spitze gedimmt (`meter_peak`), Haltelinie.
    Rms,
    /// Spitzenpegel hell, RMS als 2-px-Linie (`meter_rms_line`), Haltelinie.
    Peak,
}

/// Farbe des Bereichs zwischen RMS und Spitze einer Pegelanzeige.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterPeak {
    /// Zonenfarbe (`meter_low` …) mit `meter_peak_opacity`.
    Opacity,
    /// Eigene Farben `meter_peak_low` … `meter_peak_clip`.
    Colors,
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

/// Rahmen um die Kanalgruppen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupFrame {
    /// Keiner (Gruppenname über den Kanälen).
    None,
    /// Farbbalken oben, links, unten wie `FrameStyle::Elbow`, der Gruppenname
    /// mit „+“ im oberen Balken (`components/elbow.rs::group`).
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
    meter: MeterStyle::Led,
    meter_peak: MeterPeak::Opacity,
    meter_mode: MeterMode::Rms,
    meter_peak_opacity: 0.35,
    meter_unlit_opacity: 0.16,
    meter_width: 10.0,
    strip_width: 120.0,
    bus_width: 120.0,
    hardware_spacing: 16.0,
    hardware_channel_spacing: 8.0,
    virtual_spacing: 16.0,
    virtual_channel_spacing: 8.0,
    bus_spacing: 16.0,
    bus_a_spacing: 8.0,
    bus_b_spacing: 8.0,
    bus_ab_spacing: 8.0,
    strip_sections: [0, 1, 2, 3, 4, 5],
    bus_sections: [0, 1, 2, 3],
    header: HeaderStyle::Line,
    frame: FrameStyle::Box,
    group_frame: GroupFrame::None,
    bus_frame_split: false,
    hardware_frame_left: true,
    virtual_frame_left: true,
    bus_frame_left: true,
    bus_b_frame_left: true,
    font: FontStyle::System,
    uppercase: false,
    route_arrow: false,
    fader_readout: true,
    fader_scale: true,
    fader_well: false,
    fader_well_width: 0.0,
    fader_cap_width: 0.0,
    knob_size: 28.0,
    fader_travel_inset: -1.0,
    tabs: TabStyle::List,
};

/// Standard der ultrakompakten Ansicht (BUG-040): Kanäle und Busse nur so
/// breit wie Rand, Pegelanzeige, Skala und Fader (die Knopfspalte fehlt dort),
/// höchstens so breit wie in `base`. Ein Theme überschreibt das mit
/// `[shape.ultra]`.
pub fn ultra_layer(base: &Shapes) -> Shapes {
    // Wie `fader::widget_width`: mit Mulde mindestens deren Breite und die
    // Kappe, ohne Skala bekommt der Fader deren Breite (Summe gleich).
    let fader = |w: f32| if base.fader_well { w.max(base.fader_well_width).max(base.fader_cap_width) } else { w };
    // Rand 2·8, Pegel, Abstand 5, Skala 23 + 5, Fader; 1 px Reserve.
    let natural = |fader_w: f32| (16.0 + base.meter_width + 5.0 + 28.0 + fader(fader_w) + 1.0).ceil();
    Shapes { strip_width: base.strip_width.min(natural(24.0)), bus_width: base.bus_width.min(natural(34.0)), ..*base }
}

/// Sektionen eines Eingangskanals (BUG-044): Kopf (Gerät/Format), Pegel mit
/// Fader und Knopfspalte samt dB-Zeile, EQ/DYN/FX, GATE/COMP, Farbfeld,
/// Programmliste.
pub const STRIP_SECTIONS: [&str; 6] = ["header", "fader", "functions", "knobs", "color", "apps"];
/// Sektionen eines Busses: Kopf, Pegel mit Fader samt dB-Zeile, Latenzzeile
/// mit LIM/DELAY, UPMIX/M/NET.
pub const BUS_SECTIONS: [&str; 4] = ["header", "fader", "knobs", "buttons"];

#[cfg(test)]
mod ultra_tests {
    use super::*;

    #[test]
    fn ultra_is_as_narrow_as_meter_scale_and_fader() {
        let u = ultra_layer(&SHAPES_DEFAULT);
        assert_eq!((u.strip_width, u.bus_width), (84.0, 94.0));
        assert_eq!(Shapes { strip_width: 120.0, bus_width: 120.0, ..u }, SHAPES_DEFAULT);
        // Breite Mulde: breiter; schmaler als die Basis nie mehr.
        let well = Shapes { fader_well: true, fader_well_width: 40.0, ..SHAPES_DEFAULT };
        assert_eq!(ultra_layer(&well).strip_width, 100.0);
        let narrow = Shapes { strip_width: 70.0, ..SHAPES_DEFAULT };
        assert_eq!(ultra_layer(&narrow).strip_width, 70.0);
    }
}
