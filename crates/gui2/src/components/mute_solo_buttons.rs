
use iced::widget::{button, column, row};
use iced::{Element, Length};
use crate::theme::label;

/// Höhe eines Knopfs und Abstand (auch für die Lernzonen, `midi_learn`).
pub const BUTTON_HEIGHT: f32 = 22.0;
pub const SPACING: f32 = 4.0;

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
    let mute_button = button(label("M").size(10).width(Length::Fill).height(Length::Fill).center())
        .width(Length::Fill)
        .height(BUTTON_HEIGHT)
        .padding(0)
        .style(crate::theme::style::filled(move |_theme: &iced::Theme, _status| {
            if mute {
                iced::widget::button::Style {
                    background: Some(iced::Background::Color(
                        crate::theme::t().mute,
                    )),
                    text_color: crate::theme::t().text_on_color,
                    border: iced::Border {
                        color: crate::theme::t().mute,
                        width: crate::theme::s().border,
                        radius: crate::theme::s().radius_small.into(),
                    },
                    ..iced::widget::button::Style::default()
                }
            } else {
                iced::widget::button::Style {
                    background: Some(iced::Background::Color(
                        crate::theme::t().button_bg,
                    )),
                    text_color: crate::theme::t().button_text,
                    border: iced::Border {
                        color: crate::theme::t().button_border,
                        width: crate::theme::s().border,
                        radius: crate::theme::s().radius_small.into(),
                    },
                    ..iced::widget::button::Style::default()
                }
            }
        }))
        .on_press(MuteSoloMessage::MuteToggled);

    let mut buttons: Vec<Element<'static, MuteSoloMessage>> = vec![mute_button.into()];

    if show_solo {
        let solo_button = button(label("S").size(10).width(Length::Fill).height(Length::Fill).center())
            .width(Length::Fill)
            .height(BUTTON_HEIGHT)
            .padding(0)
            .style(crate::theme::style::filled(move |_theme: &iced::Theme, _status| {
                if solo {
                    iced::widget::button::Style {
                        background: Some(iced::Background::Color(
                            crate::theme::t().solo,
                        )),
                        text_color: crate::theme::t().text_on_color,
                        border: iced::Border {
                            color: crate::theme::t().solo,
                            width: crate::theme::s().border,
                            radius: crate::theme::s().radius_small.into(),
                        },
                        ..iced::widget::button::Style::default()
                    }
                } else {
                    iced::widget::button::Style {
                        background: Some(iced::Background::Color(
                            crate::theme::t().button_bg,
                        )),
                        text_color: crate::theme::t().button_text,
                        border: iced::Border {
                            color: crate::theme::t().button_border,
                            width: crate::theme::s().border,
                            radius: crate::theme::s().radius_small.into(),
                        },
                        ..iced::widget::button::Style::default()
                    }
                }
            }))
            .on_press(MuteSoloMessage::SoloToggled);

        buttons.push(solo_button.into());
    }

    if vertical {
        column(buttons).spacing(SPACING).width(Length::Fill).into()
    } else {
        row(buttons).spacing(SPACING).width(Length::Fill).into()
    }
}
