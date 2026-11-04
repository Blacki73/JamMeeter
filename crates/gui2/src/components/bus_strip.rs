use iced::widget::{button, column, container, row, space, text};
use iced::{Background, Border, Element, Length, Padding, Theme};

use crate::state::mixer::{BusState, Device};

use crate::components::db_readout;
use crate::components::device_select::DeviceOption;
use crate::components::fader;
use crate::components::knob;
use crate::components::meter;
use crate::components::mute_solo_buttons;
use crate::components::scale;
use crate::components::strip_header;

const STRIP_WIDTH: f32 = 120.0;
const STRIP_PADDING: f32 = 8.0;
const CONTENT_GAP: f32 = 10.0;

mod palette {
    use iced::Color;

    pub const BG_2: Color = Color::from_rgb(30.0 / 255.0, 33.0 / 255.0, 38.0 / 255.0);

    pub const BG_3: Color = Color::from_rgb(36.0 / 255.0, 39.0 / 255.0, 44.0 / 255.0);

    pub const BG_4: Color = Color::from_rgb(48.0 / 255.0, 52.0 / 255.0, 58.0 / 255.0);

    pub const BORDER: Color = Color::from_rgb(58.0 / 255.0, 62.0 / 255.0, 69.0 / 255.0);

    pub const TEXT_1: Color = Color::from_rgb(229.0 / 255.0, 231.0 / 255.0, 235.0 / 255.0);

    pub const TEXT_2: Color = Color::from_rgb(176.0 / 255.0, 181.0 / 255.0, 190.0 / 255.0);

    pub const MUTE: Color = Color::from_rgb(240.0 / 255.0, 112.0 / 255.0, 112.0 / 255.0);
}

/// Aktionen, die der Bus-Strip an die Anwendung meldet.
#[derive(Debug, Clone)]
pub enum BusStripMessage {
    DeviceChanged { bus_id: String, node_name: String },

    RetryOutput { bus_id: String, node_name: String },

    GainChanged { bus_id: String, gain_db: f32 },

    GainDragStarted { bus_id: String },

    GainDragEnded { bus_id: String },

    LimiterThresholdChanged { bus_id: String, threshold_db: f32 },

    LimiterEnabledChanged { bus_id: String, enabled: bool },

    MuteChanged { bus_id: String, muted: bool },

    Header(String, strip_header::StripHeaderMessage),
    Meter(String, meter::MeterMessage),
    Knob(String, knob::KnobMessage),
}

/// Baut einen Bus-Strip.
///
/// `devices` enthält die aktuell verfügbaren Audiogeräte.
/// Systemoperationen werden nicht direkt in dieser Funktion ausgeführt.
pub fn view<'a>(
    bus: &'a BusState,
    devices: &'a [Device],
    snapshot: meter::MeterSnapshot,
) -> Element<'a, BusStripMessage> {
    let is_virtual = bus.target_hw_key.is_none();

    let device_display = if is_virtual {
        "virtual source".to_owned()
    } else {
        devices
            .iter()
            .find(|device| Some(device.node_name.as_str()) == bus.target_hw_key.as_deref())
            .map(|device| device.description.clone())
            .or_else(|| bus.target_hw_key.clone())
            .unwrap_or_else(|| "—".to_owned())
    };

    let device_options: Vec<DeviceOption> = if is_virtual {
        Vec::new()
    } else {
        devices
            .iter()
            .filter(|device| device.media_class == "Audio/Sink")
            .map(|device| DeviceOption::new(device.node_name.clone(), device.description.clone()))
            .collect()
    };

    let header = strip_header::view(
        &bus.label,
        Some(bus.id.as_str()),
        bus.target_hw_key.as_deref(),
        device_display,
        device_options,
        is_virtual,
    )
    .map(move |message| BusStripMessage::Header(bus.id.clone(), message));

    let route_warning = if !is_virtual && bus.online && !bus.output_connected {
        Some(
            container(
                column![
                    text("No link to the selected output")
                        .size(10)
                        .color(palette::MUTE),
                    button(text("Retry").size(10))
                        .padding(Padding::from([3, 6]))
                        .style(warning_button_style)
                        .on_press_maybe(bus.target_hw_key.clone().map(|node_name| {
                            BusStripMessage::RetryOutput {
                                bus_id: bus.id.clone(),
                                node_name,
                            }
                        })),
                ]
                .spacing(6),
            )
            .padding(6)
            .style(|_theme: &Theme| container::Style {
                border: Border {
                    color: palette::MUTE,
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..container::Style::default()
            }),
        )
    } else {
        None
    };

    let meter_widget = meter::view(snapshot, false)
        .map(move |message| BusStripMessage::Meter(bus.id.clone(), message));

    let scale_widget = scale::Scale::view();

    let fader_widget = fader::view(bus.gain_db).map(move |message| match message {
        fader::FaderMessage::Start(_) => BusStripMessage::GainDragStarted {
            bus_id: bus.id.clone(),
        },
        fader::FaderMessage::Changed(gain_db) => BusStripMessage::GainChanged {
            bus_id: bus.id.clone(),
            gain_db,
        },
        fader::FaderMessage::End => BusStripMessage::GainDragEnded {
            bus_id: bus.id.clone(),
        },
    });

    let meter_fader = row![meter_widget, scale_widget, fader_widget,]
        .spacing(5)
        .align_y(iced::Alignment::Center);

    let readout = db_readout::view(bus.gain_db);

    let limiter = knob::Knob::new(
        knob::KnobId::Limiter,
        "LIM",
        -12.0,
        0.0,
        bus.limiter.threshold_db,
        -1.0,
        |value| knob::KnobMessage::ValueChanged {
            id: knob::KnobId::Limiter,
            value,
        },
    )
    .bypass(
        bus.limiter.enabled,
        |enabled| knob::KnobMessage::EnabledChanged {
            id: knob::KnobId::Limiter,
            enabled,
        },
    )
    .view()
    .map(move |message| BusStripMessage::Knob(bus.id.clone(), message));

    let mute_solo = mute_solo_buttons::view(bus.mute, false, false)
        .map(move |message| match message {
            mute_solo_buttons::MuteSoloMessage::MuteToggled
            | mute_solo_buttons::MuteSoloMessage::SoloToggled => BusStripMessage::MuteChanged {
                bus_id: bus.id.clone(),
                muted: !bus.mute,
            },
        });

    let mut content = column![header,].spacing(CONTENT_GAP);

    if let Some(warning) = route_warning {
        content = content.push(warning);
    }

    content = content
        .push(
            container(meter_fader)
                .padding(Padding {
                    top: 8.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                })
                .height(Length::Fill),
        )
        .push(readout)
        .push(separator())
        .push(
            row![
                space().width(Length::Fill),
                limiter,
                space().width(Length::Fill),
            ]
            .align_y(iced::Alignment::Center),
        )
        .push(mute_solo);

    container(content)
        .width(STRIP_WIDTH)
        .height(Length::Fill)
        .padding(STRIP_PADDING)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(palette::BG_2)),
            border: Border {
                color: palette::BORDER,
                width: 1.0,
                radius: 4.0.into(),
            },
            text_color: Some(palette::TEXT_1),
            ..container::Style::default()
        })
        .into()
}

fn separator() -> Element<'static, BusStripMessage> {
    container(space().height(1))
        .width(Length::Fill)
        .style(|_theme: &Theme| container::Style {
            background: Some(Background::Color(palette::BORDER)),
            ..container::Style::default()
        })
        .into()
}

fn warning_button_style(
    _theme: &Theme,
    status: iced::widget::button::Status,
) -> iced::widget::button::Style {
    let hovered = matches!(status, iced::widget::button::Status::Hovered);

    iced::widget::button::Style {
        background: if hovered {
            Some(Background::Color(palette::BG_4))
        } else {
            Some(Background::Color(palette::BG_3))
        },
        text_color: palette::MUTE,
        border: Border {
            color: palette::MUTE,
            width: 1.0,
            radius: 3.0.into(),
        },
        ..iced::widget::button::Style::default()
    }
}
