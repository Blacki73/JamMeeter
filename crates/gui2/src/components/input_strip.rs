use crate::theme::t;
use iced::widget::{button, column, container, mouse_area, row, space};
use iced::{Background, Border, Element, Length, Padding, Theme};

use crate::state::mixer::{Device, Strip};

use crate::components::color_pad;
use crate::components::db_readout;
use crate::components::device_select::DeviceOption;
use crate::components::fader;
use crate::components::knob;
use crate::components::meter;
use crate::components::midi_learn::{self, Zone};
use crate::components::mute_solo_buttons;
use crate::components::routing_toggle_group;
use crate::components::scale;
use crate::components::strip_header;
use crate::theme::{label, text};
use lm_i18n::tr;
use lm_protocol::{BusId, MidiControl, MidiTarget};

const STRIP_PADDING: f32 = 8.0;
const SECTION_GAP: f32 = 10.0;
/// Schmalerer Fader als im Bus-Strip (34 px), damit rechts daneben die
/// Routing-/M/S-Spalte Platz hat (BUG-004).
const FADER_WIDTH: f32 = fader::INPUT_WIDTH;
/// Abstand zwischen Routing-Knöpfen (A1..B2) und M/S in der Spalte.
const BUTTON_GROUP_GAP: f32 = 10.0;
/// Abstand in der Zeile Meter, Skala, Fader, Knöpfe.
pub(crate) const METER_FADER_SPACING: f32 = 5.0;
/// Breitestes Meter eines Mehrkanal-Kanals: die Knopfspalte rechts vom Fader
/// (A1, M, SYNC …) braucht den Rest der festen Kanalbreite.
const METER_MAX_WIDTH: f32 = 17.0;


#[derive(Debug, Clone)]
pub enum InputStripMessage {
    GainChanged {
        strip_id: String,
        gain_db: f32,
    },

    /// Fader angefasst / losgelassen (der Wert kommt über `GainChanged`).
    GainDragStarted,
    GainDragEnded,

    /// Linksklick auf EQ: EQ ein-/ausschalten.
    ToggleEq {
        strip_id: String,
    },

    /// Rechtsklick auf EQ: Einstellungsfenster öffnen.
    OpenEq {
        strip_id: String,
    },

    /// Linksklick auf DYN: Gate und Kompressor gemeinsam ein-/ausschalten.
    ToggleDynamics {
        strip_id: String,
    },

    OpenDynamics {
        strip_id: String,
    },

    /// Linksklick auf FX: eigene Plugin-Kette überbrücken.
    ToggleFx {
        strip_id: String,
    },

    /// Rechtsklick auf FX: Plugin-Fenster öffnen.
    OpenFx {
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

    /// Programm-Chip angefasst: Ziehen zu einem anderen Kanal beginnt.
    /// `remember` = ganze Anwendung (Kanal wird gemerkt); false = ein
    /// einzelner Stream aus einer aufgeklappten Gruppe.
    AppDragStart {
        strip_id: String,
        name: String,
        streams: Vec<u32>,
        remember: bool,
    },

    /// Rechtsklick auf eine Gruppe (mehrere Streams): auf-/zuklappen.
    AppToggleExpand {
        strip_id: String,
        name: String,
    },

    /// Lautstärkeregler eines Programms oder eines einzelnen Streams bewegt
    /// (Prozent, kubisch); `streams` bestimmt, welcher Regler es ist.
    AppVolume {
        strip_id: String,
        streams: Vec<u32>,
        percent: f32,
    },
    /// Lautstärkeregler eines Programms losgelassen.
    AppVolumeReleased,

    /// Knopfspalte gescrollt: neues Ziel des Versatzes in px (die Spalte
    /// gleitet im Takt dorthin, `ButtonScroll::glide`).
    /// `pos` = der gezeichnete Versatz (auf den Bereich begrenzt).
    ButtonsScrolled {
        strip_id: String,
        pos: f32,
        target: f32,
    },

    /// SYNC: Ausgänge dieses Kanals zeitlich angleichen.
    SyncChanged {
        strip_id: String,
        on: bool,
    },

    ColorChanged {
        strip_id: String,
        x: f32,
        y: f32,
    },

    Header(String, strip_header::StripHeaderMessage),
    Meter(String, meter::MeterMessage),
    Knob(String, knob::KnobMessage),
    /// MIDI-Lernmodus: Element gewählt oder Verknüpfung entfernt.
    Midi(midi_learn::LearnMsg),
}

/// Rendert einen einzelnen Input-Strip.
///
/// Alle Backend-Aktionen werden über Nachrichten an die App gemeldet.
pub fn view<'a>(
    strip: &'a Strip,
    devices: &'a [Device],
    bus_ids: &'a [String],
    snapshot: meter::MeterSnapshot,
    pad: color_pad::ColorPadState,
    remove: Option<bool>,
    rename: Option<&'a str>,
    can_sync: bool,
    drop_target: bool,
    density: crate::components::strip_rack::Density,
    learn: Option<midi_learn::Learn<'a>>,
    scroll: ButtonScroll,
) -> Element<'a, InputStripMessage> {
    let is_hardware = strip.kind == "hardware";
    // MIDI-Lernmodus: Ziele dieses Kanals (`midi_learn::wrap`).
    let sid: lm_protocol::StripId = strip.id.parse().unwrap_or_default();
    let learn = learn.filter(|_| strip.id.parse::<lm_protocol::StripId>().is_ok());
    let on_strip = |c: MidiControl| MidiTarget::strip(c, sid);

    let device_display = if is_hardware {
        devices
            .iter()
            .find(|device| Some(device.node_name.as_str()) == strip.hw_key.as_deref())
            .map(|device| device.description.clone())
            // Gerät fehlt: zuletzt bekannter Name statt „bluez_output…“.
            .or_else(|| strip.hw_label.clone())
            .or_else(|| strip.hw_key.clone())
            .unwrap_or_else(|| "—".to_owned())
    } else {
        format!("lm.strip.{}", strip.id)
    };

    let device_options: Vec<DeviceOption> = if is_hardware {
        devices
            .iter()
            .filter(|device| device.media_class == "Audio/Source")
            .map(|device| DeviceOption::new(device.node_name.clone(), device.description.clone()))
            .collect()
    } else {
        Vec::new()
    };

    let header = strip_header::view(
        &strip.label,
        None,
        strip.hw_key.as_deref(),
        device_display,
        device_options,
        !is_hardware,
        remove,
        match rename {
            Some(value) => strip_header::NameEdit::Editing(value),
            None => strip_header::NameEdit::Renamable,
        },
        Some(&strip.format),
        !density.ultra(),
    )
    .map(move |message| InputStripMessage::Header(strip.id.clone(), message));

    let meter_widget = meter::view(snapshot, is_hardware, METER_MAX_WIDTH)
        .map(move |message| InputStripMessage::Meter(strip.id.clone(), message));

    // Ohne Skala (Theme) bekommt der Fader ihre Breite.
    let with_scale = crate::theme::s().fader_scale;
    let fader_width = fader::widget_width(if with_scale { FADER_WIDTH } else { FADER_WIDTH + scale::freed_width(METER_FADER_SPACING) });

    let fader_widget = fader::view_with_width(strip.gain_db, fader_width).map(move |message| match message {
        fader::FaderMessage::Start(_) => InputStripMessage::GainDragStarted,
        fader::FaderMessage::Changed(gain_db) => InputStripMessage::GainChanged {
            strip_id: strip.id.clone(),
            gain_db,
        },
        fader::FaderMessage::End => InputStripMessage::GainDragEnded,
    });
    let fader_widget = midi_learn::wrap(fader_widget, learn, vec![Zone::whole(on_strip(MidiControl::Gain))], InputStripMessage::Midi);


    let readout = db_readout::view(strip.gain_db);

    let gate = knob::Knob::new(
        knob::KnobId::Gate,
        "GATE",
        lm_protocol::midi::GATE_THRESHOLD_RANGE.0,
        lm_protocol::midi::GATE_THRESHOLD_RANGE.1,
        strip.gate.threshold_db,
        -40.0,
        |value| knob::KnobMessage::ValueChanged {
            id: knob::KnobId::Gate,
            value,
        },
    )
    .bypass(
        strip.gate.enabled,
        |enabled| knob::KnobMessage::EnabledChanged {
            id: knob::KnobId::Gate,
            enabled,
        },
    )
    .view()
    .map(move |message| InputStripMessage::Knob(strip.id.clone(), message));
    let gate = midi_learn::wrap(gate, learn, knob_zones(on_strip(MidiControl::GateThreshold)), InputStripMessage::Midi);

    let compressor = knob::Knob::new(
        knob::KnobId::Compressor,
        "COMP",
        lm_protocol::midi::COMP_THRESHOLD_RANGE.0,
        lm_protocol::midi::COMP_THRESHOLD_RANGE.1,
        strip.comp.threshold_db,
        -18.0,
        |value| knob::KnobMessage::ValueChanged {
            id: knob::KnobId::Compressor,
            value,
        },
    )
    .bypass(
        strip.comp.enabled,
        |enabled| knob::KnobMessage::EnabledChanged {
            id: knob::KnobId::Compressor,
            enabled,
        },
    )
    .view()
    .map(move |message| InputStripMessage::Knob(strip.id.clone(), message));
    let compressor = midi_learn::wrap(compressor, learn, knob_zones(on_strip(MidiControl::CompThreshold)), InputStripMessage::Midi);

    // Linksklick schaltet den EQ, Rechtsklick öffnet das EQ-Fenster.
    let eq_button = mouse_area(panel_button(
        "EQ",
        strip.eq.enabled,
        InputStripMessage::ToggleEq {
            strip_id: strip.id.clone(),
        },
    ))
    .on_right_press(InputStripMessage::OpenEq {
        strip_id: strip.id.clone(),
    })
    .interaction(iced::mouse::Interaction::Pointer);
    let eq_button = learn_or_hint(eq_button.into(), learn, on_strip(MidiControl::EqOn), tr!("Click: EQ on/off\nRight click: EQ settings"));

    // Linksklick schaltet Gate + Kompressor, Rechtsklick öffnet das DYN-Fenster.
    let dynamics_button = mouse_area(panel_button(
        "DYN",
        strip.gate.enabled || strip.comp.enabled,
        InputStripMessage::ToggleDynamics {
            strip_id: strip.id.clone(),
        },
    ))
    .on_right_press(InputStripMessage::OpenDynamics {
        strip_id: strip.id.clone(),
    })
    .interaction(iced::mouse::Interaction::Pointer);
    let dynamics_button = learn_or_hint(
        dynamics_button.into(),
        learn,
        on_strip(MidiControl::DynOn),
        tr!("Click: gate + compressor on/off\nRight click: dynamics settings"),
    );

    // Linksklick überbrückt die eigenen Plugins, Rechtsklick öffnet das FX-Fenster.
    let fx_button = mouse_area(panel_button(
        "FX",
        strip.fx_count > 0 && !strip.fx_bypass,
        InputStripMessage::ToggleFx {
            strip_id: strip.id.clone(),
        },
    ))
    .on_right_press(InputStripMessage::OpenFx {
        strip_id: strip.id.clone(),
    })
    .interaction(iced::mouse::Interaction::Pointer);
    let fx_button = learn_or_hint(
        fx_button.into(),
        learn,
        on_strip(MidiControl::FxOn),
        tr!("Click: your own plugins on/off (bypass)\nRight click: insert and adjust plugins"),
    );

    // EQ, DYN und FX nebeneinander oberhalb der Regler GATE und COMP.
    let panel_buttons = row![eq_button, dynamics_button, fx_button]
        .spacing(crate::theme::buttons::spacing(crate::theme::buttons::Group::Function, 8.0))
        .padding(Padding::from([0, 2]));

    // Mittig, auch in breiteren Kanälen (`strip_width`): die Regler haben
    // eine feste Breite.
    let knobs = container(row![gate, compressor].spacing(8).align_y(iced::Alignment::Start))
        .width(Length::Fill)
        .center_x(Length::Fill)
        .padding(Padding::from([0, 2]));

    let color = color_pad::view(pad).map(move |message| match message {
        color_pad::ColorPadMessage::Changed { x, y } => InputStripMessage::ColorChanged {
            strip_id: strip.id.clone(),
            x,
            y,
        },
    });

    // Routing (A1 … ), M/S und SYNC untereinander rechts neben dem Fader
    // (BUG-004), oben bündig mit dem Fader-Bereich; scrollt mit Pfeilen,
    // wenn nicht alle Knöpfe hineinpassen.
    let buttons = button_area(strip, bus_ids, can_sync, learn, scroll);

    let mut meter_fader = row![meter_widget].spacing(METER_FADER_SPACING);
    if with_scale {
        meter_fader = meter_fader.push(scale::Scale::view());
    }
    let mut meter_fader = meter_fader.push(fader_widget);
    // Ultrakompakt (BUG-033): ohne Knopfspalte und dB-Zeile.
    if !density.ultra() {
        meter_fader = meter_fader.push(buttons);
    }
    let meter_fader = meter_fader.align_y(iced::Alignment::Start);

    // Sektionen in der Reihenfolge des Themes (BUG-044); die Kompaktansicht
    // blendet EQ/DYN/FX, Regler, Farbfeld und Programmliste aus, wo immer sie
    // stehen. Die Trennlinie folgt der Fader-Sektion, wenn danach noch etwas kommt.
    let order = crate::theme::s().strip_sections;
    let mut header = Some(header);
    let mut fader_part = Some(meter_fader);
    let mut readout = Some(readout);
    let mut parts: [Option<Element<'a, InputStripMessage>>; 4] =
        [Some(panel_buttons.into()), Some(knobs.into()), Some(color), Some(apps_panel(strip, is_hardware))];
    let mut content = column![];
    let shown = |i: u8| i <= 1 || !density.compact();
    for (pos, &section) in order.iter().enumerate() {
        match section {
            0 => {
                if let Some(h) = header.take() {
                    content = content.push(h);
                }
            }
            1 => {
                if let Some(m) = fader_part.take() {
                    content = content.push(container(m).padding(Padding { top: 8.0, ..Padding::ZERO }).height(Length::Fill));
                }
                if let Some(r) = readout.take().filter(|_| !density.ultra()) {
                    content = content.push(readout_row(r, sync_info(strip, can_sync)));
                }
                if order[pos + 1..].iter().any(|s| *s >= 2 && shown(*s)) {
                    content = content.push(separator());
                }
            }
            n => {
                if shown(n) {
                    if let Some(e) = parts[usize::from(n - 2).min(3)].take() {
                        content = content.push(e);
                    }
                }
            }
        }
    }
    let content = content
    .spacing(SECTION_GAP)
    .width(Length::Fill)
    .height(Length::Fill);

    // Ellbogen-Theme: Rahmen in der Kanalfarbe, beim Ziehen heller, offline
    // gedämpft wie der Grund.
    let elbow = crate::components::elbow::on();
    let body: Element<'a, InputStripMessage> = if elbow {
        let mut color = if is_hardware { t().strip_frame_hardware } else { t().strip_frame_virtual };
        if drop_target {
            color = crate::theme::mix(color, t().ink, 0.35);
        }
        if !strip.online {
            color = ColorWithOpacity::apply(color, 0.45);
        }
        // Grund wie der Container unten, deckend (offline: gedämpft über `rack_bg`).
        let bg = if strip.online { t().strip_bg } else { crate::theme::mix(t().rack_bg, t().strip_bg, 0.45) };
        crate::components::elbow::strip(content, STRIP_PADDING, color, bg)
    } else {
        content.into()
    };

    container(body)
        .width(crate::theme::s().strip_width)
        .height(Length::Fill)
        .padding(crate::components::elbow::outer_padding(STRIP_PADDING))
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(if strip.online {
                t().strip_bg
            } else {
                ColorWithOpacity::apply(t().strip_bg, 0.45)
            })),
            border: Border {
                color: if drop_target { crate::theme::t().accent } else { t().border },
                width: if elbow { 0.0 } else if drop_target { 2.0 } else { crate::theme::s().border },
                radius: crate::theme::s().radius_large.into(),
            },
            text_color: Some(t().text_1),
            ..container::Style::default()
        })
        .into()
}

fn panel_button(
    label: &'static str,
    active: bool,
    message: InputStripMessage,
) -> Element<'static, InputStripMessage> {
    use crate::theme::buttons::{self as look, Group};
    let b: Element<'static, InputStripMessage> = button(look::face(Group::Function, active, label, |t| text(t.to_string()).size(look::font_size(Group::Function, 9.0)).wrapping(iced::widget::text::Wrapping::None).center().width(Length::Fill).into()))
        .width(Length::Fill)
        .height(look::length(Group::Function, 19.0))
        .padding(0)
        .style(look::style(Group::Function, active, crate::theme::style::filled(move |_theme: &Theme, status| {
            let hovered = matches!(status, iced::widget::button::Status::Hovered);

            iced::widget::button::Style {
                background: Some(Background::Color(if active {
                    t().control_glow
                } else if hovered {
                    t().surface_hover
                } else {
                    t().surface
                })),
                text_color: if active {
                    t().control_text
                } else if hovered {
                    t().text_2
                } else {
                    t().text_3
                },
                border: Border {
                    color: if active {
                        t().control
                    } else {
                        t().border
                    },
                    width: crate::theme::s().border,
                    radius: crate::theme::s().radius_small.into(),
                },
                ..iced::widget::button::Style::default()
            }
        })))
        .on_press(message)
        .into();
    look::place(Group::Function, b)
}

fn separator() -> Element<'static, InputStripMessage> {
    container(space().height(1))
        .width(Length::Fill)
        .style(|_theme: &Theme| container::Style {
            background: Some(Background::Color(t().border)),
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

/// Höhe der Scrollpfeile über und unter der Knopfspalte und ihr Abstand zu
/// den Knöpfen.
const ARROW_HEIGHT: f32 = 12.0;
const ARROW_GAP: f32 = 2.0;
/// Alle Knöpfe der Spalte sind gleich hoch.
const BUTTON_HEIGHT: f32 = routing_toggle_group::BUTTON_HEIGHT;

/// Ein Knopf der Spalte rechts neben dem Fader.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ButtonItem {
    Route(usize),
    Mute,
    Solo,
    Sync,
}

/// Die Knöpfe der Spalte, jeweils mit dem Abstand davor und ihrer Höhe bei
/// der Spaltenbreite `width` (Theme: `height` der Knopfgruppe, BUG-037).
fn button_items(buses: usize, with_sync: bool, width: f32) -> Vec<(ButtonItem, f32, f32)> {
    use crate::theme::buttons::{height_at, Group};
    let target = height_at(Group::Target, BUTTON_HEIGHT, width);
    let route_gap = crate::theme::buttons::spacing(Group::Target, routing_toggle_group::SPACING);
    let control = height_at(Group::Control, BUTTON_HEIGHT, width);
    let mut items: Vec<(ButtonItem, f32, f32)> =
        (0..buses).map(|i| (ButtonItem::Route(i), if i == 0 { 0.0 } else { route_gap }, target)).collect();
    items.push((ButtonItem::Mute, if items.is_empty() { 0.0 } else { BUTTON_GROUP_GAP }, control));
    items.push((ButtonItem::Solo, crate::theme::buttons::spacing(Group::Control, mute_solo_buttons::SPACING), control));
    if with_sync {
        items.push((ButtonItem::Sync, BUTTON_GROUP_GAP, control));
    }
    items
}

/// Höhe der Knöpfe `items[from..to]` (der Abstand vor dem ersten zählt nicht).
fn span(items: &[(ButtonItem, f32, f32)], from: usize, to: usize) -> f32 {
    items[from..to].iter().enumerate().map(|(i, (_, gap, h))| h + if i == 0 { 0.0 } else { *gap }).sum()
}

/// Versatz der Knopfspalte in px: `pos` wird gezeichnet, `target` ist das
/// Ziel von Pfeil oder Mausrad; `glide` (33-ms-Takt) bewegt `pos` weich
/// dorthin. Nur für die Sitzung.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ButtonScroll {
    pub pos: f32,
    pub target: f32,
}

impl ButtonScroll {
    /// Ein Schritt Richtung Ziel (gut 40 % des Rests, ~150 ms bis zum Ziel);
    /// `false`, wenn es schon da ist.
    pub fn glide(&mut self) -> bool {
        let rest = self.target - self.pos;
        if rest == 0.0 {
            return false;
        }
        self.pos = if rest.abs() < 0.5 { self.target } else { self.pos + rest * 0.45 };
        true
    }
}

/// Platz für den Ausschnitt und größter Versatz bei `height` px: `None`,
/// wenn alle Knöpfe passen (dann ohne Pfeile).
fn scroll_range(items: &[(ButtonItem, f32, f32)], height: f32) -> Option<(f32, f32)> {
    let total = span(items, 0, items.len());
    if total <= height {
        return None;
    }
    let room = (height - 2.0 * (ARROW_HEIGHT + ARROW_GAP)).max(0.0);
    Some((room, (total - room).max(0.0)))
}

/// Oberkante jedes Knopfs in der Spalte.
fn tops(items: &[(ButtonItem, f32, f32)]) -> Vec<f32> {
    let mut y = 0.0;
    items
        .iter()
        .enumerate()
        .map(|(i, (_, gap, h))| {
            if i > 0 {
                y += gap;
            }
            let top = y;
            y += h;
            top
        })
        .collect()
}

/// Ziel eines Pfeilklicks von `from` aus: die Oberkante des vorigen bzw.
/// nächsten Knopfs, begrenzt auf 0 … `max`.
fn step_target(items: &[(ButtonItem, f32, f32)], from: f32, max: f32, up: bool) -> f32 {
    let tops = tops(items);
    let to = if up {
        tops.iter().rev().copied().find(|t| *t < from - 0.5).unwrap_or(0.0)
    } else {
        tops.iter().copied().find(|t| *t > from + 0.5).unwrap_or(max)
    };
    to.clamp(0.0, max)
}

/// Knopfspalte: passen nicht alle Knöpfe, zeigt sie einen Ausschnitt mit
/// kleinen Pfeilen oben und unten (ein Klick gleitet zum nächsten Knopf) und
/// scrollt stufenlos mit Mausrad oder Touchpad.
fn button_area<'a>(
    strip: &'a Strip,
    bus_ids: &'a [String],
    can_sync: bool,
    learn: Option<midi_learn::Learn<'a>>,
    scroll: ButtonScroll,
) -> Element<'a, InputStripMessage> {
    let with_sync = strip.kind != "hardware";
    iced::widget::responsive(move |size| {
        let items = button_items(bus_ids.len(), with_sync, size.width);
        let mut list = column![].width(Length::Fill);
        for (i, (item, gap, _)) in items.iter().enumerate() {
            if i > 0 && *gap > 0.0 {
                list = list.push(space().height(*gap));
            }
            list = list.push(column_button(strip, bus_ids, can_sync, learn, *item));
        }
        let Some((_, max)) = scroll_range(&items, size.height) else { return list.into() };
        let pos = scroll.pos.clamp(0.0, max);
        let target = scroll.target.clamp(0.0, max);
        let to = |target: f32| InputStripMessage::ButtonsScrolled { strip_id: strip.id.clone(), pos, target };
        let up = (target > 0.5).then(|| to(step_target(&items, target, max, true)));
        let down = (target < max - 0.5).then(|| to(step_target(&items, target, max, false)));
        let area = column![
            scroll_arrow(true, up),
            container(crate::components::clip_scroll::clip_scroll(list, pos))
                .height(Length::Fill)
                .padding(Padding { top: ARROW_GAP, bottom: ARROW_GAP, ..Padding::ZERO }),
            scroll_arrow(false, down),
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        let id = strip.id.clone();
        mouse_area(area)
            .on_scroll(move |delta| {
                // Rad hoch = Inhalt nach unten = frühere Knöpfe; eine Raste
                // ≈ ein Knopf, Touchpad in Pixeln.
                let dy = match delta {
                    iced::mouse::ScrollDelta::Lines { y, .. } => -y * (BUTTON_HEIGHT + routing_toggle_group::SPACING),
                    iced::mouse::ScrollDelta::Pixels { y, .. } => -y,
                };
                InputStripMessage::ButtonsScrolled { strip_id: id.clone(), pos, target: (target + dy).clamp(0.0, max) }
            })
            .into()
    })
    .into()
}

/// Ein Knopf der Spalte, im MIDI-Lernmodus mit seinem Ziel.
fn column_button<'a>(
    strip: &'a Strip,
    bus_ids: &'a [String],
    can_sync: bool,
    learn: Option<midi_learn::Learn<'a>>,
    item: ButtonItem,
) -> Element<'a, InputStripMessage> {
    let sid: lm_protocol::StripId = strip.id.parse().unwrap_or_default();
    let on_strip = |c: MidiControl| MidiTarget::strip(c, sid);
    let (element, zone): (Element<'a, InputStripMessage>, Option<MidiTarget>) = match item {
        ButtonItem::Route(i) => {
            let bus = &bus_ids[i];
            let active = strip.routes.iter().any(|route| route.bus_id == *bus && route.enabled);
            let element = routing_toggle_group::route_button(
                bus,
                active,
                routing_toggle_group::RoutingToggleMessage::Toggle { bus_id: bus.clone(), enabled: !active },
            )
            .map(move |message| match message {
                routing_toggle_group::RoutingToggleMessage::Toggle { bus_id, enabled } => {
                    InputStripMessage::RouteChanged { strip_id: strip.id.clone(), bus_id, enabled }
                }
            });
            (element, BusId::parse(bus).map(|b| MidiTarget::route(sid, b)))
        }
        ButtonItem::Mute => (
            mute_solo_buttons::mute_button(strip.mute)
                .map(move |_| InputStripMessage::MuteChanged { strip_id: strip.id.clone(), muted: !strip.mute }),
            Some(on_strip(MidiControl::Mute)),
        ),
        ButtonItem::Solo => (
            mute_solo_buttons::solo_button(strip.solo)
                .map(move |_| InputStripMessage::SoloChanged { strip_id: strip.id.clone(), solo: !strip.solo }),
            Some(on_strip(MidiControl::Solo)),
        ),
        ButtonItem::Sync => {
            let on = strip.sync;
            use crate::theme::buttons::{self as look, Group};
            let element = button(look::face(Group::Control, on, "SYNC", |t| look::caption(t).size(look::font_size(Group::Control, 8.0)).into()))
                .width(Length::Fill)
                .height(look::length(Group::Control, BUTTON_HEIGHT))
                .padding(0)
                .style(look::style(Group::Control, on, crate::theme::style::filled(move |_t: &Theme, status| sync_button_style(on, can_sync, status))))
                .on_press_maybe(can_sync.then(|| InputStripMessage::SyncChanged { strip_id: strip.id.clone(), on: !on }))
                .into();
            (element, Some(on_strip(MidiControl::Sync)))
        }
    };
    let group = if matches!(item, ButtonItem::Route(_)) { crate::theme::buttons::Group::Target } else { crate::theme::buttons::Group::Control };
    // Breite/Lage nach dem Theme; der Lernrahmen bleibt am Knopf.
    crate::theme::buttons::place(group, midi_learn::wrap(element, learn, zone.map(Zone::whole).into_iter().collect(), InputStripMessage::Midi))
}

/// Pfeil über/unter der Knopfspalte; ohne Ziel (Ende erreicht) gedämpft.
fn scroll_arrow<'a>(up: bool, on_press: Option<InputStripMessage>) -> Element<'a, InputStripMessage> {
    let enabled = on_press.is_some();
    button(text(if up { "▲" } else { "▼" }).size(8).width(Length::Fill).height(Length::Fill).center())
        .width(Length::Fill)
        .height(ARROW_HEIGHT)
        .padding(0)
        .style(move |_t: &Theme, status| button::Style {
            background: None,
            text_color: if !enabled {
                ColorWithOpacity::apply(t().text_3, 0.4)
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                t().text_1
            } else {
                t().text_2
            },
            ..button::Style::default()
        })
        .on_press_maybe(on_press)
        .into()
}

/// Was SYNC gerade tut (verzögerter Ausgang und Zeit in ms); nur bei
/// eingeschaltetem SYNC.
fn sync_info<'a>(strip: &'a Strip, can_sync: bool) -> Option<Element<'a, InputStripMessage>> {
    if strip.kind == "hardware" || !strip.sync || !can_sync {
        return None;
    }
    let lines: Vec<String> = if strip.sync_delays.is_empty() { vec!["±0".to_owned()] } else { strip.sync_delays.clone() };
    let mut info = column![].spacing(1).align_x(iced::Alignment::End);
    for line in lines {
        info = info.push(text(line).size(8).color(crate::theme::t().accent));
    }
    Some(info.into())
}

/// Zeile der dB-Anzeige; die SYNC-Angabe liegt darin rechts, unter der
/// Knopfspalte (scrollt nicht mit).
fn readout_row<'a>(
    readout: Element<'a, InputStripMessage>,
    info: Option<Element<'a, InputStripMessage>>,
) -> Element<'a, InputStripMessage> {
    match info {
        None => readout,
        Some(info) => iced::widget::stack![readout, container(info).width(Length::Fill).align_x(iced::Alignment::End)].into(),
    }
}

/// SYNC wie die Routing-Knöpfe, aktiv in Akzentfarbe.
fn sync_button_style(on: bool, enabled: bool, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered);
    let text_color = match (enabled, on) {
        (false, _) => t().text_3,
        (true, true) => crate::theme::t().accent_text,
        (true, false) => t().text_2,
    };
    button::Style {
        background: Some(Background::Color(if on && enabled {
            iced::Color { a: 0.18, ..crate::theme::t().accent }
        } else if hovered && enabled {
            t().surface_hover
        } else {
            t().surface
        })),
        text_color,
        border: Border {
            color: if on && enabled { crate::theme::t().accent } else { t().border },
            width: crate::theme::s().border,
            radius: crate::theme::s().radius_mid.into(),
        },
        ..button::Style::default()
    }
}

/// Höhe der App-Liste unter dem Color-Pad (Hardware-Kanäle: gleich hohe
/// Lücke, damit Fader und Meter aller Eingänge bündig bleiben).
pub const APPS_HEIGHT: f32 = 84.0;

/// Programme, die gerade in diesen virtuellen Kanal spielen; jedes lässt sich
/// auf einen anderen virtuellen Kanal ziehen.
fn apps_panel<'a>(strip: &'a Strip, is_hardware: bool) -> Element<'a, InputStripMessage> {
    if is_hardware {
        return iced::widget::space().height(Length::Fixed(APPS_HEIGHT)).into();
    }
    let content: Element<'a, InputStripMessage> = if strip.apps.is_empty() {
        container(label(tr!("no playback")).size(9).color(t().text_3))
            .width(Length::Fill)
            .center_x(Length::Fill)
            .padding(Padding::from([4, 0]))
            .into()
    } else {
        let chips = strip.apps.iter().map(|app| {
            let group = app.streams.len() > 1;
            let label = if group {
                format!("{} {} ({})", if app.expanded { "▾" } else { "▸" }, app.name, app.streams.len())
            } else {
                app.name.clone()
            };
            let mut chip = iced::widget::mouse_area(
                container(text(label).size(10).color(t().text_1).wrapping(iced::widget::text::Wrapping::None))
                    .width(Length::Fill)
                    .padding(Padding::from([2, 6]))
                    .clip(true)
                    .style(app_chip_style),
            )
            .on_press(InputStripMessage::AppDragStart {
                strip_id: strip.id.clone(),
                name: app.name.clone(),
                streams: app.streams.clone(),
                remember: true,
            })
            .interaction(iced::mouse::Interaction::Grab);
            if group {
                chip = chip.on_right_press(InputStripMessage::AppToggleExpand {
                    strip_id: strip.id.clone(),
                    name: app.name.clone(),
                });
            }
            let chip: Element<'a, InputStripMessage> = if group {
                hint(chip.into(), tr!("Drag: move the whole application · Right click: single streams"))
            } else {
                chip.into()
            };
            let mut entry = column![chip, app_volume_row(strip, &app.streams, app.volume)].spacing(2);
            if group && app.expanded {
                for d in &app.details {
                    entry = entry.push(stream_row(strip, d));
                }
            }
            entry.into()
        });
        // Leiste eingebettet (eigene 3 px + 2 px Abstand), nicht über den
        // Einträgen: sonst verdeckt sie deren rechte Rundungen und die %-Zahl.
        iced::widget::scrollable(column(chips).spacing(5).width(Length::Fill))
            .direction(iced::widget::scrollable::Direction::Vertical(
                iced::widget::scrollable::Scrollbar::new().width(3).scroller_width(3).spacing(2),
            ))
            .height(Length::Fill)
            .into()
    };
    container(content).width(Length::Fill).height(Length::Fixed(APPS_HEIGHT)).into()
}

/// Ein Stream einer aufgeklappten Gruppe: eingerückt, Titel (ziehbar, wird
/// allein verschoben, ohne dass sich der Kanal der Anwendung ändert) und
/// eigener Lautstärkeregler.
fn stream_row<'a>(strip: &'a Strip, d: &'a crate::state::mixer::StreamChip) -> Element<'a, InputStripMessage> {
    let title = iced::widget::mouse_area(
        container(text(d.title.clone()).size(9).color(t().text_2).wrapping(iced::widget::text::Wrapping::None))
            .width(Length::Fill)
            .padding(Padding::from([1, 5]))
            .clip(true)
            .style(stream_chip_style),
    )
    .on_press(InputStripMessage::AppDragStart {
        strip_id: strip.id.clone(),
        name: d.title.clone(),
        streams: vec![d.id],
        remember: false,
    })
    .interaction(iced::mouse::Interaction::Grab);
    let body = column![title, app_volume_row(strip, std::slice::from_ref(&d.id), d.volume)].spacing(1);
    container(body).padding(Padding { left: 8.0, ..Padding::ZERO }).width(Length::Fill).into()
}

fn stream_chip_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(t().surface)),
        border: Border { color: t().border, width: crate::theme::s().border, radius: crate::theme::s().radius_small.into() },
        ..container::Style::default()
    }
}

/// Waagrechter Lautstärkeregler eines Programms (oder eines einzelnen
/// Streams) mit Prozentanzeige.
fn app_volume_row<'a>(strip: &'a Strip, streams: &[u32], volume: Option<f32>) -> Element<'a, InputStripMessage> {
    let percent = volume.map(crate::state::mixer::volume_to_percent);
    let (strip_id, streams) = (strip.id.clone(), streams.to_vec());
    let slider = iced::widget::slider(0.0..=100.0, percent.unwrap_or(100.0).min(100.0), move |p| {
        InputStripMessage::AppVolume { strip_id: strip_id.clone(), streams: streams.clone(), percent: p }
    })
    .step(1.0_f32)
    .on_release(InputStripMessage::AppVolumeReleased)
    .height(12)
    .width(Length::Fill)
    .style(app_volume_style);
    let readout = text(percent.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "–".into()))
        .size(9)
        .color(t().text_2)
        .width(Length::Fixed(26.0))
        .align_x(iced::alignment::Horizontal::Right);
    row![slider, readout].spacing(4).align_y(iced::Alignment::Center).into()
}

fn app_volume_style(_theme: &Theme, status: iced::widget::slider::Status) -> iced::widget::slider::Style {
    use iced::widget::slider::{Handle, HandleShape, Rail, Style};
    let hover = !matches!(status, iced::widget::slider::Status::Active);
    Style {
        rail: Rail {
            backgrounds: (Background::Color(crate::theme::t().accent), Background::Color(t().surface_hover)),
            width: 3.0,
            border: Border { radius: 1.5.into(), ..Border::default() },
        },
        handle: Handle {
            shape: HandleShape::Rectangle { width: 6, border_radius: 1.5.into() },
            background: Background::Color(if hover { t().text_1 } else { t().text_2 }),
            border_width: 0.0,
            border_color: iced::Color::TRANSPARENT,
        },
    }
}

/// Chip eines Programms (auch für die Vorschau beim Ziehen).
pub fn app_chip_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(t().surface_hover)),
        border: Border { color: t().border, width: crate::theme::s().border, radius: crate::theme::s().radius_mid.into() },
        ..container::Style::default()
    }
}

/// Ein Regler ist ein Lernziel: sein Wert, Drehknopf und Beschriftung
/// zusammen (wie DELAY; BUG-035). Ältere Zuordnungen zu GATE/COMP/LIM an/aus
/// wirken weiter; neu lernen lässt sich an/aus hier nicht mehr (DYN schaltet
/// Gate und Kompressor zusammen).
pub(crate) fn knob_zones(value: MidiTarget) -> Vec<Zone> {
    vec![Zone::whole(value)]
}

/// Im Lernmodus die Lernhülle (mit eigenem Tooltip), sonst der Hinweis.
fn learn_or_hint<'a>(
    content: Element<'a, InputStripMessage>,
    learn: Option<midi_learn::Learn<'_>>,
    target: MidiTarget,
    tip: &'static str,
) -> Element<'a, InputStripMessage> {
    match learn {
        Some(_) => midi_learn::wrap(content, learn, vec![Zone::whole(target)], InputStripMessage::Midi),
        None => hint(content, tip),
    }
}

fn hint<'a>(content: Element<'a, InputStripMessage>, tip: &'static str) -> Element<'a, InputStripMessage> {
    iced::widget::tooltip(
        content,
        container(text(tip).size(10).color(t().text_1)).padding(6).style(|_t: &Theme| container::Style {
            background: Some(iced::Background::Color(t().surface)),
            border: iced::Border { color: t().border, width: crate::theme::s().border, radius: crate::theme::s().radius_mid.into() },
            ..container::Style::default()
        }),
        iced::widget::tooltip::Position::Top,
    )
    .into()
}

#[cfg(test)]
mod button_area_tests {
    use super::*;

    /// Vier Busse, M, S, SYNC: 4·22 + 3·4 + 10 + 22 + 4 + 22 + 10 + 22 = 190 px.
    #[test]
    fn everything_fits_without_arrows() {
        let items = button_items(4, true, 40.0);
        assert_eq!(items.len(), 7);
        assert_eq!(span(&items, 0, items.len()), 190.0);
        assert_eq!(scroll_range(&items, 190.0), None);
        assert_eq!(scroll_range(&items, 400.0), None);
    }

    /// Zu wenig Platz: Pfeile (2 · 14 px) gehen ab; ein Pfeil gleitet zur
    /// Oberkante des nächsten bzw. vorigen Knopfs, begrenzt auf 0 … max.
    #[test]
    fn arrows_step_to_the_next_button_top_within_the_range() {
        let items = button_items(8, true, 40.0); // 11 Knöpfe, 8·22 + 7·4 + 10 + 22 + 4 + 22 + 10 + 22 = 294
        let (room, max) = scroll_range(&items, 128.0).unwrap();
        assert_eq!((room, max), (100.0, 194.0));
        assert_eq!(step_target(&items, 0.0, max, false), 26.0);
        assert_eq!(step_target(&items, 26.0, max, false), 52.0);
        assert_eq!(step_target(&items, 40.0, max, true), 26.0);
        assert_eq!(step_target(&items, 10.0, max, true), 0.0);
        // Hinter dem letzten Anfang unterhalb von max: max.
        assert_eq!(step_target(&items, 190.0, max, false), max);
        assert_eq!(step_target(&items, max, max, false), max);
    }

    /// Das Gleiten erreicht das Ziel in wenigen Takten und bleibt dann stehen.
    #[test]
    fn glide_reaches_the_target_and_stops() {
        let mut s = ButtonScroll { pos: 0.0, target: 26.0 };
        let mut ticks = 0;
        while s.glide() {
            ticks += 1;
            assert!(s.pos <= 26.0);
        }
        assert_eq!(s.pos, 26.0);
        assert!((3..=10).contains(&ticks), "{ticks} ticks");
        assert!(!s.glide());
    }

    /// Hardware-Kanäle haben kein SYNC.
    #[test]
    fn hardware_strips_have_no_sync_button() {
        assert!(!button_items(2, false, 40.0).iter().any(|(i, _, _)| *i == ButtonItem::Sync));
        assert_eq!(button_items(0, false, 40.0)[0], (ButtonItem::Mute, 0.0, BUTTON_HEIGHT));
    }
}
