//! Seite „MIDI“ des Einstellungsdialogs (docs/PlanMidiLearn.md, Phase 3):
//! Hauptschalter, erkannte Geräte, Soft Takeover und die Verknüpfungen des
//! Profils (Gerät und Art wählbar, × entfernt). Gelernt wird im Mischpult
//! (MIDI in der Titelleiste, `midi_learn`).

use crate::components::midi_learn::mode_name;
use crate::components::network_settings::panel_button;
use crate::theme::t;
use crate::theme::{label, text};
use iced::widget::{button, checkbox, column, pick_list, row, toggler, Space};
use iced::{Alignment, Element, Length, Padding};
use lm_i18n::tr;
use lm_protocol::{BusId, BusState, EngineCommand, MidiBinding, MidiConfig, MidiControl, MidiMode, MidiTarget, StripId, StripState};
use std::fmt;

#[derive(Debug, Clone)]
pub enum MidiMsg {
    Enable(bool),
    SoftTakeover(bool),
    Device(usize, DeviceChoice),
    Mode(usize, MidiMode),
    Remove(usize),
    /// „Alle entfernen“: erst fragen, dann entfernen.
    ClearAll,
    ClearAllConfirm,
    ClearAllCancel,
    DismissError,
}

/// Gerät einer Verknüpfung: jedes oder ein bestimmtes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceChoice {
    Any,
    Named(String),
}

impl DeviceChoice {
    fn of(device: Option<&str>) -> Self {
        device.map_or(DeviceChoice::Any, |d| DeviceChoice::Named(d.to_owned()))
    }
}

impl fmt::Display for DeviceChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeviceChoice::Any => f.write_str(tr!("Any device")),
            DeviceChoice::Named(name) => f.write_str(name),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ModeChoice(MidiMode);

impl fmt::Display for ModeChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(mode_name(self.0))
    }
}

pub struct MidiView<'a> {
    pub enabled: bool,
    pub config: &'a MidiConfig,
    pub devices: &'a [String],
    pub strips: &'a [StripState],
    pub buses: &'a [BusState],
    pub error: Option<&'a str>,
    pub clear_armed: bool,
}

/// Befehl an die Engine zu einer Nachricht der Seite (`None`: nur Anzeige).
pub fn command(config: &MidiConfig, msg: &MidiMsg) -> Option<EngineCommand> {
    let update = |index: usize, change: &dyn Fn(&mut MidiBinding)| {
        let mut binding = config.bindings.get(index)?.clone();
        change(&mut binding);
        Some(EngineCommand::UpdateMidiBinding { index, binding })
    };
    match msg {
        MidiMsg::Enable(on) => Some(EngineCommand::SetMidiEnabled { on: *on }),
        MidiMsg::SoftTakeover(on) => Some(EngineCommand::SetMidiSoftTakeover { on: *on }),
        MidiMsg::Device(i, choice) => update(*i, &|b| {
            b.device = match choice {
                DeviceChoice::Any => None,
                DeviceChoice::Named(name) => Some(name.clone()),
            }
        }),
        MidiMsg::Mode(i, mode) => update(*i, &|b| b.mode = *mode),
        MidiMsg::Remove(index) => Some(EngineCommand::RemoveMidiBinding { index: *index }),
        MidiMsg::ClearAllConfirm => Some(EngineCommand::ClearMidiBindings { target: None }),
        MidiMsg::ClearAll | MidiMsg::ClearAllCancel | MidiMsg::DismissError => None,
    }
}

/// Name eines Bedienelements für die Liste.
pub fn control_name(c: MidiControl) -> &'static str {
    match c {
        MidiControl::Gain => tr!("Fader"),
        MidiControl::Mute => "M",
        MidiControl::Solo => "S",
        MidiControl::Route => tr!("Routing"),
        MidiControl::Sync => "SYNC",
        MidiControl::GateThreshold => tr!("GATE threshold"),
        MidiControl::GateOn => tr!("GATE on/off"),
        MidiControl::CompThreshold => tr!("COMP threshold"),
        MidiControl::CompOn => tr!("COMP on/off"),
        MidiControl::EqOn => tr!("EQ on/off"),
        MidiControl::DynOn => tr!("DYN on/off"),
        MidiControl::FxOn => tr!("FX on/off"),
        MidiControl::LimiterThreshold => tr!("LIM threshold"),
        MidiControl::LimiterOn => tr!("LIM on/off"),
        MidiControl::ExtraDelay => "DELAY",
    }
}

/// „Mic · Fader“, „Mic → A1“, „A1 · LIM on/off“.
/// `strips`/`buses`: Kennung und Name.
pub fn target_label(target: &MidiTarget, strips: &[(StripId, &str)], buses: &[(BusId, &str)]) -> String {
    let strip = target.strip.map(|id| strips.iter().find(|s| s.0 == id).map_or_else(|| format!("#{id}"), |s| s.1.to_owned()));
    let bus = target.bus.map(|id| {
        let label = buses.iter().find(|b| b.0 == id).map(|b| b.1).unwrap_or_default();
        if label.is_empty() || label == id.to_string() { id.to_string() } else { format!("{id} {label}") }
    });
    match (target.control, strip, bus) {
        (MidiControl::Route, Some(s), Some(b)) => format!("{s} → {b}"),
        (c, Some(s), None) | (c, None, Some(s)) => format!("{s} · {}", control_name(c)),
        (c, _, _) => control_name(c).to_owned(),
    }
}

pub fn view(v: MidiView<'_>) -> Element<'_, MidiMsg> {
    let header = row![
        label(tr!("MIDI CONTROL")).size(12),
        Space::new().width(Length::Fill),
        toggler(v.enabled).size(16).on_toggle(MidiMsg::Enable),
    ]
    .align_y(Alignment::Center);

    let mut content = column![
        header,
        text(tr!(
            "Faders, buttons and knobs of a MIDI controller move the mixer. To link one: click MIDI in the title bar, \
             click a fader, button or knob in the mixer, then move a control on your device. Right click removes a link, \
             Esc ends learn mode. The links belong to the profile."
        ))
        .size(11)
        .color(t().panel_text_2),
    ]
    .spacing(8);
    if !v.enabled {
        content = content.push(note(tr!("Off: JAMMeeter listens to no MIDI device."), t().panel_text_3));
    }
    if let Some(error) = v.error {
        content = content.push(
            row![
                text(error.to_owned()).size(11).color(t().error).width(Length::Fill),
                small_button("OK", false).on_press(MidiMsg::DismissError),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }

    // ---- Geräte ----
    content = content.push(section(tr!("DEVICES")));
    if !v.enabled {
        content = content.push(note(tr!("Shown while MIDI is on."), t().panel_text_3));
    } else if v.devices.is_empty() {
        content = content.push(note(tr!("No MIDI device found. Devices appear here as soon as they are plugged in."), t().panel_text_3));
    }
    if v.enabled {
        for d in v.devices {
            content = content.push(text(d.clone()).size(12));
        }
    }
    content = content.push(
        checkbox(v.config.soft_takeover)
            .label(tr!("Soft takeover: a fader or knob only takes over once it reaches the current value"))
            .text_size(12)
            .font(crate::theme::font_or_default())
            .on_toggle(MidiMsg::SoftTakeover),
    );

    // ---- Verknüpfungen ----
    content = content.push(section(tr!("LINKS IN THIS PROFILE")));
    if v.config.bindings.is_empty() {
        content = content.push(note(tr!("None yet. Click MIDI in the title bar to learn."), t().panel_text_3));
    }
    let strips: Vec<(StripId, &str)> = v.strips.iter().map(|s| (s.id, s.label.as_str())).collect();
    let buses: Vec<(BusId, &str)> = v.buses.iter().map(|b| (b.id, b.label.as_str())).collect();
    // Gerätewahl: jedes Gerät, die verbundenen und die der Verknüpfungen.
    let mut devices: Vec<DeviceChoice> = vec![DeviceChoice::Any];
    for d in v.devices.iter().map(String::as_str).chain(v.config.bindings.iter().filter_map(|b| b.device.as_deref())) {
        let choice = DeviceChoice::Named(d.to_owned());
        if !devices.contains(&choice) {
            devices.push(choice);
        }
    }
    for (i, b) in v.config.bindings.iter().enumerate() {
        let mode: Element<'_, MidiMsg> = if b.target.control.is_switch() {
            let modes = [MidiMode::Toggle, MidiMode::Momentary, MidiMode::Absolute].map(ModeChoice);
            pick_list(modes, Some(ModeChoice(b.mode)), move |m: ModeChoice| MidiMsg::Mode(i, m.0))
                .text_size(11)
                .font(crate::theme::font_or_default())
                .width(Length::Fixed(110.0))
                .into()
        } else {
            text(mode_name(b.mode)).size(11).color(t().panel_text_2).width(Length::Fixed(110.0)).into()
        };
        let offline = b.device.as_ref().is_some_and(|d| !v.devices.contains(d));
        content = content.push(
            row![
                text(b.source.short_label()).size(12).font(iced::Font::MONOSPACE).width(Length::Fixed(64.0)),
                text(target_label(&b.target, &strips, &buses)).size(12).width(Length::Fill),
                pick_list(devices.clone(), Some(DeviceChoice::of(b.device.as_deref())), move |d| MidiMsg::Device(i, d))
                    .text_size(11)
                    .font(crate::theme::font_or_default())
                    .width(Length::Fixed(190.0)),
                mode,
                small_button("×", false).on_press(MidiMsg::Remove(i)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
        if offline && v.enabled {
            content = content.push(row![Space::new().width(70), note(tr!("Device not connected"), t().warn)]);
        }
    }
    if !v.config.bindings.is_empty() {
        let clear: Element<'_, MidiMsg> = if v.clear_armed {
            row![
                text(tr!("Remove all links of this profile?")).size(11).color(t().warn),
                small_button(tr!("REMOVE ALL"), true).on_press(MidiMsg::ClearAllConfirm),
                small_button(tr!("CANCEL"), false).on_press(MidiMsg::ClearAllCancel),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        } else {
            small_button(tr!("REMOVE ALL"), false).on_press(MidiMsg::ClearAll).into()
        };
        content = content.push(row![Space::new().width(Length::Fill), clear]);
    }

    content.width(Length::Fill).into()
}

fn note(message: &str, color: iced::Color) -> Element<'_, MidiMsg> {
    text(message).size(11).color(color).into()
}

fn section(label: &str) -> Element<'_, MidiMsg> {
    text(label).size(10).color(t().panel_text_3).into()
}

fn small_button(label: &str, accent: bool) -> button::Button<'_, MidiMsg> {
    button(text(label).size(10)).padding(Padding::from([3, 8])).style(crate::theme::style::filled(panel_button(accent)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lm_protocol::{MidiKind, MidiSource};

    fn config() -> MidiConfig {
        MidiConfig {
            bindings: vec![MidiBinding {
                device: Some("Oxygen Pro 49: USB MIDI".into()),
                source: MidiSource { kind: MidiKind::Note, channel: 9, number: 36 },
                target: MidiTarget::strip(MidiControl::Mute, 1),
                mode: MidiMode::Toggle,
            }],
            ..MidiConfig::default()
        }
    }

    #[test]
    fn device_and_mode_changes_update_only_that_binding() {
        let c = config();
        let Some(EngineCommand::UpdateMidiBinding { index, binding }) = command(&c, &MidiMsg::Device(0, DeviceChoice::Any)) else {
            panic!("no update")
        };
        assert_eq!(index, 0);
        assert_eq!(binding.device, None);
        assert_eq!(binding.source, c.bindings[0].source);
        let Some(EngineCommand::UpdateMidiBinding { binding, .. }) = command(&c, &MidiMsg::Mode(0, MidiMode::Momentary)) else {
            panic!("no update")
        };
        assert_eq!(binding.mode, MidiMode::Momentary);
        assert_eq!(binding.device.as_deref(), Some("Oxygen Pro 49: USB MIDI"));
        // Index außerhalb (Liste hat sich geändert): kein Befehl.
        assert!(command(&c, &MidiMsg::Mode(3, MidiMode::Toggle)).is_none());
        // Erst fragen.
        assert!(command(&c, &MidiMsg::ClearAll).is_none());
        assert!(matches!(command(&c, &MidiMsg::ClearAllConfirm), Some(EngineCommand::ClearMidiBindings { target: None })));
    }

    #[test]
    fn targets_read_like_the_mixer() {
        let (s, b) = (&[(1, "Mic")][..], &[(BusId::A1, "A1")][..]);
        assert_eq!(target_label(&MidiTarget::strip(MidiControl::Gain, 1), s, b), "Mic · Fader");
        assert_eq!(target_label(&MidiTarget::route(1, BusId::A1), s, b), "Mic → A1");
        assert_eq!(target_label(&MidiTarget::bus(MidiControl::LimiterOn, BusId::A1), s, b), "A1 · LIM on/off");
        assert_eq!(target_label(&MidiTarget::strip(MidiControl::Gain, 9), s, b), "#9 · Fader");
    }
}
