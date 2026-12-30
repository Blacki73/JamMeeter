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
const RACK_PADDING: f32 = 16.0;
const GROUP_GAP: f32 = 16.0;
const STRIP_GAP: f32 = 8.0;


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

    size_for_counts(hardware_count, virtual_count, buses.len(), density)
}

/// Rack-Größe allein aus den Kanalzahlen (Hardware-, virtuelle Strips, Busse).
pub fn size_for_counts(hardware_count: usize, virtual_count: usize, bus_count: usize, density: Density) -> RackSize {
    let group_widths = [
        // Kanalbreiten aus dem Theme (`Shapes::strip_width`/`bus_width`).
        group_width(hardware_count, crate::theme::s().strip_width),
        group_width(virtual_count, crate::theme::s().strip_width),
        group_width(bus_count, crate::theme::s().bus_width),
    ];

    // Entspricht dem horizontalen CSS-Layout:
    // 16 px Padding links/rechts sowie 16 px zwischen Gruppen.
    let width = RACK_PADDING * 2.0 + group_widths.iter().sum::<f32>() + GROUP_GAP * 2.0;

    RackSize {
        width,
        height: WINDOW_HEIGHT - density.hidden_height() + density.bus_height(bus_count),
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
pub fn window_size_for_counts(hardware_count: usize, virtual_count: usize, bus_count: usize, density: Density) -> iced::Size {
    let rack = size_for_counts(hardware_count, virtual_count, bus_count, density);
    iced::Size::new(rack.width + WIDTH_ROUNDING_SLACK, rack.height + WINDOW_EXTRA_HEIGHT)
}

#[cfg(test)]
mod size_tests {
    use super::*;

    #[test]
    fn window_is_wider_than_the_rack_so_pixel_rounding_never_scrolls() {
        let rack = size_for_counts(0, 3, 4, Density::Normal);
        let win = window_size_for_counts(0, 3, 4, Density::Normal);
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
        let s = window_size_for_counts(1, 3, 4, Density::Normal);
        assert_eq!(s.height, 670.0);
        assert!(s.height >= MIN_WINDOW_SIZE.height);
    }

    #[test]
    fn compact_view_is_lower_by_the_hidden_part_and_keeps_the_width() {
        let (full, compact) = (window_size_for_counts(1, 3, 4, Density::Normal), window_size_for_counts(1, 3, 4, Density::Compact));
        assert_eq!(compact.width, full.width);
        assert_eq!(full.height - compact.height, COMPACT_HIDDEN_HEIGHT);
        assert!(compact.height >= min_window_size(Density::Compact, 4).height);
        // Ultrakompakt: noch niedriger, unabhängig von der Buszahl.
        let ultra = window_size_for_counts(1, 3, 4, Density::Ultra);
        assert_eq!(compact.height - ultra.height, ULTRA_EXTRA_HIDDEN_HEIGHT);
        assert_eq!(window_size_for_counts(1, 3, 8, Density::Ultra).height, ultra.height);
        assert!(ultra.height >= min_window_size(Density::Ultra, 8).height);
        // Der Wechsel ändert die Höhe genau um den Unterschied.
        for (a, b) in [(Density::Normal, Density::Compact), (Density::Compact, Density::Ultra), (Density::Ultra, Density::Normal)] {
            assert_eq!(a.next(), b);
            for buses in [2, 4, 7] {
                let (ha, hb) = (window_size_for_counts(1, 3, buses, a).height, window_size_for_counts(1, 3, buses, b).height);
                assert_eq!(hb - ha, a.height_change(b, buses), "{a:?} → {b:?}, {buses} buses");
            }
        }
        assert!(min_window_size(Density::Compact, 4).height < MIN_WINDOW_SIZE.height);
        assert_eq!(min_window_size(Density::Normal, 4), MIN_WINDOW_SIZE);
    }

    #[test]
    fn more_than_four_buses_add_one_route_button_each() {
        for compact in [Density::Normal, Density::Compact] {
            let four = window_size_for_counts(1, 3, 4, compact);
            let six = window_size_for_counts(1, 3, 6, compact);
            assert_eq!(six.height - four.height, 2.0 * ROUTE_BUTTON_PITCH);
            assert_eq!(min_window_size(compact, 6).height - min_window_size(compact, 4).height, 2.0 * ROUTE_BUTTON_PITCH);
            assert!(six.height >= min_window_size(compact, 6).height);
            assert_eq!(window_size_for_counts(1, 3, 2, compact).height, four.height, "fewer buses: not lower");
        }
    }
}

fn group_width(count: usize, strip_width: f32) -> f32 {
    if count == 0 {
        return EMPTY_GROUP_WIDTH;
    }

    count as f32 * strip_width + count.saturating_sub(1) as f32 * STRIP_GAP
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

    let hardware_group = input_group(tr!("Hardware"), "hardware", &hardware, devices, bus_ids, snapshots, pads, edit);

    let virtual_group = input_group(tr!("Virtual"), "virtual", &virtual_strips, devices, bus_ids, snapshots, pads, edit);

    let bus_group = bus_group(buses, devices, snapshots, edit);

    let content = row![hardware_group, virtual_group, bus_group,]
        .spacing(GROUP_GAP)
        .align_y(iced::Alignment::Start);

    container(content)
        .width(Length::Shrink)
        .height(Length::Fill)
        .padding(Padding::from(RACK_PADDING as u16))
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
        .spacing(STRIP_GAP)
        .align_y(iced::Alignment::Start);

    container(
        column![group_header(label, kind, edit.enabled), strip_row]
            .spacing(GROUP_LABEL_GAP)
            .align_x(iced::Alignment::Start),
    )
    .width(if is_empty {
        Length::Fixed(EMPTY_GROUP_WIDTH)
    } else {
        Length::Shrink
    })
    .height(Length::Fill)
    .into()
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
    let bus_elements = buses
        .iter()
        .map(|bus| {
            let snapshot = snapshots.get(&bus.id).cloned().unwrap_or_default();

            let latency = edit.latency_edit.filter(|(id, _)| *id == bus.id.as_str()).map(|(_, t)| t);
            let rename = edit.renaming.filter(|(id, _)| *id == bus.id.as_str()).map(|(_, v)| v);
            let remove = (edit.enabled && can_remove).then(|| edit.bus_remove_armed == Some(bus.id.as_str()));
            bus_strip::view(bus, devices, snapshot, latency, rename, remove, edit.density, edit.midi, net_row).map(RackMessage::BusStrip)
        })
        .collect::<Vec<_>>();

    let strip_row = row(bus_elements)
        .spacing(STRIP_GAP)
        .align_y(iced::Alignment::Start);

    container(
        column![
            bus_group_header(edit.enabled && can_add),
            strip_row
        ]
            .spacing(GROUP_LABEL_GAP)
            .align_x(iced::Alignment::Start),
    )
    .width(Length::Shrink)
    .height(Length::Fill)
    .into()
}

/// Gruppenüberschrift mit „+“ zum Hinzufügen eines Kanals. Deaktiviert, bis
/// die Engine ihren ersten Zustand gemeldet hat.
fn group_header(label: &'static str, kind: &'static str, enabled: bool) -> Element<'static, RackMessage> {
    let plus_color = if enabled { t().text_2 } else { t().text_disabled };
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
fn bus_group_header(enabled: bool) -> Element<'static, RackMessage> {
    let color = if enabled { t().text_2 } else { t().text_disabled };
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
    container(
        row![
            group_label(tr!("Buses")),
            add("+A", BusKind::A, tr!("Add hardware output (A)")),
            add("+B", BusKind::B, tr!("Add virtual microphone (B)")),
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center),
    )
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
    container(text(label).size(11).color(t().text_2))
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
        for compact in [Density::Normal, Density::Compact, Density::Ultra] {
            assert_eq!(window_size(&strips, &buses, compact), window_size_for_counts(hw, virt, buses.len(), compact));
        }
    }

    #[test]
    fn a_fourth_strip_widens_the_window() {
        assert!(window_size_for_counts(1, 3, 4, Density::Normal).width > window_size_for_counts(1, 2, 4, Density::Normal).width);
    }
}
