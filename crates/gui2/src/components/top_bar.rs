
use crate::theme::t;
use iced::widget::{button, container, mouse_area, row, space, stack};
use iced::{Background, Border, Element, Length, Padding, Theme};

use crate::components::window_controls::{
    self,
    WindowControlMessage,
};
use crate::theme::{label, text};

/// Zustand, den die TopBar zum Rendern benötigt.
#[derive(Debug, Clone)]
pub struct TopBarState {
    pub profile_name: String,
    pub take_default_output: bool,
    pub autostart: bool,
    /// Fensterbreite folgt automatisch dem Inhalt.
    pub auto_width: bool,
    /// Kompaktansicht an.
    pub compact: bool,
}

impl Default for TopBarState {
    fn default() -> Self {
        Self {
            profile_name: "Default".to_owned(),
            take_default_output: false,
            autostart: false,
            auto_width: true,
            compact: false,
        }
    }
}

/// Aktionen, die von der TopBar an die Anwendung weitergereicht werden.
#[derive(Debug, Clone)]
pub enum TopBarMessage {
    ProfilePressed,
    ToggleDefaultOutput,
    ToggleAutostart,
    OpenSettings,
    /// Fensterbreite automatisch an alle Kanäle anpassen an/aus.
    ToggleAutoWidth,
    /// Kompaktansicht an/aus.
    ToggleCompact,
    /// Klick auf freie Fläche der Leiste: Fenster anwühlen (drag).
    DragStarted,
    Window(WindowControlMessage),
}


/// Erstellt die TopBar.
///
/// Die Komponente verwaltet keinen eigenen Anwendungszustand.
/// Alle Aktionen werden über `TopBarMessage` an den Aufrufer gemeldet.
pub fn view<'a>(
    state: &'a TopBarState,
) -> Element<'a, TopBarMessage> {
    // Wortmarke links
    let wordmark = row![
        container(space().width(8).height(8))
            .style(|_theme: &Theme| {
                container::Style {
                    background: Some(Background::Color(t().control)),
                    border: Border {
                        radius: 1.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }
            }),
        label("LINUXMEETER")
            .size(11)
            .color(t().text_2),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    // Profil-Button
    let profile = button(
        row![
            text(state.profile_name.as_str()).size(12).height(Length::Fill).center(),
            label("⌄")
                .size(12)
                .height(Length::Fill)
                .center()
                .color_maybe(crate::theme::style::label_color(t().text_3)),
        ]
        .spacing(6)
        .height(Length::Fill)
        .align_y(iced::Alignment::Center),
    )
    .height(24)
    .padding(Padding::from([0, 8]))
    .style(crate::theme::style::filled(chip_style))
    .on_press(TopBarMessage::ProfilePressed);

    // Default-Output-Schalter
    let default_output = toggle_button(
        "DEFAULT OUT",
        state.take_default_output,
        TopBarMessage::ToggleDefaultOutput,
    );

    // Autostart-Schalter
    let autostart = toggle_button(
        "AUTOSTART",
        state.autostart,
        TopBarMessage::ToggleAutostart,
    );

    let center_controls = row![
        profile,
        default_output,
        autostart,
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);

    // Einstellungen
    let settings = button(label("⚙").size(16).width(Length::Fill).height(Length::Fill).center())
        .width(28)
        .height(24)
        .padding(0)
        .style(icon_button_style)
        .on_press(TopBarMessage::OpenSettings);

    // Kompaktansicht (an = Akzentfarbe)
    let compact = iced::widget::tooltip(
        button(
            label("↕")
                .size(15)
                .width(Length::Fill)
                .height(Length::Fill)
                .center()
                .color(if state.compact { t().control } else { t().text_3 }),
        )
        .width(28)
        .height(24)
        .padding(0)
        .style(icon_button_style)
        .on_press(TopBarMessage::ToggleCompact),
        container(
            text(if state.compact {
                "Kompaktansicht: nur Fader und Pegel (an)"
            } else {
                "Kompaktansicht: nur Fader und Pegel (aus)"
            })
            .size(10)
            .color(t().text_1),
        )
        .padding(6)
        .style(|_t: &Theme| container::Style {
            background: Some(Background::Color(t().surface)),
            border: Border { color: t().border, width: crate::theme::s().border, radius: crate::theme::s().radius_mid.into() },
            ..container::Style::default()
        }),
        iced::widget::tooltip::Position::Bottom,
    );

    // Breite automatisch anpassen (an = Akzentfarbe)
    let auto_width = iced::widget::tooltip(
        button(
            label("↔")
                .size(15)
                .width(Length::Fill)
                .height(Length::Fill)
                .center()
                .color(if state.auto_width { t().control } else { t().text_3 }),
        )
        .width(28)
        .height(24)
        .padding(0)
        .style(icon_button_style)
        .on_press(TopBarMessage::ToggleAutoWidth),
        container(
            text(if state.auto_width {
                "Breite passt sich automatisch an alle Kanäle an (an)"
            } else {
                "Breite bleibt, wie sie gezogen wurde (automatisch: aus)"
            })
            .size(10)
            .color(t().text_1),
        )
        .padding(6)
        .style(|_t: &Theme| container::Style {
            background: Some(Background::Color(t().surface)),
            border: Border { color: t().border, width: crate::theme::s().border, radius: crate::theme::s().radius_mid.into() },
            ..container::Style::default()
        }),
        iced::widget::tooltip::Position::Bottom,
    );

    // Eigenständige Fenstersteuerung
    let window_controls = window_controls::view()
        .map(TopBarMessage::Window);

    // Gesamtes Layout
    let content = row![
        wordmark,
        space().width(Length::Fill),
        center_controls,
        space().width(Length::Fill),
        compact,
        auto_width,
        settings,
        window_controls,
    ]
    .spacing(12)
    .padding(Padding {
        top: 0.0,
        right: 8.0,
        bottom: 0.0,
        left: 12.0,
    })
    .height(36)
    .align_y(iced::Alignment::Center);

    // Maus-Fänger unter den Controls: freie Flächen der Leiste ziehen das Fenster.
    let drag_layer = mouse_area(space().width(Length::Fill).height(Length::Fill))
        .on_press(TopBarMessage::DragStarted);

    container(stack![drag_layer, content])
        .width(Length::Fill)
        .height(36)
        .style(|_theme: &Theme| {
            container::Style {
                background: Some(Background::Color(t().rack_bg)),
                border: Border {
                    color: t().border,
                    width: 0.0,
                    radius: 0.0.into(),
                },
                ..container::Style::default()
            }
        })
        .into()
}

/// Einheitlicher Stil für die beiden Toggle-Buttons.
fn toggle_button(
    label: &'static str,
    active: bool,
    message: TopBarMessage,
) -> Element<'static, TopBarMessage> {
    button(
        text(label)
            .size(10)
            .height(Length::Fill)
            .center()
            .color_maybe(crate::theme::style::label_color(if active {
                t().control
            } else {
                t().text_3
            })),
    )
    .height(24)
    .padding(Padding::from([0, 8]))
    .style(crate::theme::style::filled(move |_theme: &Theme, status| {
        let hovered = matches!(status, button::Status::Hovered);

        button::Style {
            background: Some(Background::Color(
                if active {
                    t().control_glow
                } else if hovered {
                    t().surface_hover
                } else {
                    t().surface
                },
            )),
            text_color: if active {
                t().control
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
            ..button::Style::default()
        }
    }))
    .on_press(message)
    .into()
}

/// Profil-Button mit Hintergrund und Rahmen.
fn chip_style(
    _theme: &Theme,
    status: button::Status,
) -> button::Style {
    button::Style {
        background: Some(Background::Color(
            if matches!(status, button::Status::Hovered) {
                t().surface_hover
            } else {
                t().surface
            },
        )),
        text_color: t().text_1,
        border: Border {
            color: t().border,
            width: crate::theme::s().border,
            radius: crate::theme::s().radius_small.into(),
        },
        ..button::Style::default()
    }
}

/// Stil für den Einstellungs-Button.
fn icon_button_style(
    _theme: &Theme,
    status: button::Status,
) -> button::Style {
    button::Style {
        background: if matches!(status, button::Status::Hovered) {
            Some(Background::Color(t().surface_hover))
        } else {
            None
        },
        text_color: t().text_2,
        border: Border {
            radius: crate::theme::s().radius_small.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}
