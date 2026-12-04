
use iced::widget::{button, column, row, text};
use iced::{Element, Length};

/// Nachrichten des frei nutzbaren `view`-Helpers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteSoloMessage {
    MuteToggled,
    SoloToggled,
}

/// Freie Ansicht für die App: `view(mute, solo, show_solo)`
/// baut die Knopfreihe und sendet `MuteSoloMessage`.
pub fn view(
    mute: bool,
    solo: bool,
    show_solo: bool,
) -> Element<'static, MuteSoloMessage> {
    build(mute, solo, show_solo, false)
}

/// Senkrechte Variante (M über S) für die Spalte rechts neben dem Fader
/// im Input-Strip (BUG-004).
pub fn view_column(
    mute: bool,
    solo: bool,
    show_solo: bool,
) -> Element<'static, MuteSoloMessage> {
    build(mute, solo, show_solo, true)
}

fn build(
    mute: bool,
    solo: bool,
    show_solo: bool,
    vertical: bool,
) -> Element<'static, MuteSoloMessage> {
    let mute_button = button(text("M").size(10).width(Length::Fill).height(Length::Fill).center())
        .width(Length::Fill)
        .height(22)
        .padding(0)
        .style(move |_theme: &iced::Theme, _status| {
            if mute {
                iced::widget::button::Style {
                    background: Some(iced::Background::Color(
                        iced::Color::from_rgb8(0xb8, 0x42, 0x48),
                    )),
                    text_color: iced::Color::from_rgb8(0x1a, 0x05, 0x06),
                    border: iced::Border {
                        color: iced::Color::from_rgb8(0xb8, 0x42, 0x48),
                        width: 1.0,
                        radius: 2.0.into(),
                    },
                    ..iced::widget::button::Style::default()
                }
            } else {
                iced::widget::button::Style {
                    background: Some(iced::Background::Color(
                        iced::Color::from_rgb8(0x30, 0x30, 0x35),
                    )),
                    text_color: iced::Color::from_rgb8(0x9a, 0x9a, 0xa3),
                    border: iced::Border {
                        color: iced::Color::from_rgb8(0x44, 0x44, 0x4c),
                        width: 1.0,
                        radius: 2.0.into(),
                    },
                    ..iced::widget::button::Style::default()
                }
            }
        })
        .on_press(MuteSoloMessage::MuteToggled);

    let mut buttons: Vec<Element<'static, MuteSoloMessage>> = vec![mute_button.into()];

    if show_solo {
        let solo_button = button(text("S").size(10).width(Length::Fill).height(Length::Fill).center())
            .width(Length::Fill)
            .height(22)
            .padding(0)
            .style(move |_theme: &iced::Theme, _status| {
                if solo {
                    iced::widget::button::Style {
                        background: Some(iced::Background::Color(
                            iced::Color::from_rgb8(0xd6, 0xa0, 0x36),
                        )),
                        text_color: iced::Color::from_rgb8(0x1a, 0x10, 0x02),
                        border: iced::Border {
                            color: iced::Color::from_rgb8(0xd6, 0xa0, 0x36),
                            width: 1.0,
                            radius: 2.0.into(),
                        },
                        ..iced::widget::button::Style::default()
                    }
                } else {
                    iced::widget::button::Style {
                        background: Some(iced::Background::Color(
                            iced::Color::from_rgb8(0x30, 0x30, 0x35),
                        )),
                        text_color: iced::Color::from_rgb8(0x9a, 0x9a, 0xa3),
                        border: iced::Border {
                            color: iced::Color::from_rgb8(0x44, 0x44, 0x4c),
                            width: 1.0,
                            radius: 2.0.into(),
                        },
                        ..iced::widget::button::Style::default()
                    }
                }
            })
            .on_press(MuteSoloMessage::SoloToggled);

        buttons.push(solo_button.into());
    }

    if vertical {
        column(buttons).spacing(4).width(Length::Fill).into()
    } else {
        row(buttons).spacing(4).width(Length::Fill).into()
    }
}
