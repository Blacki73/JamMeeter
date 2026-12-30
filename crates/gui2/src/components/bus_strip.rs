use crate::theme::t;
use crate::theme::buttons::{self as look, Group};
use iced::widget::{button, column, container, mouse_area, row, space};
use iced::{Background, Border, Element, Length, Padding, Theme};

use crate::state::mixer::{BusState, Device};

use crate::components::db_readout;
use crate::components::device_select::DeviceOption;
use crate::components::fader;
use crate::components::knob;
use crate::components::meter;
use crate::components::midi_learn::{self, Zone};
use crate::components::mute_solo_buttons;
use crate::components::scale;
use crate::components::strip_header;
use crate::theme::{label, text};
use lm_i18n::tr;
use lm_protocol::{MidiControl, MidiTarget};

/// Abstand in der Zeile Meter, Skala, Fader.
const METER_FADER_SPACING: f32 = 5.0;
const STRIP_PADDING: f32 = 8.0;
const CONTENT_GAP: f32 = 10.0;
/// Breitestes Meter (9 Kanäle à 2 px + 1 px Abstand): passt neben Skala und
/// Fader in die feste Bus-Breite.
const METER_MAX_WIDTH: f32 = 26.0;


/// Aktionen, die der Bus-Strip an die Anwendung meldet.
#[derive(Debug, Clone)]
pub enum BusStripMessage {
    /// „Retry“ beim fehlenden Link zum Ausgabegerät.
    RetryOutput { bus_id: String },

    GainChanged { bus_id: String, gain_db: f32 },

    /// Fader angefasst / losgelassen (der Wert kommt über `GainChanged`).
    GainDragStarted,
    GainDragEnded,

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
    OpenNet,

    Header(String, strip_header::StripHeaderMessage),
    Meter(String, meter::MeterMessage),
    Knob(String, knob::KnobMessage),
    /// MIDI-Lernmodus: Element gewählt oder Verknüpfung entfernt.
    Midi(midi_learn::LearnMsg),
}

/// Baut einen Bus-Strip.
///
/// `devices` enthält die aktuell verfügbaren Audiogeräte.
/// Systemoperationen werden nicht direkt in dieser Funktion ausgeführt.
#[allow(clippy::too_many_arguments)]
pub fn view<'a>(
    bus: &'a BusState,
    devices: &'a [Device],
    snapshot: meter::MeterSnapshot,
    latency_edit: Option<&'a str>,
    rename: Option<&'a str>,
    remove: Option<bool>,
    density: crate::components::strip_rack::Density,
    learn: Option<midi_learn::Learn<'_>>,
    net_row: bool,
) -> Element<'a, BusStripMessage> {
    let is_virtual = bus.target_hw_key.is_none();
    // MIDI-Lernmodus: Ziele dieses Busses (`midi_learn::wrap`).
    let bid = lm_protocol::BusId::parse(&bus.id);
    let learn = learn.filter(|_| bid.is_some());
    let bid = bid.unwrap_or(lm_protocol::BusId::A1);
    let on_bus = |c: MidiControl| MidiTarget::bus(c, bid);

    let device_display = if is_virtual {
        tr!("virtual source").to_owned()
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
        !density.ultra(),
    )
    .map(move |message| BusStripMessage::Header(bus.id.clone(), message));

    let route_warning = if !is_virtual && bus.online && !bus.output_connected {
        Some(
            container(
                column![
                    label(tr!("No link to the selected output"))
                        .size(10)
                        .color(t().alert),
                    button(label(tr!("Retry")).size(10))
                        .padding(Padding::from([3, 6]))
                        .style(warning_button_style)
                        .on_press_maybe(
                            bus.target_hw_key.is_some().then(|| BusStripMessage::RetryOutput { bus_id: bus.id.clone() }),
                        ),
                ]
                .spacing(6),
            )
            .padding(6)
            .style(|_theme: &Theme| container::Style {
                border: Border {
                    color: t().alert,
                    width: crate::theme::s().border,
                    radius: crate::theme::s().radius_mid.into(),
                },
                ..container::Style::default()
            }),
        )
    } else {
        None
    };

    let meter_widget = meter::view(snapshot, false, METER_MAX_WIDTH)
        .map(move |message| BusStripMessage::Meter(bus.id.clone(), message));

    // Ohne Skala (Theme) bekommt der Fader ihre Breite.
    let with_scale = crate::theme::s().fader_scale;
    let fader_width = fader::widget_width(fader::FADER_WIDTH + if with_scale { 0.0 } else { scale::freed_width(METER_FADER_SPACING) });

    let fader_widget = fader::view_with_width(bus.gain_db, fader_width).map(move |message| match message {
        fader::FaderMessage::Start(_) => BusStripMessage::GainDragStarted,
        fader::FaderMessage::Changed(gain_db) => BusStripMessage::GainChanged {
            bus_id: bus.id.clone(),
            gain_db,
        },
        fader::FaderMessage::End => BusStripMessage::GainDragEnded,
    });
    let fader_widget = midi_learn::wrap(fader_widget, learn, vec![Zone::whole(on_bus(MidiControl::Gain))], BusStripMessage::Midi);

    let mut meter_fader = row![meter_widget].spacing(METER_FADER_SPACING);
    if with_scale {
        meter_fader = meter_fader.push(scale::Scale::view());
    }
    let meter_fader = meter_fader
        .push(fader_widget)
        .align_y(iced::Alignment::Center);

    let readout = db_readout::view(bus.gain_db);

    let limiter = knob::Knob::new(
        knob::KnobId::Limiter,
        "LIM",
        lm_protocol::midi::LIMITER_THRESHOLD_RANGE.0,
        lm_protocol::midi::LIMITER_THRESHOLD_RANGE.1,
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
    let limiter = midi_learn::wrap(
        limiter,
        learn,
        crate::components::input_strip::knob_zones(on_bus(MidiControl::LimiterThreshold)),
        BusStripMessage::Midi,
    );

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
        .bipolar(t().alert, t().ok)
        .format(|v| format!("{:+.0} ms", v))
        .view()
        .map(move |message| BusStripMessage::Knob(bus.id.clone(), message))
    });
    let delay = delay.map(|d| midi_learn::wrap(d, learn, vec![Zone::whole(on_bus(MidiControl::ExtraDelay))], BusStripMessage::Midi));

    let mute_solo = mute_solo_buttons::view(bus.mute, false, false)
        .map(move |message| match message {
            mute_solo_buttons::MuteSoloMessage::MuteToggled
            | mute_solo_buttons::MuteSoloMessage::SoloToggled => BusStripMessage::MuteChanged {
                bus_id: bus.id.clone(),
                muted: !bus.mute,
            },
        });
    let mute_solo = midi_learn::wrap(mute_solo, learn, vec![Zone::whole(on_bus(MidiControl::Mute))], BusStripMessage::Midi);
    // UPMIX links neben M: Klick schaltet, Rechtsklick öffnet das Fenster.
    let upmix_on = bus.upmix.method != lm_protocol::UpmixMethod::Off;
    let upmix = mouse_area(
        button(look::face(Group::Control, upmix_on, "UPMIX", |t| look::caption(t).size(look::font_size(Group::Control, 9.0)).into()))
            .width(Length::Fill)
            .height(look::length(Group::Control, 22.0))
            .padding(0)
            .style(look::style(Group::Control, upmix_on, crate::theme::style::filled(move |_t: &Theme, status| upmix_button_style(upmix_on, status))))
            .on_press(BusStripMessage::ToggleUpmix { bus_id: bus.id.clone() }),
    )
    .on_right_press(BusStripMessage::OpenUpmix { bus_id: bus.id.clone() })
    .interaction(iced::mouse::Interaction::Pointer);
    let upmix_tip = if bus.format.layout.channels() > 2 {
        tr!("Click: upmix on/off (stereo to all speakers)\nRight click: upmix settings")
    } else {
        tr!("Click: upmix on/off (stereo to all speakers)\nRight click: upmix settings\nOnly takes effect with a surround format (button at the top).")
    };
    // NET in eigener Zeile unter UPMIX und M, nur wenn der Bus ins Netzwerk
    // sendet (BUG-043).
    let net = bus.net.as_ref().map(|n| {
        let lit = n.active;
        let button = mouse_area(
            button(look::face(Group::Control, lit, "NET", |t| look::caption(t).size(look::font_size(Group::Control, 9.0)).into()))
                .width(Length::Fill)
                .height(look::length(Group::Control, 22.0))
                .padding(0)
                .style(look::style(Group::Control, lit, crate::theme::style::filled(move |_t: &Theme, status| upmix_button_style(lit, status))))
                .on_press(BusStripMessage::ToggleNet { bus_id: bus.id.clone() }),
        )
        .on_right_press(BusStripMessage::OpenNet)
        .interaction(iced::mouse::Interaction::Pointer);
        let state = if n.active { tr!("sending") } else if n.enabled { tr!("not sending") } else { tr!("off") };
        let mut tip = tr!("Network (VBAN): {state}", state = state);
        for t in &n.targets {
            tip.push('\n');
            tip.push_str(t);
        }
        tip.push('\n');
        tip.push_str(tr!("Click: sender on/off\nRight click: settings"));
        (button, tip)
    });
    let gap = look::spacing(Group::Control, 4.0);
    let buttons = row![hint(look::place(Group::Control, upmix.into()), upmix_tip), mute_solo].spacing(gap);
    // Zeigt irgendein Bus NET, halten die anderen die Zeile frei: Meter und
    // Fader aller Busse bleiben auf einer Höhe.
    let mute_solo: Element<'a, BusStripMessage> = match net {
        Some((button, tip)) => column![buttons, hint_owned(look::place(Group::Control, button.into()), tip)].spacing(gap).into(),
        None if net_row => {
            let h = look::height_at(Group::Control, 22.0, crate::theme::s().bus_width - 2.0 * STRIP_PADDING);
            column![buttons, space().height(h)].spacing(gap).into()
        }
        None => buttons.into(),
    };

    // Sektionen in der Reihenfolge des Themes (BUG-044); kompakt fallen
    // Regler und Knöpfe weg, wo immer sie stehen.
    let mut header = Some(header);
    let mut fader_part = Some((route_warning, meter_fader, readout));
    let mut knobs = Some((limiter, delay));
    let mut buttons = Some(mute_solo);
    let mut content = column![].spacing(CONTENT_GAP);
    for section in crate::theme::s().bus_sections {
        match section {
            0 => {
                if let Some(h) = header.take() {
                    content = content.push(h);
                }
            }
            1 => {
                if let Some((warning, meter_fader, readout)) = fader_part.take() {
                    if let Some(warning) = warning.filter(|_| !density.ultra()) {
                        content = content.push(warning);
                    }
                    content = content.push(container(meter_fader).padding(Padding { top: 8.0, ..Padding::ZERO }).height(Length::Fill));
                    // Ultrakompakt: ohne dB-Zeile.
                    if !density.ultra() {
                        content = content.push(readout);
                    }
                }
            }
            2 if !density.compact() => {
                if let Some((limiter, delay)) = knobs.take() {
                    content = bus_knobs(content, bus, latency_edit, is_virtual, limiter, delay);
                }
            }
            3 if !density.compact() => {
                if let Some(b) = buttons.take() {
                    content = content.push(b);
                }
            }
            _ => {}
        }
    }

    let body: Element<'a, BusStripMessage> = if crate::components::elbow::on() {
        let color = if bus.id.starts_with('B') { t().strip_frame_bus_b } else { t().strip_frame_bus_a };
        crate::components::elbow::strip(content, STRIP_PADDING, color, t().strip_bg)
    } else {
        content.into()
    };

    container(body)
        .width(crate::theme::s().bus_width)
        .height(Length::Fill)
        .padding(crate::components::elbow::outer_padding(STRIP_PADDING))
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(t().strip_bg)),
            border: Border {
                color: t().border,
                width: crate::theme::s().border,
                radius: crate::theme::s().radius_large.into(),
            },
            text_color: Some(t().text_1),
            ..container::Style::default()
        })
        .into()
}

/// Sektion „knobs“ eines Bus-Strips (normale Ansicht): Latenzzeile,
/// Trennlinie, LIM/DELAY.
fn bus_knobs<'a>(
    content: iced::widget::Column<'a, BusStripMessage>,
    bus: &'a BusState,
    latency_edit: Option<&'a str>,
    is_virtual: bool,
    limiter: Element<'a, BusStripMessage>,
    delay: Option<Element<'a, BusStripMessage>>,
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
        );
    content
}

fn separator() -> Element<'static, BusStripMessage> {
    container(space().height(1))
        .width(Length::Fill)
        .style(|_theme: &Theme| container::Style {
            background: Some(Background::Color(t().border)),
            ..container::Style::default()
        })
        .into()
}

/// Wie die EQ-/DYN-Knöpfe der Kanäle: aktiv in Amber.
fn upmix_button_style(active: bool, status: iced::widget::button::Status) -> iced::widget::button::Style {
    let hovered = matches!(status, iced::widget::button::Status::Hovered);
    iced::widget::button::Style {
        background: Some(Background::Color(if active {
            iced::Color { a: 0.14, ..crate::theme::t().accent }
        } else if hovered {
            t().surface_hover
        } else {
            t().surface
        })),
        text_color: if active {
            crate::theme::t().accent_text
        } else if hovered {
            t().text_1
        } else {
            t().text_2
        },
        border: Border {
            color: if active { crate::theme::t().accent } else { t().border },
            width: crate::theme::s().border,
            radius: crate::theme::s().radius_small.into(),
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
            Some(Background::Color(t().surface_hover))
        } else {
            Some(Background::Color(t().surface))
        },
        text_color: t().alert,
        border: Border {
            color: t().alert,
            width: crate::theme::s().border,
            radius: crate::theme::s().radius_mid.into(),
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
    let field = iced::widget::text_input("0", &value).font(crate::theme::font_or_default())
        .size(10)
        .width(Length::Fixed(40.0))
        .padding(Padding::from([1, 3]))
        .align_x(iced::alignment::Horizontal::Right)
        .on_input(move |text| BusStripMessage::ExtraDelayInput { bus_id: id.clone(), text })
        .on_submit(BusStripMessage::ExtraDelaySubmit { bus_id: id2 })
        .style(|_t: &Theme, status| {
            let focused = matches!(status, iced::widget::text_input::Status::Focused { .. });
            iced::widget::text_input::Style {
                background: Background::Color(t().surface),
                border: Border {
                    color: if focused { crate::theme::t().accent } else { t().border },
                    width: crate::theme::s().border,
                    radius: crate::theme::s().radius_mid.into(),
                },
                icon: t().text_2,
                placeholder: t().text_2,
                value: t().text_1,
                selection: iced::Color { a: 0.35, ..crate::theme::t().accent },
            }
        });
    let row = row![
        hint(
            text(reported).size(9).color(t().text_2).into(),
            tr!("Latency the device reports.\nSYNC compensates it automatically."),
        ),
        space().width(Length::Fill),
        hint(
            row![field, label("ms").size(9).color(t().text_2)]
                .spacing(3)
                .align_y(iced::Alignment::Center)
                .into(),
            tr!("Additional delay of this output\nfor channels with SYNC, takes effect at once.\nIf this device is early: increase the value."),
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
        container(text(tip).size(10).color(t().text_1)).padding(6).style(|_t: &Theme| container::Style {
            background: Some(Background::Color(t().surface)),
            border: Border { color: t().border, width: crate::theme::s().border, radius: crate::theme::s().radius_mid.into() },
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
        container(text(tip).size(10).color(t().text_1)).padding(6).style(|_t: &Theme| container::Style {
            background: Some(Background::Color(t().surface)),
            border: Border { color: t().border, width: crate::theme::s().border, radius: crate::theme::s().radius_mid.into() },
            ..container::Style::default()
        }),
        iced::widget::tooltip::Position::Top,
    )
    .into()
}

/// Bereich der Zusatz-Verzögerung (ms), wie die Engine ihn begrenzt
/// (gemeinsam mit MIDI: `lm_protocol::midi::EXTRA_DELAY_RANGE`).
pub const EXTRA_DELAY_MIN: f32 = lm_protocol::midi::EXTRA_DELAY_RANGE.0;
pub const EXTRA_DELAY_MAX: f32 = lm_protocol::midi::EXTRA_DELAY_RANGE.1;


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

