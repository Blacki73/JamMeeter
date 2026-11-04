
use iced::widget::{button, row, text};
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
    let mute_button = button(text("M").size(10))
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

    let mut controls = row![mute_button]
        .spacing(4)
        .width(Length::Fill);

    if show_solo {
        let solo_button = button(text("S").size(10))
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

        controls = controls.push(solo_button);
    }

    controls.into()
}

/// Native equivalent of MuteSoloButtons.svelte.
///
/// The component does not own the mute/solo state.
/// State changes are reported through callbacks, matching
/// the original Svelte component's controlled-prop behavior.
#[derive(Debug, Clone)]
pub struct MuteSoloButtons<Message> {
    mute: bool,
    solo: bool,
    show_solo: bool,

    onmute: Message,
    onsolo: Option<Message>,
}

impl<Message: Clone> MuteSoloButtons<Message> {
    pub fn new(
        mute: bool,
        onmute: Message,
    ) -> Self {
        Self {
            mute,
            solo: false,
            show_solo: false,
            onmute,
            onsolo: None,
        }
    }

    /// Enables the optional solo button.
    pub fn solo(
        mut self,
        solo: bool,
        onsolo: Message,
    ) -> Self {
        self.solo = solo;
        self.show_solo = true;
        self.onsolo = Some(onsolo);
        self
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mute_button = button(
            text("M")
                .size(10)
        )
        .width(Length::Fill)
        .height(22)
        .style(move |theme, status| {
            let _ = (theme, status);

            if self.mute {
                button::Style {
                    background: Some(iced::Background::Color(
                        iced::Color::from_rgb8(0xb8, 0x42, 0x48),
                    )),
                    text_color: iced::Color::from_rgb8(0x1a, 0x05, 0x06),
                    border: iced::Border {
                        color: iced::Color::from_rgb8(0xb8, 0x42, 0x48),
                        width: 1.0,
                        radius: 2.0.into(),
                    },
                    ..Default::default()
                }
            } else {
                button::Style {
                    background: Some(iced::Background::Color(
                        iced::Color::from_rgb8(0x30, 0x30, 0x35),
                    )),
                    text_color: iced::Color::from_rgb8(0x9a, 0x9a, 0xa3),
                    border: iced::Border {
                        color: iced::Color::from_rgb8(0x44, 0x44, 0x4c),
                        width: 1.0,
                        radius: 2.0.into(),
                    },
                    ..Default::default()
                }
            }
        })
        .on_press(self.onmute.clone());

        let mut controls = row![mute_button]
            .spacing(4)
            .width(Length::Fill);

        if self.show_solo {
            if let Some(onsolo) = &self.onsolo {
                let solo_message = onsolo.clone();
                let solo_active = self.solo;

                let solo_button = button(
                    text("S")
                        .size(10)
                )
                .width(Length::Fill)
                .height(22)
                .style(move |theme, status| {
                    let _ = (theme, status);

                    if solo_active {
                        button::Style {
                            background: Some(iced::Background::Color(
                                iced::Color::from_rgb8(0xd6, 0xa0, 0x36),
                            )),
                            text_color: iced::Color::from_rgb8(0x1a, 0x10, 0x02),
                            border: iced::Border {
                                color: iced::Color::from_rgb8(0xd6, 0xa0, 0x36),
                                width: 1.0,
                                radius: 2.0.into(),
                            },
                            ..Default::default()
                        }
                    } else {
                        button::Style {
                            background: Some(iced::Background::Color(
                                iced::Color::from_rgb8(0x30, 0x30, 0x35),
                            )),
                            text_color: iced::Color::from_rgb8(0x9a, 0x9a, 0xa3),
                            border: iced::Border {
                                color: iced::Color::from_rgb8(0x44, 0x44, 0x4c),
                                width: 1.0,
                                radius: 2.0.into(),
                            },
                            ..Default::default()
                        }
                    }
                })
                .on_press(solo_message);

                controls = controls.push(solo_button);
            }
        }

        controls.into()
    }
}
