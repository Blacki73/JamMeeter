use iced::widget::{button, column, container, mouse_area, row, space, text};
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
/// Breitestes Meter (9 Kanäle à 2 px + 1 px Abstand): passt neben Skala und
/// Fader in die feste Bus-Breite.
const METER_MAX_WIDTH: f32 = 26.0;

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

    /// Eingabe im Zusatz-Verzögerungsfeld (A-Busse); wirkt sofort.
    ExtraDelayInput { bus_id: String, text: String },

    /// Enter im Zusatz-Verzögerungsfeld (Eingabe abschließen).
    ExtraDelaySubmit { bus_id: String },

    /// Linksklick auf UPMIX: Upmix an/aus.
    ToggleUpmix { bus_id: String },

    /// Rechtsklick auf UPMIX: Upmix-Fenster öffnen.
    OpenUpmix { bus_id: String },

    /// Linksklick auf NET: die Netzwerk-Sender des Busses an/aus.
    ToggleNet { bus_id: String },

    /// Rechtsklick auf NET: Einstellungen (Netzwerk-Audio) öffnen.
    OpenNet { bus_id: String },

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
    latency_edit: Option<&'a str>,
    rename: Option<&'a str>,
    remove: Option<bool>,
    compact: bool,
) -> Element<'a, BusStripMessage> {
    let is_virtual = bus.target_hw_key.is_none();

    let device_display = if is_virtual {
        "virtual source".to_owned()
    } else {
        devices
            .iter()
            .find(|device| Some(device.node_name.as_str()) == bus.target_hw_key.as_deref())
            .map(|device| device.description.clone())
            // Gerät fehlt: zuletzt bekannter Name statt „bluez_output…“.
            .or_else(|| bus.target_label.clone())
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
        remove,
        match rename {
            Some(value) => strip_header::NameEdit::Editing(value),
            None => strip_header::NameEdit::Renamable,
        },
        Some(&bus.format),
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

    let meter_widget = meter::view(snapshot, false, METER_MAX_WIDTH)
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

    // Zusatz-Verzögerung (SYNC) als bipolarer Regler neben LIM, nur A-Busse.
    // Gleicher Wert wie das Textfeld darüber; beide schreiben denselben Zustand.
    let delay = (!is_virtual).then(|| {
        knob::Knob::new(
            knob::KnobId::ExtraDelay,
            "DELAY",
            EXTRA_DELAY_MIN,
            EXTRA_DELAY_MAX,
            bus.extra_delay_ms,
            0.0,
            |value| knob::KnobMessage::ValueChanged { id: knob::KnobId::ExtraDelay, value },
        )
        .bipolar(palette::MUTE, DELAY_POSITIVE)
        .format(|v| format!("{:+.0} ms", v))
        .view()
        .map(move |message| BusStripMessage::Knob(bus.id.clone(), message))
    });

    let mute_solo = mute_solo_buttons::view(bus.mute, false, false)
        .map(move |message| match message {
            mute_solo_buttons::MuteSoloMessage::MuteToggled
            | mute_solo_buttons::MuteSoloMessage::SoloToggled => BusStripMessage::MuteChanged {
                bus_id: bus.id.clone(),
                muted: !bus.mute,
            },
        });
    // UPMIX links neben M: Klick schaltet, Rechtsklick öffnet das Fenster.
    let upmix_on = bus.upmix.method != lm_protocol::UpmixMethod::Off;
    let upmix = mouse_area(
        button(text("UPMIX").size(9).width(Length::Fill).height(Length::Fill).center())
            .width(Length::Fill)
            .height(22)
            .padding(0)
            .style(move |_t: &Theme, status| upmix_button_style(upmix_on, status))
            .on_press(BusStripMessage::ToggleUpmix { bus_id: bus.id.clone() }),
    )
    .on_right_press(BusStripMessage::OpenUpmix { bus_id: bus.id.clone() })
    .interaction(iced::mouse::Interaction::Pointer);
    let upmix_tip = if bus.format.layout.channels() > 2 {
        "Klick: Upmix an/aus (Stereo auf alle Lautsprecher)\nRechtsklick: Upmix-Einstellungen"
    } else {
        "Klick: Upmix an/aus (Stereo auf alle Lautsprecher)\nRechtsklick: Upmix-Einstellungen\nWirkt erst mit einem Surround-Format (Knopf oben)."
    };
    // NET zwischen UPMIX und M, nur wenn der Bus ins Netzwerk sendet.
    let net = bus.net.as_ref().map(|n| {
        let lit = n.active;
        let button = mouse_area(
            button(text("NET").size(9).width(Length::Fill).height(Length::Fill).center())
                .width(Length::Fill)
                .height(22)
                .padding(0)
                .style(move |_t: &Theme, status| upmix_button_style(lit, status))
                .on_press(BusStripMessage::ToggleNet { bus_id: bus.id.clone() }),
        )
        .on_right_press(BusStripMessage::OpenNet { bus_id: bus.id.clone() })
        .interaction(iced::mouse::Interaction::Pointer);
        let mut tip = format!("Netzwerk (VBAN): {}", if n.active { "sendet" } else if n.enabled { "sendet nicht" } else { "aus" });
        for t in &n.targets {
            tip.push('\n');
            tip.push_str(t);
        }
        if n.master_off {
            tip.push_str("\nNetzwerk-Audio ist in den Einstellungen (⚙) ausgeschaltet.");
        }
        tip.push_str("\nKlick: Sender an/aus\nRechtsklick: Einstellungen");
        (button, tip)
    });
    let mut buttons = row![hint(upmix.into(), upmix_tip)].spacing(4);
    if let Some((button, tip)) = net {
        buttons = buttons.push(hint_owned(button.into(), tip));
    }
    let mute_solo: Element<'a, BusStripMessage> = buttons.push(mute_solo).into();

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
        .push(readout);
    // Kompaktansicht: alles unter Fader und dB-Anzeige fällt weg.
    let content = if compact {
        content
    } else {
        bus_strip_lower(content, bus, latency_edit, is_virtual, limiter, delay, mute_solo)
    };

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

/// Unterer Teil eines Bus-Strips (normale Ansicht): Latenzzeile, LIM/DELAY, M.
#[allow(clippy::too_many_arguments)]
fn bus_strip_lower<'a>(
    content: iced::widget::Column<'a, BusStripMessage>,
    bus: &'a BusState,
    latency_edit: Option<&'a str>,
    is_virtual: bool,
    limiter: Element<'a, BusStripMessage>,
    delay: Option<Element<'a, BusStripMessage>>,
    mute_solo: Element<'a, BusStripMessage>,
) -> iced::widget::Column<'a, BusStripMessage> {
    let mut content = content;
    // B-Busse bekommen eine gleich hohe Lücke, damit Meter und Fader aller
    // Busse auf einer Höhe bleiben.
    content = content.push(if is_virtual {
        space().height(Length::Fixed(LATENCY_ROW_HEIGHT)).into()
    } else {
        latency_row(bus, latency_edit)
    });
    let content = content
        .push(separator())
        .push(
            {
                let mut knobs = row![space().width(Length::Fill), limiter];
                if let Some(delay) = delay {
                    knobs = knobs.push(delay);
                }
                knobs.push(space().width(Length::Fill)).align_y(iced::Alignment::Center)
            },
        )
        .push(mute_solo);
    content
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

/// Wie die EQ-/DYN-Knöpfe der Kanäle: aktiv in Amber.
fn upmix_button_style(active: bool, status: iced::widget::button::Status) -> iced::widget::button::Style {
    let hovered = matches!(status, iced::widget::button::Status::Hovered);
    iced::widget::button::Style {
        background: Some(Background::Color(if active {
            iced::Color { a: 0.14, ..crate::theme::ACCENT }
        } else if hovered {
            palette::BG_4
        } else {
            palette::BG_3
        })),
        text_color: if active {
            crate::theme::ACCENT
        } else if hovered {
            palette::TEXT_1
        } else {
            palette::TEXT_2
        },
        border: Border {
            color: if active { crate::theme::ACCENT } else { palette::BORDER },
            width: 1.0,
            radius: 2.0.into(),
        },
        ..iced::widget::button::Style::default()
    }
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

/// Latenz des Ausgabegeräts (von PipeWire gemeldet) und Zusatz-Verzögerung
/// dieses Ausgangs in ms – beides für SYNC an den virtuellen Kanälen.
fn latency_row<'a>(bus: &'a BusState, edit: Option<&'a str>) -> Element<'a, BusStripMessage> {
    let reported = match bus.device_latency_ms {
        Some(ms) => format!("{ms:.0} ms"),
        None => "– ms".to_owned(),
    };
    let value = edit.map(str::to_owned).unwrap_or_else(|| format_offset(bus.extra_delay_ms));
    let id = bus.id.clone();
    let id2 = bus.id.clone();
    let field = iced::widget::text_input("0", &value)
        .size(10)
        .width(Length::Fixed(40.0))
        .padding(Padding::from([1, 3]))
        .align_x(iced::alignment::Horizontal::Right)
        .on_input(move |text| BusStripMessage::ExtraDelayInput { bus_id: id.clone(), text })
        .on_submit(BusStripMessage::ExtraDelaySubmit { bus_id: id2 })
        .style(|_t: &Theme, status| {
            let focused = matches!(status, iced::widget::text_input::Status::Focused { .. });
            iced::widget::text_input::Style {
                background: Background::Color(palette::BG_3),
                border: Border {
                    color: if focused { crate::theme::ACCENT } else { palette::BORDER },
                    width: 1.0,
                    radius: 3.0.into(),
                },
                icon: palette::TEXT_2,
                placeholder: palette::TEXT_2,
                value: palette::TEXT_1,
                selection: iced::Color { a: 0.35, ..crate::theme::ACCENT },
            }
        });
    let row = row![
        hint(
            text(reported).size(9).color(palette::TEXT_2).into(),
            "Latenz, die das Gerät meldet.\nSYNC gleicht sie automatisch aus.",
        ),
        space().width(Length::Fill),
        hint(
            row![field, text("ms").size(9).color(palette::TEXT_2)]
                .spacing(3)
                .align_y(iced::Alignment::Center)
                .into(),
            "Zusätzliche Verzögerung dieses Ausgangs\nfür Kanäle mit SYNC, wirkt sofort.\nKommt dieses Gerät zu früh: Wert erhöhen.",
        ),
    ]
    .spacing(3)
    .align_y(iced::Alignment::Center);
    container(row).height(Length::Fixed(LATENCY_ROW_HEIGHT)).align_y(iced::Alignment::Center).into()
}

/// Tooltip im Stil der Oberfläche.
fn hint<'a>(content: Element<'a, BusStripMessage>, tip: &'static str) -> Element<'a, BusStripMessage> {
    iced::widget::tooltip(
        content,
        container(text(tip).size(10).color(palette::TEXT_1)).padding(6).style(|_t: &Theme| container::Style {
            background: Some(Background::Color(palette::BG_3)),
            border: Border { color: palette::BORDER, width: 1.0, radius: 3.0.into() },
            ..container::Style::default()
        }),
        iced::widget::tooltip::Position::Top,
    )
    .into()
}

/// Wie `hint`, mit zur Laufzeit gebautem Text (NET: Ziele des Busses).
fn hint_owned<'a>(content: Element<'a, BusStripMessage>, tip: String) -> Element<'a, BusStripMessage> {
    iced::widget::tooltip(
        content,
        container(text(tip).size(10).color(palette::TEXT_1)).padding(6).style(|_t: &Theme| container::Style {
            background: Some(Background::Color(palette::BG_3)),
            border: Border { color: palette::BORDER, width: 1.0, radius: 3.0.into() },
            ..container::Style::default()
        }),
        iced::widget::tooltip::Position::Top,
    )
    .into()
}

/// Bereich der Zusatz-Verzögerung (ms), wie die Engine ihn begrenzt.
pub const EXTRA_DELAY_MIN: f32 = -500.0;
pub const EXTRA_DELAY_MAX: f32 = 1500.0;

/// Grün für positive Zusatz-Verzögerung (negativ: Rot = palette::MUTE).
const DELAY_POSITIVE: iced::Color = iced::Color::from_rgb(0x5C as f32 / 255.0, 0xC8 as f32 / 255.0, 0x7A as f32 / 255.0);

/// Höhe der Latenzzeile (A-Busse) bzw. der Lücke (B-Busse).
const LATENCY_ROW_HEIGHT: f32 = 18.0;

/// Zusatz-Verzögerung als Text fürs Eingabefeld: ganze ms mit Vorzeichen
/// („+34“, „-214“, „0“) – wie der Regler daneben.
pub fn format_offset(ms: f32) -> String {
    match ms.round() as i32 {
        0 => "0".to_owned(),
        v => format!("{v:+}"),
    }
}

/// Eingabe → ms; leer = 0, Komma als Dezimaltrenner erlaubt, „ms“ optional.
pub fn parse_offset(text: &str) -> Option<f32> {
    let t = text.trim().trim_end_matches("ms").trim().replace(',', ".");
    if t.is_empty() {
        return Some(0.0);
    }
    t.parse::<f32>().ok().filter(|v| v.is_finite())
}

#[cfg(test)]
mod latency_field_tests {
    use super::*;

    #[test]
    fn offsets_parse_leniently() {
        assert_eq!(parse_offset("300"), Some(300.0));
        assert_eq!(parse_offset(" 12,5 ms"), Some(12.5));
        assert_eq!(parse_offset("-40"), Some(-40.0));
        assert_eq!(parse_offset(""), Some(0.0));
        assert_eq!(parse_offset("abc"), None);
        assert_eq!(format_offset(299.6), "+300");
        assert_eq!(format_offset(-214.0), "-214");
        assert_eq!(format_offset(0.2), "0");
        assert_eq!(parse_offset("+34"), Some(34.0));
    }
}

