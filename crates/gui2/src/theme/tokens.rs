//! Der Farbsatz eines Themes: jede Farbe der Oberfläche als benannte Rolle
//! (docs/PlanThemes.md). Komponenten benutzen nur diese Rollen
//! (`crate::theme::t()`), nie eigene Farbwerte.
//!
//! Zwei Flächen-Familien, wie im früheren Frontend: das **Hauptfenster**
//! (Kanäle, Busse, Top-Bar; `rack_bg` … `text_disabled`, Akzent `control`)
//! und die **Dialoge** (EQ, DYN, FX, Upmix, Einstellungen, Profilmenü;
//! `panel_*`, Akzent `accent`).

use iced::Color;

/// `#RRGGBB` als Farbe.
pub const fn hex(rgb: u32) -> Color {
    Color {
        r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
        g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
        b: (rgb & 0xFF) as f32 / 255.0,
        a: 1.0,
    }
}

/// `#RRGGBB` mit Deckkraft `a` (0…1).
pub const fn hexa(rgb: u32, a: f32) -> Color {
    let c = hex(rgb);
    Color { a, ..c }
}

/// Erzeugt `Tokens` und die Liste der Rollennamen (für eigene Themes und
/// Tests) aus einer Tabelle: Name, Beschreibung.
macro_rules! tokens {
    ($( $(#[doc = $doc:literal])* $name:ident ),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct Tokens {
            $( $(#[doc = $doc])* pub $name: Color, )*
        }

        impl Tokens {
            /// Alle Rollen in Tabellenreihenfolge.
            pub const NAMES: &'static [&'static str] = &[$(stringify!($name)),*];
            /// Beschreibung je Rolle (leer, wenn keine), gleiche Reihenfolge.
            pub const DOCS: &'static [&'static str] = &[$( concat!("" $(, $doc)*) ),*];

            pub fn get(&self, name: &str) -> Option<Color> {
                match name {
                    $( stringify!($name) => Some(self.$name), )*
                    _ => None,
                }
            }

            pub fn get_mut(&mut self, name: &str) -> Option<&mut Color> {
                match name {
                    $( stringify!($name) => Some(&mut self.$name), )*
                    _ => None,
                }
            }
        }
    };
}

tokens! {
    // ---- Hauptfenster -------------------------------------------------
    /// Grund des Fensters und der Top-Bar.
    rack_bg,
    /// Grund eines Kanals / Busses.
    strip_bg,
    /// Felder, Knöpfe, Tooltips im Hauptfenster.
    surface,
    /// Hover / gedrückt im Hauptfenster.
    surface_hover,
    /// Ränder im Hauptfenster.
    border,
    /// Zarter Rand (Tooltips der Gruppenköpfe).
    border_soft,
    /// Werte, Namen.
    text_1,
    /// Beschriftungen.
    text_2,
    /// Nebensächliches.
    text_3,
    /// Gedämpft (fehlendes Gerät, Hinweise im Kanalkopf).
    text_dim,
    /// Nicht verfügbar.
    text_disabled,
    /// Festes, nicht wählbares Feld (Gerät eines virtuellen Kanals): Grund, Text.
    field_off_bg,
    field_off_text,
    /// Akzent der Bedienung: Routing A1…B2, Regler, Color-Pad, Bus-Kürzel.
    control,
    /// Gedämpfter Grund eines aktiven Control-Knopfs.
    control_glow,
    /// Schrift eines aktiven Control-Knopfs (Routing, EQ/DYN/FX, Titelleiste);
    /// bei `button = "filled"`/`"glow"` wählt die Füllung die Schrift selbst.
    control_text,
    /// Warnung im Kanal (kein Link, Entfernen bestätigen).
    alert,
    /// Positiv / in Ordnung (Zusatz-Verzögerung > 0).
    ok,
    /// Logo und Schriftzug (Titelleiste, About); Markenfarbe Orange.
    logo,

    // ---- Bedienelemente -----------------------------------------------
    /// Reglerkörper.
    knob_body,
    /// Reglerbahn und -rand.
    knob_track,
    /// Reglerbogen (aktiv).
    knob_accent,
    /// Reglerbeschriftung, Skalenbeschriftung, Bogen bei Bypass.
    knob_label,
    /// Hover-Grund der Reglerbeschriftung.
    knob_hover,
    /// Fader-Schlitz.
    fader_slot,
    /// Fader-Kappe.
    fader_cap,
    /// Fader-Rand.
    fader_border,
    /// Skala: 0-dB-Beschriftung.
    scale_zero,
    /// Skala: Striche.
    scale_tick,
    /// Grund des Color-Pads.
    pad_bg,
    /// M/S-Knopf aus: Grund, Text, Rand.
    button_bg,
    button_text,
    button_border,
    /// M an.
    mute,
    /// S an.
    solo,
    /// Schrift auf aktivem M bzw. S.
    mute_text,
    solo_text,
    /// Text auf `mute` / `solo`.
    text_on_color,

    // ---- Dialoge ------------------------------------------------------
    /// Tiefster Grund (Grafiken, Meter-Rinne).
    panel_deep,
    /// Seitenleiste (Einstellungen).
    panel_side,
    /// Grund der Dialoge.
    panel_bg,
    /// Felder und Knöpfe in Dialogen.
    panel_surface,
    /// Hover in Dialogen.
    panel_hover,
    /// Ränder in Dialogen.
    panel_border,
    panel_text_1,
    panel_text_2,
    panel_text_3,
    /// Hauptakzent: aktive Funktion, Fokus, Hauptknöpfe.
    accent,
    /// Gedämpfter Grund eines aktiven Akzent-Knopfs.
    accent_glow,
    /// Schrift eines aktiven Akzent-Knopfs (SYNC, UPMIX, Schalter in den
    /// Dialogen, gewählter Reiter).
    accent_text,
    /// Fehler.
    error,
    /// Gefährliche Aktion, Plugin-Fehler.
    danger,
    /// Hinweis.
    warn,
    /// Abdunklung hinter Dialogen.
    scrim,
    /// Ellbogen-Rahmen (`FrameStyle::Elbow`) der Eingangskanäle, Busse,
    /// Dialoge; Text darauf in `text_on_color`.
    frame_input,
    frame_bus,
    frame_dialog,
    /// Gruppenrahmen (`group_frame = "elbow"`, BUG-045) um die Hardware-
    /// Kanäle, die virtuellen Kanäle, die A- und die B-Busse (ohne
    /// `bus_frame_split`: alle Busse in `frame_bus_a`); Gruppenname und „+“
    /// darauf in `text_on_color`.
    frame_hardware,
    frame_virtual,
    frame_bus_a,
    frame_bus_b,
    /// Ellbogen-Rahmen der einzelnen Kanäle nach Art: Hardware, virtuell,
    /// A-Bus, B-Bus (Standard: `frame_input` bzw. `frame_bus`).
    strip_frame_hardware,
    strip_frame_virtual,
    strip_frame_bus_a,
    strip_frame_bus_b,
    /// Reiter der Einstellungen als Farbblöcke (`TabStyle::Blocks`), der
    /// gewählte; Text darauf in `text_on_color`.
    tab_block,
    tab_block_active,

    // ---- Meter und Grafik ---------------------------------------------
    meter_low,
    meter_mid,
    meter_high,
    meter_clip,
    /// Hintergrund der Pegelanzeigen.
    meter_bg,
    /// Bereich zwischen RMS und Spitze bei `meter_peak = "colors"`, je Zone
    /// (sonst die Zonenfarbe mit `meter_peak_opacity`).
    meter_peak_low,
    meter_peak_mid,
    meter_peak_high,
    meter_peak_clip,
    /// Grundfarbe für Raster, Ticks, Achsen, Peak-Hold (mit Alpha benutzt):
    /// weiß in dunklen Themes, schwarz in hellen.
    ink,
    /// Vergleichskurve (Spektrum vor dem EQ, Eingangs-Histogramm).
    graph_ref,
    /// Pegelanzeige: Linie des gehaltenen Spitzenwerts (Peak-Hold) und die
    /// RMS-Linie bei `meter_mode = "peak"` (BUG-041).
    meter_hold,
    meter_rms_line,

    // ---- iced-eigene Widgets (Auswahllisten, Scrollbalken, Toggler) ----
    base_bg,
    base_text,
    base_success,
    base_warning,
    base_danger,
}

/// Das heutige Aussehen (Standard).
pub const DARK_AMBER: Tokens = Tokens {
    rack_bg: hex(0x181A1E),
    strip_bg: hex(0x1E2126),
    surface: hex(0x24272C),
    surface_hover: hex(0x30343A),
    border: hex(0x3A3E45),
    border_soft: hex(0x2E3238),
    text_1: hex(0xE5E7EB),
    text_2: hex(0xB0B5BE),
    text_3: hex(0x7D8490),
    text_dim: hex(0x6B7078),
    text_disabled: hex(0x4A4E55),
    field_off_bg: hex(0x53555B),
    field_off_text: hex(0x38393D),
    control: hex(0x71B8FF),
    control_glow: hex(0x253448),
    control_text: hex(0x71B8FF),
    alert: hex(0xF07070),
    ok: hex(0x5CC87A),
    logo: hex(0xFB6125),

    knob_body: hex(0x2A2A30),
    knob_track: hex(0x414149),
    knob_accent: hex(0x69A0FF),
    knob_label: hex(0x91949B),
    knob_hover: hex(0x37373F),
    fader_slot: hex(0x121419),
    fader_cap: hex(0x24292F),
    fader_border: hex(0x4A4F57),
    scale_zero: hex(0xB9BCC3),
    scale_tick: hex(0x4B4E55),
    pad_bg: hex(0x14171C),
    button_bg: hex(0x303035),
    button_text: hex(0x9A9AA3),
    button_border: hex(0x44444C),
    mute: hex(0xB84248),
    solo: hex(0xD6A036),
    mute_text: hex(0x1A0804),
    solo_text: hex(0x1A0804),
    text_on_color: hex(0x1A0804),

    panel_deep: hex(0x0A0B0D),
    panel_side: hex(0x121317),
    panel_bg: hex(0x17181D),
    panel_surface: hex(0x1E2026),
    panel_hover: hex(0x262932),
    panel_border: hex(0x34373F),
    panel_text_1: hex(0xE8EAED),
    panel_text_2: hex(0x9BA1AB),
    panel_text_3: hex(0x5C616B),
    accent: hex(0xFFB020),
    accent_glow: hexa(0xFFB020, 0.14),
    accent_text: hex(0xFFB020),
    error: hex(0xFF5C5C),
    danger: hex(0xFF6B5B),
    warn: hex(0xE09A3A),
    scrim: hexa(0x0A0B0D, 0.7),
    frame_input: hex(0xFFB020),
    frame_bus: hex(0x71B8FF),
    frame_dialog: hex(0xFFB020),
    frame_hardware: hex(0xFFB020),
    frame_virtual: hex(0xFFB020),
    frame_bus_a: hex(0x71B8FF),
    frame_bus_b: hex(0x71B8FF),
    strip_frame_hardware: hex(0xFFB020),
    strip_frame_virtual: hex(0xFFB020),
    strip_frame_bus_a: hex(0x71B8FF),
    strip_frame_bus_b: hex(0x71B8FF),
    tab_block: hex(0xFFB020),
    tab_block_active: hex(0x71B8FF),

    meter_low: hex(0x2BD96A),
    meter_mid: hex(0xF5B800),
    meter_high: hex(0xFF453A),
    meter_clip: hex(0xFF2E43),
    meter_bg: hex(0x0A0B0D),
    meter_peak_low: hex(0x16532E),
    meter_peak_mid: hex(0x5C4808),
    meter_peak_high: hex(0x601F1D),
    meter_peak_clip: hex(0x601720),
    ink: hex(0xFFFFFF),
    graph_ref: hex(0x9EA6B2),
    meter_hold: hex(0xDADADB),
    meter_rms_line: hex(0xD0D0D0),

    base_bg: hex(0x2B2D31),
    base_text: Color { r: 0.90, g: 0.90, b: 0.90, a: 1.0 },
    base_success: hex(0x12664F),
    base_warning: hex(0xFFC14E),
    base_danger: hex(0xC3423F),
};

/// Kontrastverhältnis nach WCAG (1…21) zweier Farben (Deckkraft ignoriert).
pub fn contrast(a: Color, b: Color) -> f32 {
    fn lum(c: Color) -> f32 {
        let f = |x: f32| if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    }
    let (la, lb) = (lum(a), lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// `a` um den Anteil `f` (0…1) in Richtung `b` verschoben; Deckkraft von `a`.
pub fn mix(a: Color, b: Color, f: f32) -> Color {
    Color { r: a.r + (b.r - a.r) * f, g: a.g + (b.g - a.g) * f, b: a.b + (b.b - a.b) * f, a: a.a }
}

/// `c` mit Deckkraft `a`.
pub fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_reach_every_role() {
        let mut t = DARK_AMBER;
        for name in Tokens::NAMES {
            assert!(t.get(name).is_some(), "{name}");
            *t.get_mut(name).unwrap() = Color::BLACK;
        }
        assert!(t.get("nope").is_none());
        // Jede Rolle über ihren Namen erreicht: alles schwarz.
        assert!(Tokens::NAMES.iter().all(|n| t.get(n) == Some(Color::BLACK)));
    }

    #[test]
    fn hex_is_exact() {
        assert_eq!(hex(0x71B8FF), Color::from_rgb8(0x71, 0xB8, 0xFF));
        assert_eq!(hexa(0xFFB020, 0.14).a, 0.14);
    }
}
