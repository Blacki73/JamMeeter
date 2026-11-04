use iced::widget::{column, container, row, text};
use iced::{Background, Element, Length, Padding, Theme};

use std::collections::HashMap;

use crate::components::bus_strip;
use crate::components::color_pad;
use crate::components::input_strip;
use crate::components::meter;
use crate::state::mixer::{BusState, Device, Strip};

const WINDOW_HEIGHT: f32 = 800.0;
const RACK_PADDING: f32 = 16.0;
const GROUP_GAP: f32 = 16.0;
const STRIP_GAP: f32 = 8.0;

// An die tatsächlichen Maße deiner Strip-Komponenten anpassen.
const INPUT_STRIP_WIDTH: f32 = 120.0;
const BUS_STRIP_WIDTH: f32 = 120.0;

const GROUP_LABEL_HEIGHT: f32 = 14.0;
const GROUP_LABEL_GAP: f32 = 8.0;

#[derive(Debug, Clone)]
pub enum RackMessage {
    InputStrip(input_strip::InputStripMessage),
    BusStrip(bus_strip::BusStripMessage),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RackSize {
    pub width: f32,
    pub height: f32,
}

/// Berechnet die benötigte Fensterbreite aus der Anzahl
/// der Strips und Busse.
///
/// Die Fensterhöhe bleibt wie in der Svelte-Komponente bei 800 px.
pub fn desired_size(strips: &[Strip], buses: &[BusState]) -> RackSize {
    let hardware_count = strips
        .iter()
        .filter(|strip| strip.kind == "hardware")
        .count();

    let virtual_count = strips
        .iter()
        .filter(|strip| strip.kind == "virtual")
        .count();

    let group_widths = [
        group_width(hardware_count, INPUT_STRIP_WIDTH),
        group_width(virtual_count, INPUT_STRIP_WIDTH),
        group_width(buses.len(), BUS_STRIP_WIDTH),
    ];

    // Entspricht dem horizontalen CSS-Layout:
    // 16 px Padding links/rechts sowie 16 px zwischen Gruppen.
    let width = RACK_PADDING * 2.0 + group_widths.iter().sum::<f32>() + GROUP_GAP * 2.0;

    RackSize {
        width,
        height: WINDOW_HEIGHT,
    }
}

fn group_width(count: usize, strip_width: f32) -> f32 {
    if count == 0 {
        return 0.0;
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
) -> Element<'a, RackMessage> {
    let hardware: Vec<&Strip> = strips
        .iter()
        .filter(|strip| strip.kind == "hardware")
        .collect();

    let virtual_strips: Vec<&Strip> = strips
        .iter()
        .filter(|strip| strip.kind == "virtual")
        .collect();

    let hardware_group = input_group("Hardware", &hardware, devices, bus_ids, snapshots, pads);

    let virtual_group = input_group("Virtual", &virtual_strips, devices, bus_ids, snapshots, pads);

    let bus_group = bus_group(buses, devices, snapshots);

    let content = row![hardware_group, virtual_group, bus_group,]
        .spacing(GROUP_GAP)
        .align_y(iced::Alignment::Start);

    container(content)
        .width(Length::Shrink)
        .height(Length::Fill)
        .padding(Padding::from(RACK_PADDING as u16))
        .style(|_theme: &Theme| container::Style {
            background: Some(Background::Color(iced::Color::from_rgb(
                0x18 as f32 / 255.0,
                0x1A as f32 / 255.0,
                0x1E as f32 / 255.0,
            ))),
            ..container::Style::default()
        })
        .into()
}

fn input_group<'a>(
    label: &'static str,
    strips: &[&'a Strip],
    devices: &'a [Device],
    bus_ids: &'a [String],
    snapshots: &'a HashMap<String, meter::MeterSnapshot>,
    pads: &'a HashMap<String, color_pad::ColorPadState>,
) -> Element<'a, RackMessage> {
    let strip_elements = strips
        .iter()
        .map(|strip| {
            let snapshot = snapshots.get(&strip.id).cloned().unwrap_or_default();

            let pad = pads
                .get(&strip.id)
                .copied()
                .unwrap_or(color_pad::ColorPadState { x: 0.0, y: 0.0 });

            input_strip::view(strip, devices, bus_ids, snapshot, pad)
                .map(RackMessage::InputStrip)
        })
        .collect::<Vec<_>>();

    let strip_row = row(strip_elements)
        .spacing(STRIP_GAP)
        .align_y(iced::Alignment::Start);

    container(
        column![group_label(label), strip_row]
            .spacing(GROUP_LABEL_GAP)
            .align_x(iced::Alignment::Start),
    )
    .width(Length::Shrink)
    .height(Length::Fill)
    .into()
}

fn bus_group<'a>(
    buses: &'a [BusState],
    devices: &'a [Device],
    snapshots: &'a HashMap<String, meter::MeterSnapshot>,
) -> Element<'a, RackMessage> {
    let bus_elements = buses
        .iter()
        .map(|bus| {
            let snapshot = snapshots.get(&bus.id).cloned().unwrap_or_default();

            bus_strip::view(bus, devices, snapshot).map(RackMessage::BusStrip)
        })
        .collect::<Vec<_>>();

    let strip_row = row(bus_elements)
        .spacing(STRIP_GAP)
        .align_y(iced::Alignment::Start);

    container(
        column![group_label("Buses"), strip_row]
            .spacing(GROUP_LABEL_GAP)
            .align_x(iced::Alignment::Start),
    )
    .width(Length::Shrink)
    .height(Length::Fill)
    .into()
}

fn group_label(label: &'static str) -> Element<'static, RackMessage> {
    container(text(label).size(11).color(iced::Color::from_rgb(
        0xB0 as f32 / 255.0,
        0xB5 as f32 / 255.0,
        0xBE as f32 / 255.0,
    )))
    .padding(Padding {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 2.0,
    })
    .height(GROUP_LABEL_HEIGHT)
    .into()
}
