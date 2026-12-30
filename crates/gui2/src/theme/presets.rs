//! Die eingebauten Themes (docs/PlanThemes.md, Phase 2). `DARK_AMBER`
//! (Standard, das frühere Aussehen) steht in `tokens.rs`.
//!
//! Kontrastregeln (WCAG-Verhältnis, Test unten): Werte-Text ≥ 7:1,
//! Beschriftung ≥ 4,5:1, Hinweistext ≥ 2,5:1 (so niedrig, weil
//! Dark Amber selbst bei 2,85:1 liegt), Akzente ≥ 3:1; High Contrast: Text
//! ≥ 7:1, Hinweise ≥ 4,5:1.

use iced::Color;

use super::shapes::{
    ButtonStyle, CapStyle, FontStyle, FrameStyle, GroupFrame, HeaderStyle, KnobStyle, MeterPeak, MeterStyle,
    Shapes, TabStyle, SHAPES_DEFAULT,
};
use super::tokens::{hex, hexa, Tokens, DARK_AMBER};

/// Ein eingebautes Theme.
pub struct Builtin {
    /// Gespeicherte Kennung (`window.json`).
    pub id: &'static str,
    /// Anzeigename.
    pub name: &'static str,
    pub tokens: &'static Tokens,
    pub shapes: &'static Shapes,
}

pub const BUILTIN: &[Builtin] = &[
    Builtin {
        id: "dark-amber",
        name: "Dark Amber",
        tokens: &DARK_AMBER,
        shapes: &SHAPES_DEFAULT,
    },
    Builtin {
        id: "dark-blue",
        name: "Dark Blue",
        tokens: &DARK_BLUE,
        shapes: &SHAPES_DEFAULT,
    },
    Builtin {
        id: "graphite-green",
        name: "Graphite Green",
        tokens: &GRAPHITE_GREEN,
        shapes: &SHAPES_DEFAULT,
    },
    Builtin {
        id: "light",
        name: "Light",
        tokens: &LIGHT,
        shapes: &LIGHT_SHAPES,
    },
    Builtin {
        id: "high-contrast",
        name: "High Contrast",
        tokens: &HIGH_CONTRAST,
        shapes: &SHAPES_DEFAULT,
    },
    Builtin {
        id: "starship-console",
        name: "Starship Console",
        tokens: &STARSHIP_CONSOLE,
        shapes: &STARSHIP_SHAPES,
    },
    Builtin {
        id: "studio",
        name: "Studio",
        tokens: &STUDIO,
        shapes: &STUDIO_SHAPES,
    },
];

/// Eingebautes Theme nach Kennung.
pub fn by_id(id: &str) -> Option<&'static Builtin> {
    BUILTIN.iter().find(|b| b.id == id)
}

/// Dark Amber mit blauem Hauptakzent; die Bedienung (Routing, Regler)
/// wechselt nach Türkis, damit die beiden Akzente unterscheidbar bleiben.
pub const DARK_BLUE: Tokens = Tokens {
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
    control: hex(0x3DD6C6),
    control_glow: hex(0x173B3A),
    control_text: hex(0x3DD6C6),
    alert: hex(0xF07070),
    ok: hex(0x5CC87A),
    logo: hex(0xFB6125),
    knob_body: hex(0x2A2A30),
    knob_track: hex(0x414149),
    knob_accent: hex(0x36C2B4),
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
    accent: hex(0x4DA3FF),
    accent_glow: hexa(0x4DA3FF, 0.16),
    accent_text: hex(0x4DA3FF),
    error: hex(0xFF5C5C),
    danger: hex(0xFF6B5B),
    warn: hex(0xE8A33D),
    scrim: hexa(0x0A0B0D, 0.7),
    frame_input: hex(0x4DA3FF),
    frame_bus: hex(0x3DD6C6),
    frame_dialog: hex(0x4DA3FF),
    frame_hardware: hex(0x4DA3FF),
    frame_virtual: hex(0x4DA3FF),
    frame_bus_a: hex(0x3DD6C6),
    frame_bus_b: hex(0x3DD6C6),
    strip_frame_hardware: hex(0x4DA3FF),
    strip_frame_virtual: hex(0x4DA3FF),
    strip_frame_bus_a: hex(0x3DD6C6),
    strip_frame_bus_b: hex(0x3DD6C6),
    tab_block: hex(0x4DA3FF),
    tab_block_active: hex(0x3DD6C6),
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
    base_text: Color {
        r: 0.90,
        g: 0.90,
        b: 0.90,
        a: 1.0,
    },
    base_success: hex(0x12664F),
    base_warning: hex(0xFFC14E),
    base_danger: hex(0xC3423F),
};

/// Neutrales Grau, etwas heller; grüner Hauptakzent, sandfarbene Bedienung,
/// Meter-Grün kühler als der Akzent.
pub const GRAPHITE_GREEN: Tokens = Tokens {
    rack_bg: hex(0x202020),
    strip_bg: hex(0x292929),
    surface: hex(0x313131),
    surface_hover: hex(0x3D3D3D),
    border: hex(0x4B4B4B),
    border_soft: hex(0x393939),
    text_1: hex(0xEDEDED),
    text_2: hex(0xBDBDBD),
    text_3: hex(0x8E8E8E),
    text_dim: hex(0x7E7E7E),
    text_disabled: hex(0x585858),
    field_off_bg: hex(0x4A4A4A),
    field_off_text: hex(0x303030),
    control: hex(0xE6C46A),
    control_glow: hex(0x3D3524),
    control_text: hex(0xE6C46A),
    alert: hex(0xF27C7C),
    ok: hex(0x6BD48A),
    logo: hex(0xFB6125),
    knob_body: hex(0x333333),
    knob_track: hex(0x4F4F4F),
    knob_accent: hex(0xE6C46A),
    knob_label: hex(0xA3A3A3),
    knob_hover: hex(0x424242),
    fader_slot: hex(0x181818),
    fader_cap: hex(0x383838),
    fader_border: hex(0x5C5C5C),
    scale_zero: hex(0xCFCFCF),
    scale_tick: hex(0x575757),
    pad_bg: hex(0x1E1E1E),
    button_bg: hex(0x3A3A3A),
    button_text: hex(0xADADAD),
    button_border: hex(0x525252),
    mute: hex(0xC64A50),
    solo: hex(0xD9B042),
    mute_text: hex(0x161616),
    solo_text: hex(0x161616),
    text_on_color: hex(0x161616),
    panel_deep: hex(0x121212),
    panel_side: hex(0x1A1A1A),
    panel_bg: hex(0x212121),
    panel_surface: hex(0x2A2A2A),
    panel_hover: hex(0x353535),
    panel_border: hex(0x454545),
    panel_text_1: hex(0xEDEDED),
    panel_text_2: hex(0xABABAB),
    panel_text_3: hex(0x7A7A7A),
    accent: hex(0x4CD07D),
    accent_glow: hexa(0x4CD07D, 0.16),
    accent_text: hex(0x4CD07D),
    error: hex(0xFF6B6B),
    danger: hex(0xFF7A6B),
    warn: hex(0xE8A84A),
    scrim: hexa(0x000000, 0.6),
    frame_input: hex(0x4CD07D),
    frame_bus: hex(0xE6C46A),
    frame_dialog: hex(0x4CD07D),
    frame_hardware: hex(0x4CD07D),
    frame_virtual: hex(0x4CD07D),
    frame_bus_a: hex(0xE6C46A),
    frame_bus_b: hex(0xE6C46A),
    strip_frame_hardware: hex(0x4CD07D),
    strip_frame_virtual: hex(0x4CD07D),
    strip_frame_bus_a: hex(0xE6C46A),
    strip_frame_bus_b: hex(0xE6C46A),
    tab_block: hex(0x4CD07D),
    tab_block_active: hex(0xE6C46A),
    meter_low: hex(0x33C7A4),
    meter_mid: hex(0xE8C200),
    meter_high: hex(0xFF5040),
    meter_clip: hex(0xFF2E43),
    meter_bg: hex(0x121212),
    meter_peak_low: hex(0x1E5145),
    meter_peak_mid: hex(0x5D500C),
    meter_peak_high: hex(0x652822),
    meter_peak_clip: hex(0x651C23),
    ink: hex(0xFFFFFF),
    graph_ref: hex(0xA8A8A8),
    meter_hold: hex(0xDBDBDB),
    meter_rms_line: hex(0xD0D0D0),
    base_bg: hex(0x2A2A2A),
    base_text: Color {
        r: 0.90,
        g: 0.90,
        b: 0.90,
        a: 1.0,
    },
    base_success: hex(0x2E7D4F),
    base_warning: hex(0xE8C200),
    base_danger: hex(0xC3423F),
};

/// Hell: dunkle Schrift, `ink` schwarz (Raster, Ticks), Meter und Akzente
/// dunkler gesättigt.
pub const LIGHT: Tokens = Tokens {
    rack_bg: hex(0xE6E9EE),
    strip_bg: hex(0xF5F6F8),
    surface: hex(0xE2E5EA),
    surface_hover: hex(0xD2D7DE),
    border: hex(0xB4BBC6),
    border_soft: hex(0xCDD2D9),
    text_1: hex(0x15191E),
    text_2: hex(0x424A56),
    text_3: hex(0x5E6673),
    text_dim: hex(0x6E7682),
    text_disabled: hex(0x9EA5AF),
    field_off_bg: hex(0xCDD2D9),
    field_off_text: hex(0x5E6673),
    control: hex(0x1A63C4),
    control_glow: hex(0xD3E3F8),
    control_text: hex(0x1A63C4),
    alert: hex(0xC62828),
    ok: hex(0x237A43),
    logo: hex(0xFB6125),
    knob_body: hex(0xF2F4F7),
    knob_track: hex(0xB4BBC6),
    knob_accent: hex(0x1A63C4),
    knob_label: hex(0x545C68),
    knob_hover: hex(0xDCE1E7),
    fader_slot: hex(0xC4CAD3),
    fader_cap: hex(0xFFFFFF),
    fader_border: hex(0x7F8794),
    scale_zero: hex(0x20252B),
    scale_tick: hex(0xA6ADB7),
    pad_bg: hex(0xE4E8ED),
    button_bg: hex(0xE2E5EA),
    button_text: hex(0x424A56),
    button_border: hex(0xB4BBC6),
    mute: hex(0xE25C62),
    solo: hex(0xE8B030),
    mute_text: hex(0x111111),
    solo_text: hex(0x111111),
    text_on_color: hex(0x111111),
    panel_deep: hex(0xE1E5EA),
    panel_side: hex(0xE6E9EE),
    panel_bg: hex(0xF5F6F8),
    panel_surface: hex(0xE6E9ED),
    panel_hover: hex(0xD9DEE4),
    panel_border: hex(0xBEC5CF),
    panel_text_1: hex(0x15191E),
    panel_text_2: hex(0x47505C),
    panel_text_3: hex(0x646C78),
    accent: hex(0xA85F00),
    accent_glow: hexa(0xC77700, 0.16),
    accent_text: hex(0xA85F00),
    error: hex(0xC62828),
    danger: hex(0xB83A0C),
    warn: hex(0x9A5C00),
    scrim: hexa(0x15191E, 0.35),
    frame_input: hex(0xA85F00),
    frame_bus: hex(0x1A63C4),
    frame_dialog: hex(0xA85F00),
    frame_hardware: hex(0xA85F00),
    frame_virtual: hex(0xA85F00),
    frame_bus_a: hex(0x1A63C4),
    frame_bus_b: hex(0x1A63C4),
    strip_frame_hardware: hex(0xA85F00),
    strip_frame_virtual: hex(0xA85F00),
    strip_frame_bus_a: hex(0x1A63C4),
    strip_frame_bus_b: hex(0x1A63C4),
    tab_block: hex(0xA85F00),
    tab_block_active: hex(0x1A63C4),
    meter_low: hex(0x15893F),
    meter_mid: hex(0x9A7400),
    meter_high: hex(0xD23125),
    meter_clip: hex(0xB0001A),
    meter_bg: hex(0xE1E5EA),
    meter_peak_low: hex(0x9AC5AE),
    meter_peak_mid: hex(0xC8BD98),
    meter_peak_high: hex(0xDCA6A5),
    meter_peak_clip: hex(0xD095A1),
    ink: hex(0x000000),
    graph_ref: hex(0x5E6673),
    meter_hold: hex(0x222223),
    meter_rms_line: hex(0x303030),
    base_bg: hex(0xF5F6F8),
    base_text: hex(0x15191E),
    base_success: hex(0x237A43),
    base_warning: hex(0x9A5C00),
    base_danger: hex(0xC62828),
};

/// Schwarz/Weiß, Akzent Gelb, Bedienung Cyan, kräftige Ränder.
pub const HIGH_CONTRAST: Tokens = Tokens {
    rack_bg: hex(0x000000),
    strip_bg: hex(0x0A0A0A),
    surface: hex(0x141414),
    surface_hover: hex(0x2E2E2E),
    border: hex(0xBFBFBF),
    border_soft: hex(0x7A7A7A),
    text_1: hex(0xFFFFFF),
    text_2: hex(0xF2F2F2),
    text_3: hex(0xD6D6D6),
    text_dim: hex(0xC8C8C8),
    text_disabled: hex(0x8C8C8C),
    field_off_bg: hex(0x1F1F1F),
    field_off_text: hex(0xD6D6D6),
    control: hex(0x00E5FF),
    control_glow: hex(0x00363D),
    control_text: hex(0x00E5FF),
    alert: hex(0xFF6464),
    ok: hex(0x4CFF88),
    logo: hex(0xFB6125),
    knob_body: hex(0x000000),
    knob_track: hex(0x9E9E9E),
    knob_accent: hex(0x00E5FF),
    knob_label: hex(0xE6E6E6),
    knob_hover: hex(0x333333),
    fader_slot: hex(0x000000),
    fader_cap: hex(0x2E2E2E),
    fader_border: hex(0xFFFFFF),
    scale_zero: hex(0xFFFFFF),
    scale_tick: hex(0xBFBFBF),
    pad_bg: hex(0x000000),
    button_bg: hex(0x000000),
    button_text: hex(0xFFFFFF),
    button_border: hex(0xFFFFFF),
    mute: hex(0xFF3B3B),
    solo: hex(0xFFD600),
    mute_text: hex(0x000000),
    solo_text: hex(0x000000),
    text_on_color: hex(0x000000),
    panel_deep: hex(0x000000),
    panel_side: hex(0x000000),
    panel_bg: hex(0x0A0A0A),
    panel_surface: hex(0x141414),
    panel_hover: hex(0x2E2E2E),
    panel_border: hex(0xC8C8C8),
    panel_text_1: hex(0xFFFFFF),
    panel_text_2: hex(0xF2F2F2),
    panel_text_3: hex(0xD6D6D6),
    accent: hex(0xFFD600),
    accent_glow: hexa(0xFFD600, 0.22),
    accent_text: hex(0xFFD600),
    error: hex(0xFF6464),
    danger: hex(0xFF8A50),
    warn: hex(0xFFB000),
    scrim: hexa(0x000000, 0.8),
    frame_input: hex(0xFFD600),
    frame_bus: hex(0x00E5FF),
    frame_dialog: hex(0xFFD600),
    frame_hardware: hex(0xFFD600),
    frame_virtual: hex(0xFFD600),
    frame_bus_a: hex(0x00E5FF),
    frame_bus_b: hex(0x00E5FF),
    strip_frame_hardware: hex(0xFFD600),
    strip_frame_virtual: hex(0xFFD600),
    strip_frame_bus_a: hex(0x00E5FF),
    strip_frame_bus_b: hex(0x00E5FF),
    tab_block: hex(0xFFD600),
    tab_block_active: hex(0x00E5FF),
    meter_low: hex(0x00FF66),
    meter_mid: hex(0xFFD600),
    meter_high: hex(0xFF3B3B),
    meter_clip: hex(0xFF0033),
    meter_bg: hex(0x000000),
    meter_peak_low: hex(0x005924),
    meter_peak_mid: hex(0x594B00),
    meter_peak_high: hex(0x591515),
    meter_peak_clip: hex(0x590012),
    ink: hex(0xFFFFFF),
    graph_ref: hex(0xC8C8C8),
    meter_hold: hex(0xD9D9D9),
    meter_rms_line: hex(0xD0D0D0),
    base_bg: hex(0x000000),
    base_text: hex(0xFFFFFF),
    base_success: hex(0x00C853),
    base_warning: hex(0xFFD600),
    base_danger: hex(0xFF3B3B),
};

/// Raumschiff-Konsole (im Stil der Bordcomputer aus Science-Fiction-Serien):
/// dunkelgrauer Grund, flache Farbflächen ohne Ränder, dunkler Text auf
/// Farbe, pfirsichfarbener auf Grau. Pegel Lavendel → Orange → Rot. Eingangskanäle orange, Busse lavendel,
/// Dialoge blauviolett; inaktive Knöpfe gedämpftes Lavendel (`border`),
/// aktive hellblau (`control`).
pub const STARSHIP_CONSOLE: Tokens = Tokens {
    rack_bg: hex(0x1A1A1A),
    strip_bg: hex(0x252525),
    surface: hex(0x333333),
    surface_hover: hex(0x404040),
    border: hex(0x7E6E9E),
    border_soft: hex(0x3A3A3A),
    text_1: hex(0xFFCC99),
    text_2: hex(0xE0A878),
    text_3: hex(0xA88A70),
    text_dim: hex(0x94806A),
    text_disabled: hex(0x4A3F38),
    field_off_bg: hex(0x333333),
    field_off_text: hex(0xB9A6C9),
    control: hex(0x99CCFF),
    control_glow: hex(0x2A3440),
    control_text: hex(0x99CCFF),
    alert: hex(0xFF6666),
    ok: hex(0x99CC99),
    logo: hex(0xFB6125),
    knob_body: hex(0x333333),
    knob_track: hex(0x474747),
    knob_accent: hex(0xFF9900),
    knob_label: hex(0xCC99CC),
    knob_hover: hex(0x404040),
    fader_slot: hex(0x141414),
    fader_cap: hex(0x474747),
    fader_border: hex(0x7E6E9E),
    scale_zero: hex(0xFFCC99),
    scale_tick: hex(0x6B5A80),
    pad_bg: hex(0x1A1A1A),
    button_bg: hex(0x3A3A3A),
    button_text: hex(0xFFCC99),
    button_border: hex(0xCC99CC),
    mute: hex(0xCC6666),
    solo: hex(0xFFCC66),
    mute_text: hex(0x000000),
    solo_text: hex(0x000000),
    text_on_color: hex(0x000000),
    panel_deep: hex(0x141414),
    panel_side: hex(0x252525),
    panel_bg: hex(0x252525),
    panel_surface: hex(0x333333),
    panel_hover: hex(0x404040),
    panel_border: hex(0x9999FF),
    panel_text_1: hex(0xFFCC99),
    panel_text_2: hex(0xCC99CC),
    panel_text_3: hex(0x9A8AA8),
    accent: hex(0xFF9900),
    accent_glow: hexa(0xFF9900, 0.18),
    accent_text: hex(0xFF9900),
    error: hex(0xFF6666),
    danger: hex(0xFF5555),
    warn: hex(0xFFCC66),
    scrim: hexa(0x000000, 0.75),
    frame_input: hex(0xFF9900),
    frame_bus: hex(0xCC99CC),
    frame_dialog: hex(0x9999FF),
    // Gruppenrahmen wie in den Skizzen (Assets/example_star_ship_*.png).
    frame_hardware: hex(0xFF9900),
    frame_virtual: hex(0xCC99CC),
    frame_bus_a: hex(0xCC6666),
    frame_bus_b: hex(0xFF9966),
    // Kanäle in der Farbe ihrer Gruppe, B-Busse braun (Skizzen).
    strip_frame_hardware: hex(0xFF9900),
    strip_frame_virtual: hex(0xCC99CC),
    strip_frame_bus_a: hex(0xCC6666),
    strip_frame_bus_b: hex(0xC07A50),
    tab_block: hex(0x9999CC),
    tab_block_active: hex(0xCC99CC),
    meter_low: hex(0x9999FF),
    meter_mid: hex(0xFF9900),
    meter_high: hex(0xCC6666),
    meter_clip: hex(0xFF3333),
    meter_bg: hex(0x141414),
    meter_peak_low: hex(0x434366),
    meter_peak_mid: hex(0x66430D),
    meter_peak_high: hex(0x543131),
    meter_peak_clip: hex(0x661F1F),
    ink: hex(0xFFFFFF),
    graph_ref: hex(0x9999CC),
    meter_hold: hex(0xDCDCDC),
    meter_rms_line: hex(0xD0D0D0),
    base_bg: hex(0x333333),
    base_text: hex(0xFFCC99),
    base_success: hex(0x339966),
    base_warning: hex(0xFFCC66),
    base_danger: hex(0xCC4444),
};

/// Formen von Starship Console: Pillen, Ellbogen, Balkenregler, Fader als
/// gefüllte Bahn, schmale
/// Schrift in Großbuchstaben, keine Ränder, Pegel als Blockkette, Reiter der
/// Einstellungen als Farbblöcke.
pub const STARSHIP_SHAPES: Shapes = Shapes {
    radius_small: 0.0,
    radius_mid: 0.0,
    radius_large: 0.0,
    radius_dialog: 0.0,
    border: 0.0,
    button: ButtonStyle::Filled,
    pill: true,
    knob: KnobStyle::Bar,
    fader_cap: CapStyle::Track,
    meter: MeterStyle::Blocks,
    meter_peak: MeterPeak::Opacity,
    meter_mode: super::shapes::MeterMode::Rms,
    meter_peak_opacity: 0.35,
    meter_unlit_opacity: 0.16,
    meter_width: 14.0,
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
    header: HeaderStyle::Bar,
    frame: FrameStyle::Elbow,
    // Rahmen um die Gruppen wie in den Skizzen (BUG-045).
    group_frame: GroupFrame::Elbow,
    bus_frame_split: false,
    hardware_frame_left: true,
    virtual_frame_left: true,
    bus_frame_left: true,
    bus_b_frame_left: true,
    font: FontStyle::Condensed,
    uppercase: true,
    route_arrow: false,
    fader_readout: true,
    fader_scale: true,
    fader_well: false,
    fader_well_width: 0.0,
    fader_cap_width: 0.0,
    knob_size: 28.0,
    fader_travel_inset: -1.0,
    tabs: TabStyle::Blocks,
};

/// Helles Studiopult: cremefarbene Flächen, plastische Regler und Kappen,
/// leuchtende Knöpfe (Routing grün, Akzent orange), dunkle Meter-Rinne.
pub const STUDIO: Tokens = Tokens {
    rack_bg: hex(0xD9D5CD),
    strip_bg: hex(0xE7E4DD),
    surface: hex(0xF2F0EB),
    surface_hover: hex(0xE0DCD4),
    border: hex(0xB5AFA4),
    border_soft: hex(0xCCC7BE),
    text_1: hex(0x1E1C19),
    text_2: hex(0x46423C),
    text_3: hex(0x6A655D),
    text_dim: hex(0x736E66),
    text_disabled: hex(0xA7A197),
    field_off_bg: hex(0xD5D1C9),
    field_off_text: hex(0x6A655D),
    control: hex(0x35924D),
    control_glow: hex(0xD7EAD9),
    control_text: hex(0x35924D),
    alert: hex(0xB8322A),
    ok: hex(0x2F8346),
    logo: hex(0xFB6125),
    knob_body: hex(0xF3F0E9),
    knob_track: hex(0xB5AFA4),
    knob_accent: hex(0xC9521C),
    knob_label: hex(0x5C574F),
    knob_hover: hex(0xDDD9D1),
    fader_slot: hex(0x2B2926),
    fader_cap: hex(0xEFECE5),
    fader_border: hex(0x8C857A),
    scale_zero: hex(0x2A2723),
    scale_tick: hex(0x9E978C),
    pad_bg: hex(0xDCD8D0),
    button_bg: hex(0xF2F0EB),
    button_text: hex(0x46423C),
    button_border: hex(0xB5AFA4),
    mute: hex(0xE06A50),
    solo: hex(0xE3A62F),
    mute_text: hex(0x141210),
    solo_text: hex(0x141210),
    text_on_color: hex(0x141210),
    panel_deep: hex(0x23211E),
    panel_side: hex(0xDDD9D1),
    panel_bg: hex(0xE7E4DD),
    panel_surface: hex(0xF2F0EB),
    panel_hover: hex(0xE0DCD4),
    panel_border: hex(0xB5AFA4),
    panel_text_1: hex(0x1E1C19),
    panel_text_2: hex(0x46423C),
    panel_text_3: hex(0x6A655D),
    accent: hex(0xD2561E),
    accent_glow: hexa(0xD2561E, 0.14),
    accent_text: hex(0xD2561E),
    error: hex(0xB8322A),
    danger: hex(0xA83A14),
    warn: hex(0x8F5A00),
    scrim: hexa(0x1E1C19, 0.35),
    frame_input: hex(0xD2561E),
    frame_bus: hex(0x35924D),
    frame_dialog: hex(0xD2561E),
    frame_hardware: hex(0xD2561E),
    frame_virtual: hex(0xD2561E),
    frame_bus_a: hex(0x35924D),
    frame_bus_b: hex(0x35924D),
    strip_frame_hardware: hex(0xD2561E),
    strip_frame_virtual: hex(0xD2561E),
    strip_frame_bus_a: hex(0x35924D),
    strip_frame_bus_b: hex(0x35924D),
    tab_block: hex(0xE0A23A),
    tab_block_active: hex(0x5DB874),
    meter_low: hex(0x3FD06A),
    meter_mid: hex(0xF2C230),
    meter_high: hex(0xFF5A40),
    meter_clip: hex(0xFF3B4E),
    meter_bg: hex(0x23211E),
    meter_peak_low: hex(0x2D5E39),
    meter_peak_mid: hex(0x6B5924),
    meter_peak_high: hex(0x70352A),
    meter_peak_clip: hex(0x702A2F),
    ink: hex(0x000000),
    graph_ref: hex(0x6A655D),
    meter_hold: hex(0x050504),
    meter_rms_line: hex(0xD0D0D0),
    base_bg: hex(0xF2F0EB),
    base_text: hex(0x1E1C19),
    base_success: hex(0x2F8346),
    base_warning: hex(0x8F5A00),
    base_danger: hex(0xB8322A),
};

/// Formen von Light: wie die klassischen, aber der Bereich zwischen RMS und
/// Spitze deckender (35 % der Zonenfarbe waren auf hellem Grund blass).
pub const LIGHT_SHAPES: Shapes = Shapes {
    meter_peak_opacity: 0.6,
    ..SHAPES_DEFAULT
};

/// Formen von Studio: leuchtende Pillen-Knöpfe, Kuppel-Regler, Griff-Kappe,
/// etwas rundere Kästen; Pegel als LED-Kette in dunkler Rinne.
pub const STUDIO_SHAPES: Shapes = Shapes {
    radius_small: 3.0,
    radius_mid: 4.0,
    radius_large: 6.0,
    radius_dialog: 8.0,
    button: ButtonStyle::Glow,
    pill: true,
    knob: KnobStyle::Dome,
    fader_cap: CapStyle::Grip,
    fader_well: true,
    meter: MeterStyle::LedFramed,
    route_arrow: true,
    ..SHAPES_DEFAULT
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::tokens::contrast;

    /// (Vordergründe, Hintergründe, Mindestkontrast).
    const RULES: &[(&[&str], &[&str], f32)] = &[
        (&["text_1"], &["strip_bg", "surface", "rack_bg"], 7.0),
        (&["text_2"], &["strip_bg", "surface", "rack_bg"], 4.5),
        (&["text_3", "text_dim"], &["strip_bg", "surface"], 2.5),
        (&["panel_text_1"], &["panel_bg", "panel_surface"], 7.0),
        (&["panel_text_2"], &["panel_bg", "panel_surface"], 4.5),
        (&["panel_text_3"], &["panel_bg", "panel_surface"], 2.5),
        (&["accent", "error"], &["panel_bg", "panel_surface"], 3.0),
        (&["control"], &["strip_bg", "surface"], 3.0),
        (&["mute_text"], &["mute"], 3.0),
        (&["solo_text"], &["solo"], 3.0),
        (&["control_text"], &["control_glow"], 3.0),
        (&["accent_text"], &["panel_surface"], 3.0),
        (
            &["meter_low", "meter_mid", "meter_high", "meter_clip"],
            &["meter_bg"],
            3.0,
        ),
        (&["knob_accent", "knob_label"], &["strip_bg"], 3.0),
        (&["base_text"], &["base_bg"], 7.0),
    ];

    const HIGH_CONTRAST_RULES: &[(&[&str], &[&str], f32)] = &[
        (
            &["text_1", "text_2", "panel_text_1", "panel_text_2"],
            &["strip_bg", "surface", "panel_bg", "panel_surface"],
            7.0,
        ),
        (
            &["text_3", "text_dim", "panel_text_3"],
            &["strip_bg", "surface", "panel_bg", "panel_surface"],
            4.5,
        ),
        (&["field_off_text"], &["field_off_bg"], 4.5),
    ];

    /// Themes mit gefüllten Knöpfen, Ellbogen oder Titelbalken: dunkler Text
    /// steht auf diesen Farben (`style::apply` wählt ihn, wenn er besser ist;
    /// hier wird verlangt, dass er gut genug ist).
    const FILLED_RULES: &[(&[&str], &[&str], f32)] = &[(
        &["text_on_color"],
        &[
            "control",
            "border",
            "panel_border",
            "button_border",
            "accent",
            "frame_input",
            "frame_bus",
            "frame_dialog",
            "frame_hardware",
            "frame_virtual",
            "frame_bus_a",
            "frame_bus_b",
            "strip_frame_hardware",
            "strip_frame_virtual",
            "strip_frame_bus_a",
            "strip_frame_bus_b",
        ],
        4.5,
    )];

    /// `ButtonStyle::Glow`: nur eingeschaltete (bunte) Knöpfe werden gefüllt,
    /// mit dunkler Schrift auf der Bedien- und der Akzentfarbe.
    const GLOW_RULES: &[(&[&str], &[&str], f32)] =
        &[(&["text_on_color"], &["control", "accent"], 4.5)];

    /// Reiter als Farbblöcke: dunkler Text auf beiden Blockfarben.
    const TAB_BLOCK_RULES: &[(&[&str], &[&str], f32)] =
        &[(&["text_on_color"], &["tab_block", "tab_block_active"], 4.5)];

    #[test]
    fn every_theme_keeps_its_contrasts() {
        let mut bad = Vec::new();
        for b in BUILTIN {
            let mut extra: Vec<_> = Vec::new();
            if b.id == "high-contrast" {
                extra.extend(HIGH_CONTRAST_RULES);
            }
            if b.shapes.button == ButtonStyle::Filled || b.shapes.frame == FrameStyle::Elbow {
                extra.extend(FILLED_RULES);
            }
            if b.shapes.button == ButtonStyle::Glow {
                extra.extend(GLOW_RULES);
            }
            if b.shapes.tabs == TabStyle::Blocks {
                extra.extend(TAB_BLOCK_RULES);
            }
            for (fgs, bgs, min) in RULES.iter().chain(extra.iter()) {
                for fg in *fgs {
                    for bg in *bgs {
                        let c = contrast(b.tokens.get(fg).unwrap(), b.tokens.get(bg).unwrap());
                        if c < *min {
                            bad.push(format!("{}: {fg} auf {bg} = {c:.2} < {min}", b.id));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Die mitgelieferten eigenen Themes (`Manual/themes/`) laden ohne Fehler
    /// und halten dieselben Regeln ein wie die eingebauten.
    #[test]
    fn bundled_user_themes_load_cleanly_and_keep_the_contrasts() {
        let mut bad = Vec::new();
        for (file, text) in crate::theme::user::BUNDLED {
            if matches!(
                *file,
                "led.toml" | "led2.toml" | "led3.toml" | "led-light.toml"
            ) {
                continue;
            }
            let parsed = crate::theme::user::parse(text);
            assert!(parsed.errors.is_empty(), "{file}: {:?}", parsed.errors);
            let tokens = parsed.tokens.expect("colors");
            let sh = parsed.shapes;
            let mut extra: Vec<_> = Vec::new();
            if sh.button == ButtonStyle::Filled || sh.frame == FrameStyle::Elbow {
                extra.extend(FILLED_RULES);
            }
            if sh.button == ButtonStyle::Glow {
                extra.extend(GLOW_RULES);
            }
            if sh.tabs == TabStyle::Blocks {
                extra.extend(TAB_BLOCK_RULES);
            }
            for (fgs, bgs, min) in RULES.iter().chain(extra.iter()) {
                for fg in *fgs {
                    for bg in *bgs {
                        let c = contrast(tokens.get(fg).unwrap(), tokens.get(bg).unwrap());
                        if c < *min {
                            bad.push(format!("{file}: {fg} auf {bg} = {c:.2} < {min}"));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn only_overlays_may_be_translucent() {
        for b in BUILTIN {
            for name in Tokens::NAMES {
                let a = b.tokens.get(name).unwrap().a;
                let overlay = matches!(*name, "accent_glow" | "scrim");
                assert!(
                    if overlay {
                        a > 0.0 && a < 1.0
                    } else {
                        a == 1.0
                    },
                    "{}: {name} a={a}",
                    b.id
                );
            }
        }
    }

    /// Phase 5: Die bisherigen Themes behalten das heutige Aussehen.
    #[test]
    fn classic_themes_keep_the_default_shapes() {
        assert_eq!(
            by_id("starship-console").unwrap().shapes.frame,
            FrameStyle::Elbow
        );
        assert_eq!(by_id("studio").unwrap().shapes.knob, KnobStyle::Dome);
        for id in ["dark-amber", "dark-blue", "graphite-green", "high-contrast"] {
            assert_eq!(*by_id(id).unwrap().shapes, SHAPES_DEFAULT, "{id}");
        }
        // Light: nur der Peak-Bereich der Pegel ist deckender.
        assert_eq!(
            *by_id("light").unwrap().shapes,
            Shapes {
                meter_peak_opacity: 0.6,
                ..SHAPES_DEFAULT
            }
        );
    }

    #[test]
    fn ids_are_unique_and_dark_amber_comes_first() {
        assert_eq!(BUILTIN[0].id, "dark-amber");
        assert_eq!(*BUILTIN[0].tokens, DARK_AMBER);
        let mut ids: Vec<_> = BUILTIN.iter().map(|b| b.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), BUILTIN.len());
        assert!(by_id("light").is_some() && by_id("nope").is_none());
    }
}
