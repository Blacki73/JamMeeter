//! Einstellungsdialog (⚙): Titelzeile, links die Seiten als Tabs, rechts die
//! gewählte Seite in einem eigenen Scrollbereich. Die Seiten selbst
//! (`audio_settings`, `network_settings`) zeichnen nur ihren Inhalt.

use crate::theme::t;
use iced::widget::{button, column, container, row, scrollable, Space};
use iced::{Alignment, Border, Element, Length, Padding, Theme};
use crate::theme::{label, text};
use lm_i18n::tr;

/// Breite des ganzen Dialogs und der Tab-Leiste (px).
pub const WIDTH: f32 = 780.0;
const SIDEBAR_WIDTH: f32 = 170.0;
/// Höchste Dialoghöhe; kleiner, wenn das Fenster es verlangt.
pub const MAX_HEIGHT: f32 = 600.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Audio,
    /// Oberfläche: Infobereich (Tray), Fensterliste, Schließen.
    Ui,
    Network,
    /// MIDI-Steuerung (docs/PlanMidiLearn.md).
    Midi,
    /// Plugin-Formate (docs/PlanClapPlugins.md).
    Plugins,
    Themes,
    About,
    Licenses,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 8] = [
        SettingsTab::Audio,
        SettingsTab::Ui,
        SettingsTab::Network,
        SettingsTab::Midi,
        SettingsTab::Plugins,
        SettingsTab::Themes,
        SettingsTab::About,
        SettingsTab::Licenses,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsTab::Audio => "Audio",
            SettingsTab::Ui => tr!("User interface"),
            SettingsTab::Network => tr!("Network (VBAN)"),
            SettingsTab::Midi => "MIDI",
            SettingsTab::Plugins => "Plugins",
            SettingsTab::Themes => tr!("Themes"),
            SettingsTab::About => tr!("About"),
            SettingsTab::Licenses => tr!("Licenses"),
        }
    }
}

#[derive(Debug, Clone)]
pub enum DialogMsg {
    Tab(SettingsTab),
    Close,
}

/// Was die Tab-Leiste über die Seiten wissen muss.
pub struct Badges {
    /// Netzwerk-Audio ist eingeschaltet („ON“ hinter dem Tab).
    pub network_on: bool,
    /// Eine Meldung der Netzwerkseite steht offen (roter Punkt).
    pub network_error: bool,
    /// Eine MIDI-Meldung steht offen (roter Punkt).
    pub midi_error: bool,
}

/// Der Dialog um `page` herum: so hoch wie das Fenster erlaubt (20 px Rand),
/// höchstens `MAX_HEIGHT`; die Seite scrollt.
pub fn view<'a, M: Clone + 'a>(
    tab: SettingsTab,
    badges: Badges,
    page: Element<'a, M>,
    on: impl Fn(DialogMsg) -> M + 'a,
) -> Element<'a, M> {
    let title = row![
        crate::theme::style::title(tr!("SETTINGS"), Some(t().panel_text_2)),
        Space::new().width(Length::Fill),
        button(label("X").size(11))
            .padding(Padding::from([4, 8]))
            .style(crate::theme::style::filled(close_button))
            .on_press(on(DialogMsg::Close)),
    ]
    .align_y(Alignment::Center)
    .padding(Padding::from([8, 12]));

    // Farbblöcke (`TabStyle::Blocks`): bündig über die Breite, 3 px Fuge,
    // dunkle fette Schrift; sonst die Liste wie bisher.
    let blocks = crate::theme::s().tabs == crate::theme::TabStyle::Blocks;
    let mut tabs = if blocks {
        column![].spacing(3).padding(Padding { top: 10.0, right: 0.0, bottom: 10.0, left: 0.0 })
    } else {
        column![].spacing(2).padding(Padding::from([10, 8]))
    }
    .width(Length::Fixed(SIDEBAR_WIDTH));
    for page in SettingsTab::ALL {
        let active = page == tab;
        let caption = if blocks {
            text(page.label()).size(14).font(iced::Font { weight: iced::font::Weight::Bold, ..crate::theme::font_or_default() })
        } else {
            text(page.label()).size(12)
        };
        let mut label = row![caption].spacing(6).align_y(Alignment::Center);
        if page == SettingsTab::Midi && badges.midi_error {
            label = label.push(crate::theme::label("●").size(9).color(t().error));
        }
        if page == SettingsTab::Network {
            if badges.network_error {
                label = label.push(crate::theme::label("●").size(9).color(t().error));
            }
            label = label.push(Space::new().width(Length::Fill));
            if badges.network_on {
                // Auf dem Farbblock dunkel wie die Beschriftung.
                let on_color = if blocks { t().text_on_color } else { t().accent };
                label = label.push(crate::theme::label("ON").size(9).color(on_color));
            }
        }
        let tab_button = if blocks {
            button(label).padding(Padding::from([11, 14])).style(tab_block(active))
        } else {
            button(label).padding(Padding::from([7, 10])).style(tab_button(active))
        };
        tabs = tabs.push(tab_button.width(Length::Fill).on_press(on(DialogMsg::Tab(page))));
    }

    let content = scrollable(container(page).padding(Padding { top: 14.0, right: 18.0, bottom: 16.0, left: 18.0 }))
        .spacing(4)
        .height(Length::Fill)
        .width(Length::Fill);

    let body = row![
        container(tabs).height(Length::Fill).style(sidebar_style),
        container(Space::new().width(1).height(Length::Fill)).style(divider_style),
        content,
    ]
    .height(Length::Fill);

    let dialog = container(crate::components::elbow::dialog(column![
        title,
        container(Space::new().width(Length::Fill).height(1)).style(divider_style),
        body,
    ]))
    .width(Length::Fixed(WIDTH))
    .height(Length::Fill)
    .max_height(MAX_HEIGHT)
    .style(panel_style);
    container(dialog).padding(20).height(Length::Fill).align_y(Alignment::Center).into()
}


fn panel_style(_t: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(t().panel_bg)),
        border: Border { color: t().panel_border, width: crate::theme::s().border, radius: crate::theme::s().radius_dialog.into() },
        text_color: Some(t().panel_text_1),
        ..container::Style::default()
    }
}

fn sidebar_style(_t: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(t().panel_side)),
        border: Border { radius: iced::border::Radius::default().bottom_left(crate::theme::s().radius_dialog), ..Border::default() },
        ..container::Style::default()
    }
}

fn divider_style(_t: &Theme) -> container::Style {
    container::Style { background: Some(iced::Background::Color(t().panel_border)), ..container::Style::default() }
}

/// Tab: aktiv mit hellerem Grund, Text und Rand in Amber.
fn tab_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(iced::Background::Color(if active {
                t().panel_hover
            } else if hovered {
                t().panel_surface
            } else {
                t().panel_side
            })),
            text_color: if active { t().accent_text } else { t().panel_text_2 },
            border: Border {
                color: if active { t().accent } else { iced::Color::TRANSPARENT },
                width: crate::theme::s().border,
                radius: crate::theme::s().radius_mid.into(),
            },
            ..button::Style::default()
        }
    }
}

/// Reiter als Farbblock: `tab_block`, gewählt `tab_block_active`, unter der
/// Maus aufgehellt; Text `text_on_color`, ohne Rand und Rundung.
fn tab_block(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t: &Theme, status: button::Status| {
        let base = if active { t().tab_block_active } else { t().tab_block };
        let color = if matches!(status, button::Status::Hovered) && !active {
            crate::theme::mix(base, t().ink, 0.15)
        } else {
            base
        };
        button::Style {
            background: Some(iced::Background::Color(color)),
            text_color: t().text_on_color,
            border: Border::default(),
            ..button::Style::default()
        }
    }
}

fn close_button(_t: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered);
    button::Style {
        background: Some(iced::Background::Color(if hovered { t().panel_hover } else { t().panel_surface })),
        text_color: t().panel_text_2,
        border: Border { color: t().panel_border, width: crate::theme::s().border, radius: crate::theme::s().radius_small.into() },
        ..button::Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_is_the_first_tab() {
        assert_eq!(SettingsTab::default(), SettingsTab::Audio);
        assert_eq!(SettingsTab::ALL[0], SettingsTab::Audio);
        assert!(SettingsTab::ALL.iter().all(|t| !t.label().is_empty()));
    }
}
