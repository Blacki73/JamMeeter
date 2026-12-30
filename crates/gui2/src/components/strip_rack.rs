use crate::theme::t;
use iced::widget::{button, column, container, row};
use iced::{Background, Element, Length, Padding, Theme};

use std::collections::HashMap;

use crate::components::bus_strip;
use crate::components::color_pad;
use crate::components::input_strip;
use crate::components::meter;
use crate::state::mixer::{BusState, Device, Strip};
use lm_protocol::{BusKind, MAX_BUSES};
use crate::theme::text;
use lm_i18n::tr;

/// Rack-Höhe beim Start; mit [`WINDOW_EXTRA_HEIGHT`] ein 670 px hohes Fenster
/// (Nutzerwunsch 2026-12-04, vorher 904). Mehr Höhe gibt nur dem Fader Platz.
const WINDOW_HEIGHT: f32 = 566.0;
/// So viel niedriger ist der Rack in der Kompaktansicht: alles unter Fader
/// und dB-Anzeige fällt weg (Eingangskanal: Trennlinie, EQ/DYN/FX,
/// GATE/COMP, Color-Pad, Programmliste – der höchste Teil). Der Fader bleibt
/// so lang wie in der normalen Ansicht.
pub const COMPACT_HIDDEN_HEIGHT: f32 = 270.0;
/// Ultrakompakt fällt zusätzlich die Geräte-/Formatzeile im Kopf und die
/// dB-Zeile weg (BUG-033); die Knopfspalte auch, daher wächst die Höhe dort
/// nicht mit der Buszahl.
pub const ULTRA_EXTRA_HIDDEN_HEIGHT: f32 = 58.0;

/// Ansicht der Kanäle (Knopf ↓ in der Titelleiste, reihum).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Density {
    #[default]
    Normal,
    /// Alles unter Fader und dB-Anzeige fällt weg.
    Compact,
    /// Nur Kanalname, Pegelanzeige und Fader.
    Ultra,
}

impl Density {
    /// Kompakt oder ultrakompakt: der untere Teil fehlt.
    pub fn compact(self) -> bool {
        self != Density::Normal
    }

    pub fn ultra(self) -> bool {
        self == Density::Ultra
    }

    /// Formen-Ebene des Themes (`theme::shapes_for`, `[shape.compact]`,
    /// `[shape.ultra]`).
    pub fn layer(self) -> usize {
        match self {
            Density::Normal => 0,
            Density::Compact => 1,
            Density::Ultra => 2,
        }
    }

    /// Nächste Stufe: normal → kompakt → ultrakompakt → normal.
    pub fn next(self) -> Density {
        match self {
            Density::Normal => Density::Compact,
            Density::Compact => Density::Ultra,
            Density::Ultra => Density::Normal,
        }
    }

    /// Ausgeblendete Höhe gegenüber der normalen Ansicht (ohne Buszuschlag).
    pub fn hidden_height(self) -> f32 {
        match self {
            Density::Normal => 0.0,
            Density::Compact => COMPACT_HIDDEN_HEIGHT,
            Density::Ultra => COMPACT_HIDDEN_HEIGHT + ULTRA_EXTRA_HIDDEN_HEIGHT,
        }
    }

    /// Zuschlag für mehr als vier Busse (Knopfspalte); ultrakompakt keiner.
    fn bus_height(self, bus_count: usize) -> f32 {
        if self.ultra() { 0.0 } else { extra_bus_height(bus_count) }
    }

    /// Gesamthöhe, um die sich das Fenster beim Wechsel `self` → `to` ändert.
    pub fn height_change(self, to: Density, bus_count: usize) -> f32 {
        (self.hidden_height() - self.bus_height(bus_count)) - (to.hidden_height() - to.bus_height(bus_count))
    }
}
/// Rand links, oben und unten; rechts `Shapes::bus_spacing`. Die Abstände
/// zwischen Gruppen und Kanälen kommen aus dem Theme (BUG-040).
const RACK_PADDING: f32 = 16.0;


const GROUP_LABEL_HEIGHT: f32 = 14.0;

/// Breite einer Gruppe ohne Strips: nur die Überschrift („Hardware“ ≈ 56 px
/// bei 11 px Schrift, dazu der „+“-Knopf ≈ 20 px). Wird im Layout *und* in
/// `desired_size` verwendet, damit die berechnete Fensterbreite zum
/// tatsächlichen Layout passt (BUG-008).
const EMPTY_GROUP_WIDTH: f32 = 84.0;

const GROUP_LABEL_GAP: f32 = 8.0;

#[derive(Debug, Clone)]
pub enum RackMessage {
    InputStrip(input_strip::InputStripMessage),
    BusStrip(bus_strip::BusStripMessage),
    /// „+“ neben „Hardware“ bzw. „Virtual“: `"hardware"` oder `"virtual"`.
    AddStrip(&'static str),
    /// „+A“ / „+B“ neben „Buses“.
    AddBus(BusKind),
    /// Beim Ziehen eines Programms: Maus über / weg von einem virtuellen Kanal.
    DropEnter(String),
    DropLeave(String),
}

/// Ob Kanäle hinzugefügt/entfernt werden können und welcher Kanal gerade
/// auf die Bestätigung des Entfernens wartet.
#[derive(Debug, Clone, Copy, Default)]
pub struct StripEdit<'a> {
    pub enabled: bool,
    pub remove_armed: Option<&'a str>,
    /// Kanal, der gerade umbenannt wird, und der Text im Namensfeld.
    pub renaming: Option<(&'a str, &'a str)>,
    /// Bus und Text des Latenz-Korrekturfelds, das gerade bearbeitet wird.
    pub latency_edit: Option<(&'a str, &'a str)>,
    /// Ein Programm wird gezogen: Kanal, aus dem es kommt.
    pub dragging_from: Option<&'a str>,
    /// Kanal unter der Maus beim Ziehen.
    pub drop_hover: Option<&'a str>,
    /// Kompaktansicht: nur Kopf, Fader, Pegel und Ausgänge.
    pub density: Density,
    /// Bus, der auf die Bestätigung des Entfernens wartet („A3“).
    pub bus_remove_armed: Option<&'a str>,
    /// MIDI-Lernmodus an: Verknüpfungen und wartendes Ziel.
    pub midi: Option<crate::components::midi_learn::Learn<'a>>,
    /// Gescrollte Knopfspalten: Kanal → erster sichtbarer Knopf.
    pub button_scroll: Option<&'a HashMap<String, input_strip::ButtonScroll>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RackSize {
    pub width: f32,
    pub height: f32,
}

/// Berechnet die benötigte Fensterbreite aus der Anzahl
/// der Strips und Busse.
///
/// Die Höhe ist fest ([`WINDOW_HEIGHT`]; das Fenster startet 670 px hoch),
/// mehr als vier Busse machen sie höher ([`extra_bus_height`]).
pub fn desired_size(strips: &[Strip], buses: &[BusState], density: Density) -> RackSize {
    let hardware_count = strips
        .iter()
        .filter(|strip| strip.kind == "hardware")
        .count();

    let virtual_count = strips
        .iter()
        .filter(|strip| strip.kind == "virtual")
        .count();

    let a = buses.iter().filter(|b| b.id.starts_with('A')).count();
    size_for_counts(hardware_count, virtual_count, (a, buses.len() - a), density)
}

/// Rack-Größe allein aus den Kanalzahlen (Hardware-, virtuelle Strips,
/// A- und B-Busse), mit Breiten und Abständen der Ansicht `density`.
pub fn size_for_counts(hardware_count: usize, virtual_count: usize, buses: (usize, usize), density: Density) -> RackSize {
    let s = crate::theme::shapes_for(density.layer());
    let width = RACK_PADDING
        + input_group_width(hardware_count, s, s.hardware_channel_spacing, s.hardware_frame_left)
        + s.hardware_spacing
        + input_group_width(virtual_count, s, s.virtual_channel_spacing, s.virtual_frame_left)
        + s.virtual_spacing
        + bus_group_width(buses, s)
        + s.bus_spacing;
    let bus_count = buses.0 + buses.1;
    // Gruppenrahmen kosten Höhe; das Fenster wächst, damit die Fader bleiben.
    let frames = if is_framed(s) { crate::components::elbow::GROUP_EXTRA_HEIGHT } else { 0.0 };

    RackSize {
        width,
        height: WINDOW_HEIGHT - density.hidden_height() + density.bus_height(bus_count) + frames,
    }
}

/// Abstand zweier Routing-Knöpfe in der Spalte neben dem Fader (22 px Knopf +
/// 4 px Lücke, `routing_toggle_group`).
const ROUTE_BUTTON_PITCH: f32 = 26.0;
/// Busse, für die [`WINDOW_HEIGHT`] ausgelegt ist.
const BASE_BUSES: usize = 4;

/// Jeder Bus über vier verlängert die Knopfspalte jedes Eingangskanals um
/// einen Knopf; das Fenster wird um genau so viel höher, damit die Fader nicht
/// kürzer werden (Nutzerentscheidung 2026-12-04).
pub fn extra_bus_height(bus_count: usize) -> f32 {
    bus_count.saturating_sub(BASE_BUSES) as f32 * ROUTE_BUTTON_PITCH
}

/// Zuschlag zur Rack-Höhe für Top-Bar und Rand (bisher fest in main.rs/app.rs).
const WINDOW_EXTRA_HEIGHT: f32 = 104.0;

/// Kleinste erlaubte Fenstergröße (BUG-008). Schmaler als der Inhalt wird der
/// Rack horizontal scrollbar; die Höhe ist so gewählt, dass alle festen
/// Elemente eines Strips sichtbar bleiben und nur der Fader-Bereich schrumpft.
pub const MIN_WINDOW_SIZE: iced::Size = iced::Size::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT);
const MIN_WINDOW_WIDTH: f32 = 400.0;
const MIN_WINDOW_HEIGHT: f32 = 600.0;

/// Kleinste Fenstergröße der jeweiligen Ansicht (kompakt: um die
/// ausgeblendete Höhe niedriger; mehr als vier Busse: höher, damit die
/// Knopfspalte sichtbar bleibt).
pub fn min_window_size(density: Density, bus_count: usize) -> iced::Size {
    iced::Size::new(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT - density.hidden_height() + density.bus_height(bus_count))
}

/// Reserve der Fensterbreite für die Rundung auf Bildschirmpixel: Bei
/// gebrochener Skalierung (z. B. 133 %) rundet das System die angeforderte
/// Breite auf ganze Pixel, teils ab (1028 × 1,333 = 1370,3 → 1370 = 1027,8
/// logische Pixel). Dem Rack fehlt dann ein Bruchteil eines Pixels und unten
/// erscheint die Scrollleiste. 1 logisches Pixel ist bei jedem Faktor
/// mindestens ein halbes Bildschirmpixel mehr, als die Rundung wegnehmen kann.
const WIDTH_ROUNDING_SLACK: f32 = 1.0;

/// Fenstergröße, bei der der ganze Rack ohne Scrollen sichtbar ist.
pub fn window_size(strips: &[Strip], buses: &[BusState], density: Density) -> iced::Size {
    let rack = desired_size(strips, buses, density);
    iced::Size::new(rack.width + WIDTH_ROUNDING_SLACK, rack.height + WINDOW_EXTRA_HEIGHT)
}

/// Fenstergröße aus den Kanalzahlen; Gegenstück zu [`window_size`].
pub fn window_size_for_counts(hardware_count: usize, virtual_count: usize, buses: (usize, usize), density: Density) -> iced::Size {
    let rack = size_for_counts(hardware_count, virtual_count, buses, density);
    iced::Size::new(rack.width + WIDTH_ROUNDING_SLACK, rack.height + WINDOW_EXTRA_HEIGHT)
}

#[cfg(test)]
mod size_tests {
    use super::*;

    #[test]
    fn window_is_wider_than_the_rack_so_pixel_rounding_never_scrolls() {
        let rack = size_for_counts(0, 3, (4, 0), Density::Normal);
        let win = window_size_for_counts(0, 3, (4, 0), Density::Normal);
        // Bei jedem üblichen Skalierungsfaktor bleibt nach dem Runden auf
        // Bildschirmpixel mindestens die Rack-Breite übrig.
        for scale in [1.0_f32, 1.1, 1.2, 1.25, 1.333, 1.4, 1.5, 1.667, 1.75, 2.0, 2.25, 2.5, 3.0] {
            let physical = (win.width * scale).round();
            assert!(physical / scale >= rack.width, "scale {scale}: {} < {}", physical / scale, rack.width);
        }
        assert!(win.width - rack.width <= 1.0, "at most one pixel of slack");
    }

    #[test]
    fn window_starts_670_high_and_above_the_minimum() {
        let s = window_size_for_counts(1, 3, (4, 0), Density::Normal);
        assert_eq!(s.height, 670.0);
        assert!(s.height >= MIN_WINDOW_SIZE.height);
    }

    #[test]
    fn compact_view_is_lower_by_the_hidden_part_and_keeps_the_width() {
        let (full, compact) = (window_size_for_counts(1, 3, (4, 0), Density::Normal), window_size_for_counts(1, 3, (4, 0), Density::Compact));
        assert_eq!(compact.width, full.width);
        assert_eq!(full.height - compact.height, COMPACT_HIDDEN_HEIGHT);
        assert!(compact.height >= min_window_size(Density::Compact, 4).height);
        // Ultrakompakt: noch niedriger, unabhängig von der Buszahl.
        let ultra = window_size_for_counts(1, 3, (4, 0), Density::Ultra);
        assert_eq!(compact.height - ultra.height, ULTRA_EXTRA_HIDDEN_HEIGHT);
        assert_eq!(window_size_for_counts(1, 3, (8, 0), Density::Ultra).height, ultra.height);
        assert!(ultra.height >= min_window_size(Density::Ultra, 8).height);
        // Der Wechsel ändert die Höhe genau um den Unterschied.
        for (a, b) in [(Density::Normal, Density::Compact), (Density::Compact, Density::Ultra), (Density::Ultra, Density::Normal)] {
            assert_eq!(a.next(), b);
            for buses in [2, 4, 7] {
                let (ha, hb) = (window_size_for_counts(1, 3, (buses, 0), a).height, window_size_for_counts(1, 3, (buses, 0), b).height);
                assert_eq!(hb - ha, a.height_change(b, buses), "{a:?} → {b:?}, {buses} buses");
            }
        }
        assert!(min_window_size(Density::Compact, 4).height < MIN_WINDOW_SIZE.height);
        assert_eq!(min_window_size(Density::Normal, 4), MIN_WINDOW_SIZE);
    }

    #[test]
    fn more_than_four_buses_add_one_route_button_each() {
        for compact in [Density::Normal, Density::Compact] {
            let four = window_size_for_counts(1, 3, (4, 0), compact);
            let six = window_size_for_counts(1, 3, (6, 0), compact);
            assert_eq!(six.height - four.height, 2.0 * ROUTE_BUTTON_PITCH);
            assert_eq!(min_window_size(compact, 6).height - min_window_size(compact, 4).height, 2.0 * ROUTE_BUTTON_PITCH);
            assert!(six.height >= min_window_size(compact, 6).height);
            assert_eq!(window_size_for_counts(1, 3, (2, 0), compact).height, four.height, "fewer buses: not lower");
        }
    }
}

fn group_width(count: usize, strip_width: f32, gap: f32) -> f32 {
    if count == 0 {
        return EMPTY_GROUP_WIDTH;
    }

    count as f32 * strip_width + count.saturating_sub(1) as f32 * gap
}

/// Breite der Busgruppe: A-Busse, Abstand A→B, B-Busse, samt Rahmen (wie
/// `bus_group`).
fn bus_group_width((a, b): (usize, usize), s: &crate::theme::Shapes) -> f32 {
    use crate::components::elbow::group_extra_width;
    let row = |n: usize, gap: f32| if n == 0 { 0.0 } else { n as f32 * s.bus_width + (n - 1) as f32 * gap };
    if is_framed(s) && s.bus_frame_split {
        let part = |n: usize, gap: f32, left: bool| if n == 0 { empty_group_width(s) } else { row(n, gap) + group_extra_width(left) };
        return part(a, s.bus_a_spacing, s.bus_frame_left) + s.bus_ab_spacing + part(b, s.bus_b_spacing, s.bus_b_frame_left);
    }
    let w = row(a, s.bus_a_spacing) + row(b, s.bus_b_spacing) + if a > 0 && b > 0 { s.bus_ab_spacing } else { 0.0 };
    if a + b == 0 {
        empty_group_width(s)
    } else {
        w + if is_framed(s) { group_extra_width(s.bus_frame_left) } else { 0.0 }
    }
}

/// Baut den horizontalen Mixer-Rack.
///
/// `strips` und `buses` werden nicht verändert.
/// Aktionen aus den Unterkomponenten werden als RackMessage
/// an die übergeordnete Anwendung weitergegeben.
pub fn view<'a>(
    strips: &'a [Strip],
    buses: &'a [BusState],
    devices: &'a [Device],
    bus_ids: &'a [String],
    snapshots: &'a HashMap<String, meter::MeterSnapshot>,
    pads: &'a HashMap<String, color_pad::ColorPadState>,
    edit: StripEdit<'a>,
) -> Element<'a, RackMessage> {
    let hardware: Vec<&Strip> = strips
        .iter()
        .filter(|strip| strip.kind == "hardware")
        .collect();

    let virtual_strips: Vec<&Strip> = strips
        .iter()
        .filter(|strip| strip.kind == "virtual")
        .collect();

    let sh = crate::theme::s();
    let hardware_group = input_group(tr!("Hardware"), "hardware", &hardware, devices, bus_ids, snapshots, pads, edit, sh.hardware_channel_spacing, (t().frame_hardware, sh.hardware_frame_left));

    let virtual_group = input_group(tr!("Virtual"), "virtual", &virtual_strips, devices, bus_ids, snapshots, pads, edit, sh.virtual_channel_spacing, (t().frame_virtual, sh.virtual_frame_left));

    let bus_group = bus_group(buses, devices, snapshots, edit);

    let s = crate::theme::s();
    let content = row![
        hardware_group,
        iced::widget::space().width(s.hardware_spacing),
        virtual_group,
        iced::widget::space().width(s.virtual_spacing),
        bus_group,
    ]
    .align_y(iced::Alignment::Start);

    container(content)
        .width(Length::Shrink)
        .height(Length::Fill)
        .padding(Padding { top: RACK_PADDING, bottom: RACK_PADDING, left: RACK_PADDING, right: s.bus_spacing })
        .style(|_theme: &Theme| container::Style {
            background: Some(Background::Color(t().rack_bg)),
            ..container::Style::default()
        })
        .into()
}

#[allow(clippy::too_many_arguments)]
fn input_group<'a>(
    label: &'static str,
    kind: &'static str,
    strips: &[&'a Strip],
    devices: &'a [Device],
    bus_ids: &'a [String],
    snapshots: &'a HashMap<String, meter::MeterSnapshot>,
    pads: &'a HashMap<String, color_pad::ColorPadState>,
    edit: StripEdit<'a>,
    gap: f32,
    frame: (iced::Color, bool),
) -> Element<'a, RackMessage> {
    let strip_elements = strips
        .iter()
        .map(|strip| {
            let snapshot = snapshots.get(&strip.id).cloned().unwrap_or_default();

            let pad = pads
                .get(&strip.id)
                .copied()
                .unwrap_or(color_pad::ColorPadState { x: 0.0, y: 0.0 });

            let remove = edit.enabled.then(|| edit.remove_armed == Some(strip.id.as_str()));
            let rename = edit.renaming.filter(|(id, _)| *id == strip.id.as_str()).map(|(_, v)| v);
            let is_virtual = strip.kind == "virtual";
            let target = is_virtual
                && edit.dragging_from.is_some_and(|from| from != strip.id)
                && edit.drop_hover == Some(strip.id.as_str());
            let element = input_strip::view(strip, devices, bus_ids, snapshot, pad, remove, rename, edit.enabled, target, edit.density, edit.midi, edit.button_scroll.and_then(|m| m.get(&strip.id)).copied().unwrap_or_default())
                .map(RackMessage::InputStrip);
            // Ablageziele nur während des Ziehens (sonst kostet jedes
            // Überfahren eine Nachricht).
            if is_virtual && edit.dragging_from.is_some() {
                iced::widget::mouse_area(element)
                    .on_enter(RackMessage::DropEnter(strip.id.clone()))
                    .on_exit(RackMessage::DropLeave(strip.id.clone()))
                    .into()
            } else {
                element
            }
        })
        .collect::<Vec<_>>();

    let is_empty = strip_elements.is_empty();

    let strip_row = row(strip_elements)
        .spacing(gap)
        .align_y(iced::Alignment::Start);

    let s = crate::theme::s();
    let width = if is_empty { Length::Fixed(empty_group_width(s)) } else { Length::Shrink };
    if is_framed(s) {
        let framed = crate::components::elbow::group(group_header(label, kind, edit.enabled), strip_row, frame.0, frame.1);
        return container(framed).width(width).height(Length::Fill).into();
    }
    container(
        column![group_header(label, kind, edit.enabled), strip_row]
            .spacing(GROUP_LABEL_GAP)
            .align_x(iced::Alignment::Start),
    )
    .width(width)
    .height(Length::Fill)
    .into()
}

/// Gruppenrahmen in den Formen `s` an (BUG-045)?
fn is_framed(s: &crate::theme::Shapes) -> bool {
    s.group_frame == crate::theme::GroupFrame::Elbow
}

/// Breite einer Gruppe ohne Kanäle (im Rahmen etwas breiter: Balkenränder).
fn empty_group_width(s: &crate::theme::Shapes) -> f32 {
    EMPTY_GROUP_WIDTH + if is_framed(s) { 16.0 } else { 0.0 }
}

/// Breite einer Eingangsgruppe mit `count` Kanälen samt Rahmen.
fn input_group_width(count: usize, s: &crate::theme::Shapes, gap: f32, left: bool) -> f32 {
    if count == 0 {
        return empty_group_width(s);
    }
    group_width(count, s.strip_width, gap) + if is_framed(s) { crate::components::elbow::group_extra_width(left) } else { 0.0 }
}

fn bus_group<'a>(
    buses: &'a [BusState],
    devices: &'a [Device],
    snapshots: &'a HashMap<String, meter::MeterSnapshot>,
    edit: StripEdit<'a>,
) -> Element<'a, RackMessage> {
    let can_add = buses.len() < MAX_BUSES;
    let can_remove = buses.len() > 1;
    // Eine NET-Zeile für alle Busse, sobald einer sie braucht (BUG-043).
    let net_row = buses.iter().any(|b| b.net.is_some());
    let s = crate::theme::s();
    let element = |bus: &'a BusState| -> Element<'a, RackMessage> {
            let snapshot = snapshots.get(&bus.id).cloned().unwrap_or_default();

            let latency = edit.latency_edit.filter(|(id, _)| *id == bus.id.as_str()).map(|(_, t)| t);
            let rename = edit.renaming.filter(|(id, _)| *id == bus.id.as_str()).map(|(_, v)| v);
            let remove = (edit.enabled && can_remove).then(|| edit.bus_remove_armed == Some(bus.id.as_str()));
            bus_strip::view(bus, devices, snapshot, latency, rename, remove, edit.density, edit.midi, net_row).map(RackMessage::BusStrip)
    };
    // A- und B-Busse als zwei Reihen mit eigenen Abständen (BUG-040).
    let (a, b): (Vec<&BusState>, Vec<&BusState>) = buses.iter().partition(|bus| bus.id.starts_with('A'));
    let a_row = row(a.into_iter().map(element)).spacing(s.bus_a_spacing).align_y(iced::Alignment::Start);
    let b_row = row(b.into_iter().map(element)).spacing(s.bus_b_spacing).align_y(iced::Alignment::Start);
    let has_a = buses.iter().any(|bus| bus.id.starts_with('A'));
    let has_b = buses.iter().any(|bus| !bus.id.starts_with('A'));
    let add = edit.enabled && can_add;
    if is_framed(s) && s.bus_frame_split {
        // A und B in eigenen Rahmen, Abstand dazwischen `bus_ab_spacing`.
        let part = |header, strips, color, left, filled: bool| {
            let framed = crate::components::elbow::group(header, strips, color, left);
            container(framed).width(if filled { Length::Shrink } else { Length::Fixed(empty_group_width(s)) }).height(Length::Fill)
        };
        return row![
            part(bus_group_header(add, true, true, false), a_row, t().frame_bus_a, s.bus_frame_left, has_a),
            part(bus_group_header(add, false, false, true), b_row, t().frame_bus_b, s.bus_b_frame_left, has_b),
        ]
        .spacing(s.bus_ab_spacing)
        .height(Length::Fill)
        .into();
    }
    let strip_row = row![a_row, b_row].spacing(if has_a && has_b { s.bus_ab_spacing } else { 0.0 }).align_y(iced::Alignment::Start);
    if is_framed(s) {
        let framed = crate::components::elbow::group(bus_group_header(add, true, true, true), strip_row, t().frame_bus_a, s.bus_frame_left);
        return container(framed).width(Length::Shrink).height(Length::Fill).into();
    }

    container(
        column![
            bus_group_header(add, true, true, true),
            strip_row
        ]
            .spacing(GROUP_LABEL_GAP)
            .align_x(iced::Alignment::Start),
    )
    .width(Length::Shrink)
    .height(Length::Fill)
    .into()
}

/// Gruppenrahmen an (`Shapes::group_frame`, BUG-045)?
fn framed() -> bool {
    crate::theme::s().group_frame == crate::theme::GroupFrame::Elbow
}

/// Farbe von „+“/„+A“/„+B“: auf dem Farbbalken `text_on_color`, sonst wie
/// bisher; deaktiviert gedämpft.
fn plus_color(enabled: bool) -> iced::Color {
    match (framed(), enabled) {
        (true, true) => t().text_on_color,
        (true, false) => crate::theme::alpha(t().text_on_color, 0.45),
        (false, true) => t().text_2,
        (false, false) => t().text_disabled,
    }
}

/// Gruppenüberschrift mit „+“ zum Hinzufügen eines Kanals. Deaktiviert, bis
/// die Engine ihren ersten Zustand gemeldet hat.
fn group_header(label: &'static str, kind: &'static str, enabled: bool) -> Element<'static, RackMessage> {
    let plus_color = plus_color(enabled);
    let plus = button(crate::theme::label("+").size(12).color(plus_color))
        .padding(Padding::from([0, 5]))
        .style(plus_button_style)
        .on_press_maybe(enabled.then_some(RackMessage::AddStrip(kind)));
    container(row![group_label(label), plus].spacing(4).align_y(iced::Alignment::Center))
        .height(Length::Fixed(GROUP_HEADER_HEIGHT))
        .align_y(iced::Alignment::Center)
        .into()
}

/// Überschrift „Buses“ mit „+A“ (Hardware-Ausgang) und „+B“ (virtuelles
/// Mikrofon). Deaktiviert ohne Engine-Zustand und bei [`MAX_BUSES`].
fn bus_group_header(enabled: bool, label: bool, plus_a: bool, plus_b: bool) -> Element<'static, RackMessage> {
    let color = plus_color(enabled);
    let add = |label: &'static str, kind: BusKind, tip: &'static str| -> Element<'static, RackMessage> {
        let b = button(text(label).size(11).color(color))
            .padding(Padding::from([0, 4]))
            .style(plus_button_style)
            .on_press_maybe(enabled.then_some(RackMessage::AddBus(kind)));
        iced::widget::tooltip(
            b,
            container(text(tip).size(10).color(t().text_2))
                .padding(6)
                .style(|_t: &Theme| container::Style {
                    background: Some(Background::Color(t().surface)),
                    border: iced::Border { color: t().border_soft, width: crate::theme::s().border, radius: crate::theme::s().radius_mid.into() },
                    ..container::Style::default()
                }),
            iced::widget::tooltip::Position::Bottom,
        )
        .into()
    };
    let mut items = row![].spacing(4).align_y(iced::Alignment::Center);
    if label {
        items = items.push(group_label(tr!("Buses")));
    }
    if plus_a {
        items = items.push(add("+A", BusKind::A, tr!("Add hardware output (A)")));
    }
    if plus_b {
        items = items.push(add("+B", BusKind::B, tr!("Add virtual microphone (B)")));
    }
    container(items)
    .height(Length::Fixed(GROUP_HEADER_HEIGHT))
    .align_y(iced::Alignment::Center)
    .into()
}

/// Gleiche Höhe für alle Gruppenüberschriften (mit und ohne „+“), damit die
/// Kanäle aller Gruppen auf einer Linie beginnen.
const GROUP_HEADER_HEIGHT: f32 = 18.0;


fn plus_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Some(Background::Color(t().surface_hover)),
        button::Status::Pressed => Some(Background::Color(t().border)),
        _ => None,
    };
    button::Style {
        background: bg,
        border: iced::Border { color: iced::Color::TRANSPARENT, width: 0.0, radius: crate::theme::s().radius_mid.into() },
        ..button::Style::default()
    }
}

fn group_label(label: &'static str) -> Element<'static, RackMessage> {
    // Im Gruppenrahmen auf dem Farbbalken (BUG-045).
    let color = if framed() { t().text_on_color } else { t().text_2 };
    container(text(label).size(11).color(color))
    .padding(Padding {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 2.0,
    })
    .height(GROUP_LABEL_HEIGHT)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;

    /// Die Startgröße aus dem Profil (nur Kanalzahlen) muss genau der Größe
    /// entsprechen, die später aus den Engine-Daten berechnet wird – sonst
    /// folgt direkt nach dem Start doch wieder ein Resize (BUG-017).
    #[test]
    fn size_from_counts_matches_size_from_strips() {
        let (strips, buses, _) = App::demo_data();
        let hw = strips.iter().filter(|s| s.kind == "hardware").count();
        let virt = strips.iter().filter(|s| s.kind == "virtual").count();
        let a = buses.iter().filter(|b| b.id.starts_with('A')).count();
        for compact in [Density::Normal, Density::Compact, Density::Ultra] {
            assert_eq!(window_size(&strips, &buses, compact), window_size_for_counts(hw, virt, (a, buses.len() - a), compact));
        }
    }

    #[test]
    fn a_fourth_strip_widens_the_window() {
        assert!(window_size_for_counts(1, 3, (2, 2), Density::Normal).width > window_size_for_counts(1, 2, (2, 2), Density::Normal).width);
    }

    /// Breite aus den Abständen und Breiten des Themes (BUG-040): Standard wie
    /// bisher (16 px Rand und Gruppenabstand, 8 px zwischen Kanälen), ultrakompakt
    /// schmalere Kanäle.
    #[test]
    fn width_follows_theme_spacing_and_the_ultra_layer() {
        crate::theme::set(&crate::theme::DARK_AMBER, &crate::theme::SHAPES_DEFAULT);
        // 1 Hardware, 3 virtuelle, 2 A + 2 B: 16 + 120 + 16 + (3·120 + 2·8) + 16 + (4·120 + 3·8) + 16.
        let normal = size_for_counts(1, 3, (2, 2), Density::Normal).width;
        assert_eq!(normal, 16.0 + 120.0 + 16.0 + 376.0 + 16.0 + 504.0 + 16.0);
        let ultra = size_for_counts(1, 3, (2, 2), Density::Ultra).width;
        assert_eq!(ultra, 16.0 + 84.0 + 16.0 + (3.0 * 84.0 + 16.0) + 16.0 + (4.0 * 94.0 + 24.0) + 16.0);
        assert_eq!(bus_group_width((2, 0), &crate::theme::SHAPES_DEFAULT), 248.0);
        let tight = crate::theme::Shapes { bus_ab_spacing: 0.0, bus_a_spacing: 0.0, bus_b_spacing: 0.0, ..crate::theme::SHAPES_DEFAULT };
        assert_eq!(bus_group_width((2, 2), &tight), 480.0);
    }
}
