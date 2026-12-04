//! Profil-Menü unter dem Profil-Knopf der Titelleiste: Profile umschalten,
//! neu anlegen (Grundkonfiguration), kopieren, umbenennen, löschen.
//!
//! Der Zustand des Menüs (Eingabe, Rückfrage, Fehler) liegt hier; die Liste
//! der Profile und das aktive kommen aus dem Engine-State. `update` ist rein
//! und gibt den Engine-Befehl zurück, den die App sendet.

use iced::widget::{button, column, container, row, space, text, text_input};
use iced::{Alignment, Background, Border, Element, Length, Padding, Theme};

use lm_protocol::EngineCommand;

mod palette {
    use iced::Color;

    pub const BG_2: Color = Color { r: 0x17 as f32 / 255.0, g: 0x18 as f32 / 255.0, b: 0x1D as f32 / 255.0, a: 1.0 };
    pub const BG_3: Color = Color { r: 0x1E as f32 / 255.0, g: 0x20 as f32 / 255.0, b: 0x26 as f32 / 255.0, a: 1.0 };
    pub const BG_4: Color = Color { r: 0x26 as f32 / 255.0, g: 0x29 as f32 / 255.0, b: 0x32 as f32 / 255.0, a: 1.0 };
    pub const BORDER_1: Color = Color { r: 0x34 as f32 / 255.0, g: 0x37 as f32 / 255.0, b: 0x3F as f32 / 255.0, a: 1.0 };
    pub const TEXT_1: Color = Color { r: 0xE8 as f32 / 255.0, g: 0xEA as f32 / 255.0, b: 0xED as f32 / 255.0, a: 1.0 };
    pub const TEXT_2: Color = Color { r: 0x9B as f32 / 255.0, g: 0xA1 as f32 / 255.0, b: 0xAB as f32 / 255.0, a: 1.0 };
    pub const TEXT_3: Color = Color { r: 0x5C as f32 / 255.0, g: 0x61 as f32 / 255.0, b: 0x6B as f32 / 255.0, a: 1.0 };
    pub const ACCENT: Color = Color { r: 0xFF as f32 / 255.0, g: 0xB0 as f32 / 255.0, b: 0x20 as f32 / 255.0, a: 1.0 };
    pub const ACCENT_GLOW: Color = Color { r: 0xFF as f32 / 255.0, g: 0xB0 as f32 / 255.0, b: 0x20 as f32 / 255.0, a: 0.14 };
    pub const WARN: Color = Color { r: 0xFF as f32 / 255.0, g: 0x6B as f32 / 255.0, b: 0x5B as f32 / 255.0, a: 1.0 };
}

/// Namensfeld (bekommt beim Öffnen den Fokus).
pub const NAME_ID: &str = "profile-name";

const MENU_W: f32 = 420.0;

#[derive(Debug, Clone, PartialEq)]
pub enum NameAction {
    New,
    Copy(String),
    Rename(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Mode {
    List,
    /// Namenseingabe für Neu/Kopieren/Umbenennen.
    Name { action: NameAction, text: String },
    /// Rückfrage vor dem Löschen.
    ConfirmDelete(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileMenu {
    pub mode: Mode,
    /// Letzte Fehlermeldung der Engine (Name vergeben …).
    pub error: Option<String>,
    /// Befehl gesendet, Antwort (State oder Fehler) steht aus.
    pub pending: bool,
}

impl Default for ProfileMenu {
    fn default() -> Self {
        Self { mode: Mode::List, error: None, pending: false }
    }
}

#[derive(Debug, Clone)]
pub enum ProfileMenuMsg {
    Close,
    Switch(String),
    StartNew,
    StartCopy(String),
    StartRename(String),
    AskDelete(String),
    Input(String),
    Submit,
    Cancel,
    ConfirmDelete,
}

/// Was die App nach einer Menü-Nachricht tun soll.
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub command: Option<EngineCommand>,
    pub close: bool,
    /// Namensfeld fokussieren.
    pub focus: bool,
}

impl ProfileMenu {
    pub fn update(&mut self, msg: ProfileMenuMsg, active: &str) -> Outcome {
        let mut out = Outcome::default();
        match msg {
            ProfileMenuMsg::Close => out.close = true,
            ProfileMenuMsg::Switch(name) => {
                out.close = true;
                if name != active {
                    out.command = Some(EngineCommand::SwitchProfile { name });
                }
            }
            ProfileMenuMsg::StartNew => self.ask_name(NameAction::New, "Neues Profil".into(), &mut out),
            ProfileMenuMsg::StartCopy(from) => {
                let text = format!("{from} Kopie");
                self.ask_name(NameAction::Copy(from), text, &mut out);
            }
            ProfileMenuMsg::StartRename(from) => {
                let text = from.clone();
                self.ask_name(NameAction::Rename(from), text, &mut out);
            }
            ProfileMenuMsg::AskDelete(name) => {
                self.mode = Mode::ConfirmDelete(name);
                self.error = None;
            }
            ProfileMenuMsg::Input(t) => {
                if let Mode::Name { text, .. } = &mut self.mode {
                    *text = t;
                }
            }
            ProfileMenuMsg::Submit => {
                if let Mode::Name { action, text } = &self.mode {
                    let name = text.trim().to_string();
                    out.command = match action {
                        NameAction::New => Some(EngineCommand::NewProfile { name }),
                        NameAction::Copy(from) => Some(EngineCommand::CopyProfile { from: from.clone(), to: name }),
                        NameAction::Rename(from) if *from == name => {
                            self.mode = Mode::List; // unverändert: nichts zu tun
                            None
                        }
                        NameAction::Rename(from) => Some(EngineCommand::RenameProfile { from: from.clone(), to: name }),
                    };
                    self.pending = out.command.is_some();
                    self.error = None;
                }
            }
            ProfileMenuMsg::Cancel => {
                self.mode = Mode::List;
                self.error = None;
            }
            ProfileMenuMsg::ConfirmDelete => {
                if let Mode::ConfirmDelete(name) = &self.mode {
                    out.command = Some(EngineCommand::DeleteProfile { name: name.clone() });
                    self.mode = Mode::List;
                    self.pending = true;
                    self.error = None;
                }
            }
        }
        out
    }

    fn ask_name(&mut self, action: NameAction, text: String, out: &mut Outcome) {
        self.mode = Mode::Name { action, text };
        self.error = None;
        out.focus = true;
    }

    /// Neuer Engine-State: ein ausstehender Befehl ist erledigt.
    pub fn on_state(&mut self) {
        if self.pending {
            self.pending = false;
            self.mode = Mode::List;
        }
    }

    /// Die Engine hat den Befehl abgelehnt: Eingabe bleibt, Meldung erscheint.
    pub fn on_error(&mut self, message: String) {
        self.pending = false;
        self.error = Some(message);
    }
}

pub fn view<'a>(menu: &'a ProfileMenu, profiles: &'a [String], active: &'a str) -> Element<'a, ProfileMenuMsg> {
    let mut list = column![].spacing(2);
    let can_delete = profiles.len() > 1;
    for name in profiles {
        let is_active = name == active;
        let small = |label: &'static str, msg: Option<ProfileMenuMsg>| {
            let b = button(text(label).size(9).center()).padding(Padding::from([3, 6])).style(small_button);
            match msg {
                Some(m) => b.on_press(m),
                None => b,
            }
        };
        list = list.push(
            row![
                button(
                    row![
                        text(if is_active { "●" } else { "" }).size(9).color(palette::ACCENT).width(Length::Fixed(12.0)),
                        text(name.clone())
                            .size(12)
                            .color(if is_active { palette::ACCENT } else { palette::TEXT_1 })
                            .wrapping(iced::widget::text::Wrapping::None),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(Padding::from([4, 6]))
                .style(move |t: &Theme, s| row_button(t, s, is_active))
                .on_press(ProfileMenuMsg::Switch(name.clone())),
                small("KOPIEREN", Some(ProfileMenuMsg::StartCopy(name.clone()))),
                small("UMBENENNEN", Some(ProfileMenuMsg::StartRename(name.clone()))),
                small("×", can_delete.then(|| ProfileMenuMsg::AskDelete(name.clone()))),
            ]
            .spacing(3)
            .align_y(Alignment::Center),
        );
    }

    let bottom: Element<'a, ProfileMenuMsg> = match &menu.mode {
        Mode::List => button(text("+ Neues Profil (Grundkonfiguration)").size(11).center().width(Length::Fill))
            .width(Length::Fill)
            .padding(Padding::from([5, 0]))
            .style(small_button)
            .on_press(ProfileMenuMsg::StartNew)
            .into(),
        Mode::Name { action, text: value } => {
            let label = match action {
                NameAction::New => "Name des neuen Profils (Grundkonfiguration):".to_string(),
                NameAction::Copy(from) => format!("Kopie von „{from}“ – Name:"),
                NameAction::Rename(from) => format!("„{from}“ umbenennen in:"),
            };
            column![
                text(label).size(10).color(palette::TEXT_2),
                row![
                    text_input("Name", value)
                        .id(NAME_ID)
                        .on_input(ProfileMenuMsg::Input)
                        .on_submit(ProfileMenuMsg::Submit)
                        .size(12)
                        .padding(5)
                        .width(Length::Fill),
                    button(text("OK").size(10)).padding(Padding::from([5, 10])).style(small_button).on_press(ProfileMenuMsg::Submit),
                    button(text("Abbrechen").size(10)).padding(Padding::from([5, 10])).style(small_button).on_press(ProfileMenuMsg::Cancel),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            ]
            .spacing(4)
            .into()
        }
        Mode::ConfirmDelete(name) => row![
            text(format!("Profil „{name}“ löschen?")).size(11).color(palette::TEXT_1).width(Length::Fill),
            button(text("Löschen").size(10).color(palette::WARN))
                .padding(Padding::from([5, 10]))
                .style(small_button)
                .on_press(ProfileMenuMsg::ConfirmDelete),
            button(text("Abbrechen").size(10)).padding(Padding::from([5, 10])).style(small_button).on_press(ProfileMenuMsg::Cancel),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into(),
    };

    let mut body = column![
        row![
            text("PROFILE").size(9).color(palette::TEXT_3),
            space().width(Length::Fill),
            text("Profile speichern alle Mixer-Einstellungen").size(9).color(palette::TEXT_3),
        ],
        list,
        bottom,
    ]
    .spacing(8);
    if let Some(e) = &menu.error {
        body = body.push(text(e.clone()).size(10).color(palette::WARN));
    }

    container(body)
        .width(Length::Fixed(MENU_W))
        .padding(10)
        .style(|_t: &Theme| container::Style {
            background: Some(Background::Color(palette::BG_2)),
            border: Border { color: palette::BORDER_1, width: 1.0, radius: 4.0.into() },
            text_color: Some(palette::TEXT_1),
            ..container::Style::default()
        })
        .into()
}

fn row_button(_t: &Theme, status: button::Status, active: bool) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered);
    button::Style {
        background: Some(Background::Color(if active {
            palette::ACCENT_GLOW
        } else if hovered {
            palette::BG_4
        } else {
            palette::BG_3
        })),
        text_color: palette::TEXT_1,
        border: Border { radius: 2.0.into(), ..Border::default() },
        ..button::Style::default()
    }
}

fn small_button(_t: &Theme, status: button::Status) -> button::Style {
    let (bg, fg) = match status {
        button::Status::Hovered => (palette::BG_4, palette::TEXT_1),
        button::Status::Disabled => (palette::BG_3, palette::TEXT_3),
        _ => (palette::BG_3, palette::TEXT_2),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border { color: palette::BORDER_1, width: 1.0, radius: 2.0.into() },
        ..button::Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicking_another_profile_switches_and_closes() {
        let mut m = ProfileMenu::default();
        let out = m.update(ProfileMenuMsg::Switch("Abend".into()), "Default");
        assert_eq!(out.command, Some(EngineCommand::SwitchProfile { name: "Abend".into() }));
        assert!(out.close);
        let out = m.update(ProfileMenuMsg::Switch("Default".into()), "Default");
        assert!(out.command.is_none() && out.close, "the active one: just close");
    }

    #[test]
    fn new_copy_rename_ask_for_a_name_first() {
        let mut m = ProfileMenu::default();
        assert!(m.update(ProfileMenuMsg::StartCopy("Default".into()), "Default").focus);
        assert_eq!(m.mode, Mode::Name { action: NameAction::Copy("Default".into()), text: "Default Kopie".into() });
        m.update(ProfileMenuMsg::Input("  Abend ".into()), "Default");
        let out = m.update(ProfileMenuMsg::Submit, "Default");
        assert_eq!(out.command, Some(EngineCommand::CopyProfile { from: "Default".into(), to: "Abend".into() }));
        assert!(m.pending && !out.close);
        // Abgelehnt: Eingabe bleibt stehen, Meldung erscheint.
        m.on_error("Ein Profil „Abend“ gibt es schon.".into());
        assert!(matches!(m.mode, Mode::Name { .. }) && m.error.is_some() && !m.pending);
        // Erledigt: zurück zur Liste.
        m.update(ProfileMenuMsg::Submit, "Default");
        m.on_state();
        assert_eq!(m.mode, Mode::List);

        m.update(ProfileMenuMsg::StartNew, "Default");
        assert_eq!(m.update(ProfileMenuMsg::Submit, "Default").command, Some(EngineCommand::NewProfile { name: "Neues Profil".into() }));

        m.update(ProfileMenuMsg::StartRename("Default".into()), "Default");
        assert!(m.update(ProfileMenuMsg::Submit, "Default").command.is_none(), "same name: nothing to do");
        assert_eq!(m.mode, Mode::List);
    }

    #[test]
    fn delete_needs_a_confirmation() {
        let mut m = ProfileMenu::default();
        assert!(m.update(ProfileMenuMsg::AskDelete("Alt".into()), "Default").command.is_none());
        assert_eq!(m.update(ProfileMenuMsg::Cancel, "Default").command, None);
        assert_eq!(m.mode, Mode::List);
        m.update(ProfileMenuMsg::AskDelete("Alt".into()), "Default");
        let out = m.update(ProfileMenuMsg::ConfirmDelete, "Default");
        assert_eq!(out.command, Some(EngineCommand::DeleteProfile { name: "Alt".into() }));
    }
}
