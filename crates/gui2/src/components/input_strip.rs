use iced::widget::{button, column, container, row, space, text};
use iced::{Background, Border, Element, Length, Padding, Theme};

use crate::state::mixer::{Device, Strip};

use crate::components::color_pad;
use crate::components::db_readout;
use crate::components::device_select::DeviceOption;
use crate::components::fader;
use crate::components::knob;
use crate::components::meter;
use crate::components::mute_solo_buttons;
use crate::components::routing_toggle_group;
use crate::components::scale;
use crate::components::strip_header;

const STRIP_WIDTH: f32 = 120.0;
const STRIP_PADDING: f32 = 8.0;
const SECTION_GAP: u16 = 10;

mod palette {
    use iced::Color;

    pub const BG_2: Color = Color::from_rgb(0x1E / 255.0, 0x21 / 255.0, 0x26 / 255.0);

    pub const BG_3: Color = Color::from_rgb(0x24 / 255.0, 0x27 / 255.0, 0x2C / 255.0);

    pub const BG_4: Color = Color::from_rgb(0x30 / 255.0, 0x34 / 255.0, 0x3A / 255.0);

    pub const BORDER: Color = Color::from_rgb(0x3A / 255.0, 0x3E / 255.0, 0x45 / 255.0);

    pub const TEXT_1: Color = Color::from_rgb(0xE5 / 255.0, 0xE7 / 255.0, 0xEB / 255.0);

    pub const TEXT_2: Color = Color::from_rgb(0xB0 / 255.0, 0xB5 / 255.0, 0xBE / 255.0);

    pub const TEXT_3: Color = Color::from_rgb(0x7D / 255.0, 0x84 / 255.0, 0x90 / 255.0);

    pub const ACCENT: Color = Color::from_rgb(0x71 / 255.0, 0xB8 / 255.0, 0xFF / 255.0);

    pub const ACCENT_GLOW: Color = Color::from_rgb(0x25 / 255.0, 0x34 / 255.0, 0x48 / 255.0);
}

#[derive(Debug, Clone)]
pub enum InputStripMessage {
    DeviceChanged {
        strip_id: String,
        node_name: String,
    },

    GainChanged {
        strip_id: String,
        gain_db: f32,
    },

    GainDragStarted {
        strip_id: String,
    },

    GainDragEnded {
        strip_id: String,
    },

    GateThresholdChanged {
        strip_id: String,
        threshold_db: f32,
    },

    GateEnabledChanged {
        strip_id: String,
        enabled: bool,
    },

    CompressorThresholdChanged {
        strip_id: String,
        threshold_db: f32,
    },

    CompressorEnabledChanged {
        strip_id: String,
        enabled: bool,
    },

    OpenEq {
        strip_id: String,
    },

    OpenDynamics {
        strip_id: String,
    },

    RouteChanged {
        strip_id: String,
        bus_id: String,
        enabled: bool,
    },

    MuteChanged {
        strip_id: String,
        muted: bool,
    },

    SoloChanged {
        strip_id: String,
        solo: bool,
    },

    Header(strip_header::StripHeaderMessage),
    Meter(meter::MeterMessage),
    Fader(fader::FaderMessage),
    Knob(knob::KnobMessage),
    Routing(routing_toggle_group::RoutingToggleMessage),
    MuteSolo(mute_solo_buttons::MuteSoloMessage),
}

/// Rendert einen einzelnen Input-Strip.
///
/// Alle Backend-Aktionen werden über Nachrichten an die App gemeldet.
pub fn view<'a>(strip: &'a Strip, devices: &'a [Device]) -> Element<'a, InputStripMessage> {
    let is_hardware = strip.kind == "hardware";

    let device_display = if is_hardware {
        devices
            .iter()
            .find(|device| Some(device.node_name.as_str()) == strip.hw_key.as_deref())
            .map(|device| device.description.clone())
            .or_else(|| strip.hw_key.clone())
            .unwrap_or_else(|| "—".to_owned())
    } else {
        format!("lm.strip.{}", strip.id)
    };

    let device_options: Vec<(String, String)> = if is_hardware {
        devices
            .iter()
            .filter(|device| device.media_class == "Audio/Source")
            .map(|device| (device.node_name.clone(), device.description.clone()))
            .collect()
    } else {
        Vec::new()
    };

    let header = strip_header::view(
        &strip.label,
        None,
        strip.hw_key.as_deref(),
        &device_display,
        &device_options,
        !is_hardware,
    )
    .map(InputStripMessage::Header);

    let meter_widget = meter::view(&format!("s:{}", strip.id)).map(InputStripMessage::Meter);

    let scale_widget = scale::Scale::view();

    let fader_widget = fader::view(strip.gain_db).map(InputStripMessage::Fader);

    let meter_fader = row![meter_widget, scale_widget, fader_widget,]
        .spacing(5)
        .align_y(iced::Alignment::Center);

    let readout = db_readout::view(strip.gain_db);

    let gate = knob::Knob::new(
        knob::KnobId::Gate,
        "GATE",
        -70.0,
        0.0,
        strip.gate.threshold_db,
        -40.0,
        strip.gate.enabled,
    )
    .map(InputStripMessage::Knob);

    let compressor = knob::view(
        "COMP",
        -60.0,
        0.0,
        strip.comp.threshold_db,
        -18.0,
        strip.comp.enabled,
    )
    .map(InputStripMessage::Knob);

    let eq_button = panel_button(
        "EQ",
        strip.eq.enabled,
        InputStripMessage::OpenEq {
            strip_id: strip.id.clone(),
        },
    );

    let dynamics_button = panel_button(
        "DYN",
        strip.gate.enabled || strip.comp.enabled,
        InputStripMessage::OpenDynamics {
            strip_id: strip.id.clone(),
        },
    );

    let knobs = row![
        gate,
        compressor,
        column![eq_button, dynamics_button,].spacing(3),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Start)
    .padding(Padding::from([0, 2]));

    let color = color_pad::view(strip);

    let routing = routing_toggle_group::view(&strip.routes).map(InputStripMessage::Routing);

    let mute_solo =
        mute_solo_buttons::view(strip.mute, strip.solo).map(InputStripMessage::MuteSolo);

    let content = column![
        header,
        container(meter_fader)
            .padding(Padding {
                top: 8.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            })
            .height(Length::Fill),
        readout,
        separator(),
        knobs,
        color,
        separator(),
        routing,
        mute_solo,
    ]
    .spacing(SECTION_GAP)
    .width(Length::Fill)
    .height(Length::Fill);

    container(content)
        .width(STRIP_WIDTH)
        .height(Length::Fill)
        .padding(STRIP_PADDING as u16)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(if strip.online {
                palette::BG_2
            } else {
                ColorWithOpacity::apply(palette::BG_2, 0.45)
            })),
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

fn panel_button(
    label: &'static str,
    active: bool,
    message: InputStripMessage,
) -> Element<'static, InputStripMessage> {
    button(text(label).size(9))
        .width(30)
        .height(19)
        .padding(0)
        .style(move |_theme: &Theme, status| {
            let hovered = matches!(status, iced::widget::button::Status::Hovered);

            iced::widget::button::Style {
                background: Some(Background::Color(if active {
                    palette::ACCENT_GLOW
                } else if hovered {
                    palette::BG_4
                } else {
                    palette::BG_3
                })),
                text_color: if active {
                    palette::ACCENT
                } else if hovered {
                    palette::TEXT_2
                } else {
                    palette::TEXT_3
                },
                border: Border {
                    color: if active {
                        palette::ACCENT
                    } else {
                        palette::BORDER
                    },
                    width: 1.0,
                    radius: 2.0.into(),
                },
                ..iced::widget::button::Style::default()
            }
        })
        .on_press(message)
        .into()
}

fn separator() -> Element<'static, InputStripMessage> {
    container(space().height(1))
        .width(Length::Fill)
        .style(|_theme: &Theme| container::Style {
            background: Some(Background::Color(palette::BORDER)),
            ..container::Style::default()
        })
        .into()
}

struct ColorWithOpacity;

impl ColorWithOpacity {
    fn apply(color: iced::Color, opacity: f32) -> iced::Color {
        iced::Color {
            a: color.a * opacity,
            ..color
        }
    }
}
