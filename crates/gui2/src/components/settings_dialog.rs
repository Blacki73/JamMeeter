//! Einstellungsdialog (⚙): Titelzeile, links die Seiten als Tabs, rechts die
//! gewählte Seite in einem eigenen Scrollbereich. Die Seiten selbst
//! (`audio_settings`, `network_settings`) zeichnen nur ihren Inhalt.

use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Border, Element, Length, Padding, Theme};

/// Breite des ganzen Dialogs und der Tab-Leiste (px).
pub const WIDTH: f32 = 780.0;
const SIDEBAR_WIDTH: f32 = 170.0;
/// Höchste Dialoghöhe; kleiner, wenn das Fenster es verlangt.
pub const MAX_HEIGHT: f32 = 600.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Audio,
    Network,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 2] = [SettingsTab::Audio, SettingsTab::Network];

    pub fn label(self) -> &'static str {
        match self {
            SettingsTab::Audio => "Audio",
            SettingsTab::Network => "Network (VBAN)",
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
        text("SETTINGS").size(12).color(palette::TEXT_2),
        Space::new().width(Length::Fill),
        button(text("X").size(11))
            .padding(Padding::from([4, 8]))
            .style(close_button)
            .on_press(on(DialogMsg::Close)),
    ]
    .align_y(Alignment::Center)
    .padding(Padding::from([8, 12]));

    let mut tabs = column![].spacing(2).padding(Padding::from([10, 8])).width(Length::Fixed(SIDEBAR_WIDTH));
    for t in SettingsTab::ALL {
        let active = t == tab;
        let mut label = row![text(t.label()).size(12)].spacing(6).align_y(Alignment::Center);
        if t == SettingsTab::Network {
            if badges.network_error {
                label = label.push(text("●").size(9).color(palette::ERROR));
            }
            label = label.push(Space::new().width(Length::Fill));
            if badges.network_on {
                label = label.push(text("ON").size(9).color(palette::ACCENT));
            }
        }
        tabs = tabs.push(
            button(label)
                .width(Length::Fill)
                .padding(Padding::from([7, 10]))
                .style(tab_button(active))
                .on_press(on(DialogMsg::Tab(t))),
        );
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

    let dialog = container(column![
        title,
        container(Space::new().width(Length::Fill).height(1)).style(divider_style),
        body,
    ])
    .width(Length::Fixed(WIDTH))
    .height(Length::Fill)
    .max_height(MAX_HEIGHT)
    .style(panel_style);
    container(dialog).padding(20).height(Length::Fill).align_y(Alignment::Center).into()
}

/// Farben wie in den übrigen Panels.
mod palette {
    use iced::Color;

    pub const BG_1: Color = Color { r: 0x12 as f32 / 255.0, g: 0x13 as f32 / 255.0, b: 0x17 as f32 / 255.0, a: 1.0 };
    pub const BG_2: Color = Color { r: 0x17 as f32 / 255.0, g: 0x18 as f32 / 255.0, b: 0x1D as f32 / 255.0, a: 1.0 };
    pub const BG_3: Color = Color { r: 0x1E as f32 / 255.0, g: 0x20 as f32 / 255.0, b: 0x26 as f32 / 255.0, a: 1.0 };
    pub const BG_4: Color = Color { r: 0x26 as f32 / 255.0, g: 0x29 as f32 / 255.0, b: 0x32 as f32 / 255.0, a: 1.0 };
    pub const BORDER_1: Color = Color { r: 0x34 as f32 / 255.0, g: 0x37 as f32 / 255.0, b: 0x3F as f32 / 255.0, a: 1.0 };
    pub const TEXT_1: Color = Color { r: 0xE8 as f32 / 255.0, g: 0xEA as f32 / 255.0, b: 0xED as f32 / 255.0, a: 1.0 };
    pub const TEXT_2: Color = Color { r: 0x9B as f32 / 255.0, g: 0xA1 as f32 / 255.0, b: 0xAB as f32 / 255.0, a: 1.0 };
    pub const ACCENT: Color = Color { r: 0xFF as f32 / 255.0, g: 0xB0 as f32 / 255.0, b: 0x20 as f32 / 255.0, a: 1.0 };
    pub const ERROR: Color = Color { r: 0xFF as f32 / 255.0, g: 0x5C as f32 / 255.0, b: 0x5C as f32 / 255.0, a: 1.0 };
}

fn panel_style(_t: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(palette::BG_2)),
        border: Border { color: palette::BORDER_1, width: 1.0, radius: 6.0.into() },
        text_color: Some(palette::TEXT_1),
        ..container::Style::default()
    }
}

fn sidebar_style(_t: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(palette::BG_1)),
        border: Border { radius: iced::border::Radius::default().bottom_left(6.0), ..Border::default() },
        ..container::Style::default()
    }
}

fn divider_style(_t: &Theme) -> container::Style {
    container::Style { background: Some(iced::Background::Color(palette::BORDER_1)), ..container::Style::default() }
}

/// Tab: aktiv mit hellerem Grund, Text und Rand in Amber.
fn tab_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_t: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(iced::Background::Color(if active {
                palette::BG_4
            } else if hovered {
                palette::BG_3
            } else {
                palette::BG_1
            })),
            text_color: if active { palette::ACCENT } else { palette::TEXT_2 },
            border: Border {
                color: if active { palette::ACCENT } else { iced::Color::TRANSPARENT },
                width: 1.0,
                radius: 3.0.into(),
            },
            ..button::Style::default()
        }
    }
}

fn close_button(_t: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered);
    button::Style {
        background: Some(iced::Background::Color(if hovered { palette::BG_4 } else { palette::BG_3 })),
        text_color: palette::TEXT_2,
        border: Border { color: palette::BORDER_1, width: 1.0, radius: 2.0.into() },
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
