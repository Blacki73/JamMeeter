
use iced::widget::{button, row};
use iced::{Element, Length};
use crate::theme::buttons::{self as look, Group};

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
    let mut buttons: Vec<Element<'static, MuteSoloMessage>> = vec![look::place(Group::Control, mute_button(mute))];
    if show_solo {
        buttons.push(look::place(Group::Control, solo_button(solo)));
    }
    row(buttons).spacing(look::spacing(Group::Control, SPACING)).width(Length::Fill).into()
}

/// Der M-Knopf allein (Knopfspalte des Input-Strips).
pub fn mute_button(mute: bool) -> Element<'static, MuteSoloMessage> {
    button(look::face(Group::Control, mute, "M", |t| look::caption(t).size(look::font_size(Group::Control, 10.0)).into()))
        .width(Length::Fill)
        .height(look::length(Group::Control, BUTTON_HEIGHT))
        .padding(0)
        .style(look::style(Group::Control, mute, crate::theme::style::filled(move |_theme: &iced::Theme, _status| {
            if mute {
                iced::widget::button::Style {
                    background: Some(iced::Background::Color(
                        crate::theme::t().mute,
                    )),
                    text_color: crate::theme::t().mute_text,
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
        })))
        .on_press(MuteSoloMessage::MuteToggled)
        .into()
}

/// Der S-Knopf allein.
pub fn solo_button(solo: bool) -> Element<'static, MuteSoloMessage> {
        button(look::face(Group::Control, solo, "S", |t| look::caption(t).size(look::font_size(Group::Control, 10.0)).into()))
            .width(Length::Fill)
            .height(look::length(Group::Control, BUTTON_HEIGHT))
            .padding(0)
            .style(look::style(Group::Control, solo, crate::theme::style::filled(move |_theme: &iced::Theme, _status| {
                if solo {
                    iced::widget::button::Style {
                        background: Some(iced::Background::Color(
                            crate::theme::t().solo,
                        )),
                        text_color: crate::theme::t().solo_text,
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
            })))
            .on_press(MuteSoloMessage::SoloToggled)
            .into()
}
