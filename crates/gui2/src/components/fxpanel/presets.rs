//! FX-Presets im FX-Fenster: die Plugin-Kette eines Kanals (Plugins mit
//! Einstellungen, externer Insert, Platz von GATE/COMP/EQ) unter einem Namen
//! speichern und in jeden Kanal jedes Profils laden. Aufbau wie das
//! Profil-Menü: `update` ist rein und gibt den Engine-Befehl zurück.

use crate::theme::{label, t, text};
use iced::widget::{button, column, container, row, scrollable, space, text_input, toggler, tooltip};
use iced::{Alignment, Background, Border, Element, Length, Padding, Theme};
use lm_i18n::tr;
use lm_protocol::{EngineCommand, StripId};

/// Namensfeld (bekommt den Fokus).
pub const NAME_ID: &str = "fx-preset-name";

#[derive(Debug, Clone, PartialEq)]
pub enum Mode {
    List,
    /// Namenseingabe: neues Preset aus der Kette (`None`) oder Umbenennen.
    Name { rename: Option<String>, text: String },
    /// Rückfrage: Kette des Kanals durch das Preset ersetzen.
    ConfirmLoad(String),
    /// Rückfrage: vorhandenes Preset mit der Kette überschreiben.
    ConfirmOverwrite(String),
    ConfirmDelete(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PresetMenu {
    pub mode: Mode,
    pub error: Option<String>,
    /// Befehl gesendet, Antwort (State oder Fehler) steht aus.
    pub pending: bool,
}

impl Default for PresetMenu {
    fn default() -> Self {
        Self { mode: Mode::List, error: None, pending: false }
    }
}

#[derive(Debug, Clone)]
pub enum PresetMsg {
    Load(String),
    /// Kette unter neuem Namen speichern.
    StartSave,
    /// Kette in dieses Preset speichern.
    Overwrite(String),
    StartRename(String),
    AskDelete(String),
    /// Im Effekt-Umschalter zeigen (true) oder nicht.
    Switcher(String, bool),
    Input(String),
    Submit,
    Confirm,
    Cancel,
}

/// Wofür das Menü gerade arbeitet.
pub struct Ctx<'a> {
    pub strip: StripId,
    /// Der Kanal hat Plugins (Laden fragt dann nach).
    pub has_plugins: bool,
    pub presets: &'a [String],
    /// Zuletzt in diesen Kanal geladenes / aus ihm gespeichertes Preset.
    pub current: Option<&'a str>,
    /// Im Effekt-Umschalter ausgeblendete Presets.
    pub hidden: &'a [String],
}

/// Was die App tun soll.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub command: Option<EngineCommand>,
    pub focus: bool,
}

impl PresetMenu {
    pub fn update(&mut self, msg: PresetMsg, ctx: &Ctx<'_>) -> Outcome {
        let mut out = Outcome::default();
        let strip = ctx.strip;
        self.error = None;
        // Der Schalter wirkt sofort und lässt eine laufende Eingabe stehen.
        if let PresetMsg::Switcher(name, shown) = msg {
            out.command = Some(EngineCommand::SetFxPresetInSwitcher { name, shown });
            return out;
        }
        match msg {
            PresetMsg::Load(name) => {
                if ctx.has_plugins {
                    self.mode = Mode::ConfirmLoad(name);
                } else {
                    out.command = Some(EngineCommand::LoadFxPreset { strip, name });
                }
            }
            PresetMsg::StartSave => {
                let text = ctx.current.map_or_else(|| tr!("New preset").to_string(), str::to_string);
                self.mode = Mode::Name { rename: None, text };
                out.focus = true;
            }
            PresetMsg::Overwrite(name) => self.mode = Mode::ConfirmOverwrite(name),
            PresetMsg::StartRename(name) => {
                self.mode = Mode::Name { text: name.clone(), rename: Some(name) };
                out.focus = true;
            }
            PresetMsg::AskDelete(name) => self.mode = Mode::ConfirmDelete(name),
            PresetMsg::Input(t) => {
                if let Mode::Name { text, .. } = &mut self.mode {
                    *text = t;
                }
            }
            PresetMsg::Submit => {
                if let Mode::Name { rename, text } = &self.mode {
                    let name = text.trim().to_string();
                    match rename {
                        Some(from) if *from == name => self.mode = Mode::List,
                        Some(from) => out.command = Some(EngineCommand::RenameFxPreset { from: from.clone(), to: name }),
                        // Gibt es den Namen schon, erst nachfragen.
                        None if ctx.presets.contains(&name) => self.mode = Mode::ConfirmOverwrite(name),
                        None => out.command = Some(EngineCommand::SaveFxPreset { strip, name }),
                    }
                }
            }
            PresetMsg::Confirm => {
                out.command = match &self.mode {
                    Mode::ConfirmLoad(name) => Some(EngineCommand::LoadFxPreset { strip, name: name.clone() }),
                    Mode::ConfirmOverwrite(name) => Some(EngineCommand::SaveFxPreset { strip, name: name.clone() }),
                    Mode::ConfirmDelete(name) => Some(EngineCommand::DeleteFxPreset { name: name.clone() }),
                    _ => None,
                };
            }
            PresetMsg::Cancel => self.mode = Mode::List,
            PresetMsg::Switcher(..) => {}
        }
        if out.command.is_some() {
            self.pending = true;
        }
        out
    }

    /// Neuer Engine-State: ein ausstehender Befehl ist erledigt.
    pub fn on_state(&mut self) {
        if self.pending {
            self.pending = false;
            self.mode = Mode::List;
            self.error = None;
        }
    }

    /// Die Engine hat abgelehnt: Eingabe bleibt, Meldung erscheint.
    pub fn on_error(&mut self, message: String) {
        self.pending = false;
        self.error = Some(message);
    }
}

pub fn view<'a>(menu: &'a PresetMenu, ctx: &Ctx<'a>, strip_label: &'a str) -> Element<'a, PresetMsg> {
    let small = |s: &'static str, msg: PresetMsg| {
        button(text(s).size(9).center()).padding(Padding::from([3, 6])).style(crate::theme::style::filled(small_button)).on_press(msg)
    };
    let mut list = column![].spacing(2);
    for name in ctx.presets {
        let current = ctx.current == Some(name.as_str());
        let shown = !ctx.hidden.contains(name);
        let switch = tooltip(
            toggler(shown).size(14).on_toggle({
                let name = name.clone();
                move |on| PresetMsg::Switcher(name.clone(), on)
            }),
            container(text(if shown { tr!("Shown in the effect switcher") } else { tr!("Not shown in the effect switcher") }).size(10).color(t().panel_text_1))
                .padding(6)
                .style(|_t: &Theme| container::Style {
                    background: Some(Background::Color(t().panel_surface)),
                    border: Border { color: t().panel_border, width: crate::theme::s().border, radius: crate::theme::s().radius_mid.into() },
                    ..container::Style::default()
                }),
            tooltip::Position::Top,
        );
        list = list.push(
            row![
                switch,
                button(
                    row![
                        text(if current { "●" } else { "" }).size(9).color(t().accent).width(Length::Fixed(12.0)),
                        text(name.clone())
                            .size(12)
                            .color(if current { t().accent } else { t().panel_text_1 })
                            .wrapping(iced::widget::text::Wrapping::None),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(Padding::from([4, 6]))
                .style(move |t: &Theme, s| row_button(t, s, current))
                .on_press(PresetMsg::Load(name.clone())),
                small(tr!("SAVE"), PresetMsg::Overwrite(name.clone())),
                small(tr!("RENAME"), PresetMsg::StartRename(name.clone())),
                small("×", PresetMsg::AskDelete(name.clone())),
            ]
            .spacing(3)
            .align_y(Alignment::Center),
        );
    }
    let list: Element<'a, PresetMsg> = if ctx.presets.is_empty() {
        text(tr!("No presets yet. “+ Save chain as preset” stores this channel's plugins."))
            .size(11)
            .color(t().panel_text_3)
            .into()
    } else {
        scrollable(list).height(Length::Fill).into()
    };

    let confirm = |question: String, yes: &'static str, danger: bool| -> Element<'a, PresetMsg> {
        let c = if danger { t().danger } else { t().accent };
        column![
            text(question).size(11).color(t().panel_text_1),
            row![
                space().width(Length::Fill),
                button(label(yes).size(10).color_maybe(crate::theme::style::label_color(c)))
                    .padding(Padding::from([5, 10]))
                    .style(crate::theme::style::filled(small_button))
                    .on_press(PresetMsg::Confirm),
                button(label(tr!("Cancel")).size(10)).padding(Padding::from([5, 10])).style(crate::theme::style::filled(small_button)).on_press(PresetMsg::Cancel),
            ]
            .spacing(4),
        ]
        .spacing(6)
        .into()
    };
    let bottom: Element<'a, PresetMsg> = match &menu.mode {
        Mode::List => button(label(tr!("+ Save chain as preset")).size(11).center().width(Length::Fill))
            .width(Length::Fill)
            .padding(Padding::from([5, 0]))
            .style(crate::theme::style::filled(small_button))
            .on_press(PresetMsg::StartSave)
            .into(),
        Mode::Name { rename, text: value } => column![
            text(match rename {
                Some(from) => tr!("Rename “{name}” to:", name = from),
                None => tr!("Save the chain of “{strip}” as:", strip = strip_label),
            })
            .size(10)
            .color(t().panel_text_2),
            row![
                text_input("Name", value)
                    .font(crate::theme::font_or_default())
                    .id(NAME_ID)
                    .on_input(PresetMsg::Input)
                    .on_submit(PresetMsg::Submit)
                    .size(12)
                    .padding(5)
                    .width(Length::Fill),
                button(label("OK").size(10)).padding(Padding::from([5, 10])).style(crate::theme::style::filled(small_button)).on_press(PresetMsg::Submit),
                button(label(tr!("Cancel")).size(10)).padding(Padding::from([5, 10])).style(crate::theme::style::filled(small_button)).on_press(PresetMsg::Cancel),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        ]
        .spacing(4)
        .into(),
        Mode::ConfirmLoad(name) => confirm(tr!("Replace the plugins of “{strip}” with preset “{name}”?", strip = strip_label, name = name), tr!("Load"), false),
        Mode::ConfirmOverwrite(name) => confirm(tr!("Overwrite preset “{name}” with the chain of “{strip}”?", name = name, strip = strip_label), tr!("Overwrite"), false),
        Mode::ConfirmDelete(name) => confirm(tr!("Delete preset “{name}”?", name = name), tr!("Delete"), true),
    };

    let mut body = column![
        label(tr!("FX PRESETS")).size(9).color(t().panel_text_3),
        text(tr!("A preset holds the plugins with their settings and the places of GATE, COMP and EQ. It can be loaded into any channel of any profile; loading replaces the channel's plugins."))
            .size(10)
            .color(t().panel_text_2),
        list,
        bottom,
    ]
    .spacing(8)
    .height(Length::Fill);
    if let Some(e) = &menu.error {
        body = body.push(text(e.clone()).size(10).color(t().danger));
    }
    body.into()
}

fn row_button(_t: &Theme, status: button::Status, active: bool) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered);
    button::Style {
        background: Some(Background::Color(if active {
            t().accent_glow
        } else if hovered {
            t().panel_hover
        } else {
            t().panel_surface
        })),
        text_color: t().panel_text_1,
        border: Border { radius: crate::theme::s().radius_small.into(), ..Border::default() },
        ..button::Style::default()
    }
}

fn small_button(_t: &Theme, status: button::Status) -> button::Style {
    let (bg, fg) = match status {
        button::Status::Hovered => (t().panel_hover, t().panel_text_1),
        button::Status::Disabled => (t().panel_surface, t().panel_text_3),
        _ => (t().panel_surface, t().panel_text_2),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border { color: t().panel_border, width: crate::theme::s().border, radius: crate::theme::s().radius_small.into() },
        ..button::Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx<'a>(presets: &'a [String], has_plugins: bool) -> Ctx<'a> {
        Ctx { strip: 3, has_plugins, presets, current: None, hidden: &[] }
    }

    #[test]
    fn loading_asks_only_when_plugins_would_be_replaced() {
        let p = vec!["Voice".to_string()];
        let mut m = PresetMenu::default();
        let out = m.update(PresetMsg::Load("Voice".into()), &ctx(&p, false));
        assert_eq!(out.command, Some(EngineCommand::LoadFxPreset { strip: 3, name: "Voice".into() }));
        m.on_state();
        assert!(m.update(PresetMsg::Load("Voice".into()), &ctx(&p, true)).command.is_none());
        assert_eq!(m.mode, Mode::ConfirmLoad("Voice".into()));
        let out = m.update(PresetMsg::Confirm, &ctx(&p, true));
        assert_eq!(out.command, Some(EngineCommand::LoadFxPreset { strip: 3, name: "Voice".into() }));
        m.on_state();
        assert_eq!(m.mode, Mode::List);
    }

    #[test]
    fn saving_under_a_taken_name_asks_first() {
        let p = vec!["Voice".to_string()];
        let mut m = PresetMenu::default();
        assert!(m.update(PresetMsg::StartSave, &ctx(&p, true)).focus);
        m.update(PresetMsg::Input(" Guitar ".into()), &ctx(&p, true));
        let out = m.update(PresetMsg::Submit, &ctx(&p, true));
        assert_eq!(out.command, Some(EngineCommand::SaveFxPreset { strip: 3, name: "Guitar".into() }));
        m.on_state();
        m.update(PresetMsg::StartSave, &ctx(&p, true));
        m.update(PresetMsg::Input("Voice".into()), &ctx(&p, true));
        assert!(m.update(PresetMsg::Submit, &ctx(&p, true)).command.is_none());
        assert_eq!(m.mode, Mode::ConfirmOverwrite("Voice".into()));
        assert_eq!(m.update(PresetMsg::Confirm, &ctx(&p, true)).command, Some(EngineCommand::SaveFxPreset { strip: 3, name: "Voice".into() }));
    }

    #[test]
    fn rename_and_delete() {
        let p = vec!["Voice".to_string()];
        let mut m = PresetMenu::default();
        m.update(PresetMsg::StartRename("Voice".into()), &ctx(&p, true));
        assert!(m.update(PresetMsg::Submit, &ctx(&p, true)).command.is_none(), "same name");
        assert_eq!(m.mode, Mode::List);
        m.update(PresetMsg::StartRename("Voice".into()), &ctx(&p, true));
        m.update(PresetMsg::Input("Speech".into()), &ctx(&p, true));
        let out = m.update(PresetMsg::Submit, &ctx(&p, true));
        assert_eq!(out.command, Some(EngineCommand::RenameFxPreset { from: "Voice".into(), to: "Speech".into() }));
        m.on_error("taken".into());
        assert!(matches!(m.mode, Mode::Name { .. }) && m.error.is_some(), "input stays after an error");
        m.update(PresetMsg::Cancel, &ctx(&p, true));
        m.update(PresetMsg::AskDelete("Voice".into()), &ctx(&p, true));
        assert_eq!(m.update(PresetMsg::Confirm, &ctx(&p, true)).command, Some(EngineCommand::DeleteFxPreset { name: "Voice".into() }));
    }

    #[test]
    fn the_switcher_toggle_sends_at_once_and_keeps_a_running_input() {
        let p = vec!["Voice".to_string()];
        let mut m = PresetMenu::default();
        m.update(PresetMsg::StartRename("Voice".into()), &ctx(&p, true));
        let out = m.update(PresetMsg::Switcher("Voice".into(), false), &ctx(&p, true));
        assert_eq!(out.command, Some(EngineCommand::SetFxPresetInSwitcher { name: "Voice".into(), shown: false }));
        m.on_state();
        assert!(matches!(m.mode, Mode::Name { .. }), "the rename stays open");
    }
}
