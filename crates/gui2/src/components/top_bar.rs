use crate::theme::t;
use iced::widget::{button, column, container, mouse_area, row, space, stack};
use iced::{Background, Border, Element, Length, Padding, Theme};

use crate::components::window_controls::{self, WindowControlMessage};
use crate::theme::{label, text};
use lm_i18n::tr;

/// Höhe des Logos: wie die Knöpfe der Leiste.
const LOGO_HEIGHT: f32 = 26.0;
/// Breite des Profilknopfs (BUG-034): lange Namen passen, Pfeil rechts.
const PROFILE_WIDTH: f32 = 190.0;

/// Zustand, den die TopBar zum Rendern benötigt.
#[derive(Debug, Clone)]
pub struct TopBarState {
    pub profile_name: String,
    pub take_default_output: bool,
    /// Fensterbreite folgt automatisch dem Inhalt.
    pub auto_width: bool,
    /// Ansicht der Kanäle (normal, kompakt, ultrakompakt).
    pub density: crate::components::strip_rack::Density,
    /// MIDI-Knopf: `None` = MIDI aus (kein Knopf), sonst ob der Lernmodus läuft.
    pub midi_learn: Option<bool>,
}

impl Default for TopBarState {
    fn default() -> Self {
        Self {
            profile_name: "Default".to_owned(),
            take_default_output: false,
            auto_width: true,
            density: Default::default(),
            midi_learn: None,
        }
    }
}

/// VBAN-Anzeige in der Titelleiste (nur bei eingeschaltetem Netzwerk-Audio).
#[derive(Debug, Clone, Default)]
pub struct VbanBadge {
    /// Mindestens ein Sender oder Empfänger läuft (Symbol in Akzentfarbe).
    pub active: bool,
    /// Zeilen des Tooltips.
    pub lines: Vec<VbanLine>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VbanLine {
    /// Überschrift („SENDEN“, „EMPFANGEN“).
    Head(String),
    /// Ein Sender, Empfänger oder Stream; `on` = läuft.
    Item { text: String, on: bool },
    /// Hinweis (leer, Klick-Hinweis).
    Note(String),
}

/// Aktionen, die von der TopBar an die Anwendung weitergereicht werden.
#[derive(Debug, Clone)]
pub enum TopBarMessage {
    ProfilePressed,
    ToggleDefaultOutput,
    OpenSettings,
    /// VBAN-Symbol: Einstellungen auf der Netzwerkseite öffnen.
    OpenNetwork,
    /// Fensterbreite automatisch an alle Kanäle anpassen an/aus.
    ToggleAutoWidth,
    /// Kompaktansicht an/aus.
    ToggleCompact,
    /// MIDI-Lernmodus an/aus.
    ToggleMidiLearn,
    /// Klick auf freie Fläche der Leiste: Fenster anwühlen (drag).
    DragStarted,
    Window(WindowControlMessage),
}

/// Erstellt die TopBar.
///
/// Die Komponente verwaltet keinen eigenen Anwendungszustand.
/// Alle Aktionen werden über `TopBarMessage` an den Aufrufer gemeldet.
pub fn view<'a>(state: &'a TopBarState, vban: Option<VbanBadge>) -> Element<'a, TopBarMessage> {
    // Wortmarke links: „JAM|Meeter“ (Assets/TitlebarLogoText.svg), so hoch
    // wie die Knöpfe.
    let wordmark = crate::brand::titlebar_logo(LOGO_HEIGHT);

    // Profil-Button
    let profile = button(
        row![
            text(state.profile_name.as_str())
                .size(12)
                .height(Length::Fill)
                .width(Length::Fill)
                .align_y(iced::alignment::Vertical::Center)
                .wrapping(iced::widget::text::Wrapping::None),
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
    .width(Length::Fixed(PROFILE_WIDTH))
    .clip(true)
    .padding(Padding::from([0, 8]))
    .style(crate::theme::style::filled(chip_style))
    .on_press(TopBarMessage::ProfilePressed);

    // Default-Output-Schalter
    let default_output = toggle_button(
        "DEFAULT OUT",
        state.take_default_output,
        TopBarMessage::ToggleDefaultOutput,
    );

    let center_controls = row![profile, default_output,]
        .spacing(6)
        .align_y(iced::Alignment::Center);

    // Einstellungen
    let settings = button(
        label("⚙")
            .size(16)
            .width(Length::Fill)
            .height(Length::Fill)
            .center(),
    )
    .width(28)
    .height(24)
    .padding(0)
    .style(icon_button_style)
    .on_press(TopBarMessage::OpenSettings);

    // Ansicht reihum: normal (↓ grau), kompakt (↓ aktiv), ultrakompakt (⇊ aktiv).
    use crate::components::strip_rack::Density;
    let (symbol, color, hint) = match state.density {
        Density::Normal => (
            "↓",
            t().text_3,
            tr!("View: normal. Click: compact (faders and meters only)"),
        ),
        Density::Compact => (
            "↓",
            t().control_text,
            tr!("View: compact. Click: ultra compact (name, meter, fader)"),
        ),
        Density::Ultra => (
            "⇊",
            t().control_text,
            tr!("View: ultra compact. Click: normal"),
        ),
    };
    let compact = iced::widget::tooltip(
        button(
            label(symbol)
                .size(15)
                .width(Length::Fill)
                .height(Length::Fill)
                .center()
                .color(color),
        )
        .width(28)
        .height(24)
        .padding(0)
        .style(icon_button_style)
        .on_press(TopBarMessage::ToggleCompact),
        container(text(hint).size(10).color(t().text_1))
            .padding(6)
            .style(|_t: &Theme| container::Style {
                background: Some(Background::Color(t().surface)),
                border: Border {
                    color: t().border,
                    width: crate::theme::s().border,
                    radius: crate::theme::s().radius_mid.into(),
                },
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
                .color(if state.auto_width {
                    t().control_text
                } else {
                    t().text_3
                }),
        )
        .width(28)
        .height(24)
        .padding(0)
        .style(icon_button_style)
        .on_press(TopBarMessage::ToggleAutoWidth),
        container(
            text(if state.auto_width {
                tr!("Width adapts automatically to all channels (on)")
            } else {
                tr!("Width stays as dragged (automatic: off)")
            })
            .size(10)
            .color(t().text_1),
        )
        .padding(6)
        .style(|_t: &Theme| container::Style {
            background: Some(Background::Color(t().surface)),
            border: Border {
                color: t().border,
                width: crate::theme::s().border,
                radius: crate::theme::s().radius_mid.into(),
            },
            ..container::Style::default()
        }),
        iced::widget::tooltip::Position::Bottom,
    );

    // Netzwerk-Audio (nur wenn eingeschaltet): rechtsbündig, mit Abstand vor ↕.
    let vban = vban.map(vban_view);

    // Eigenständige Fenstersteuerung
    let window_controls = window_controls::view().map(TopBarMessage::Window);

    // Gesamtes Layout
    let mut items: Vec<Element<'a, TopBarMessage>> = vec![
        wordmark.into(),
        space().width(Length::Fill).into(),
        center_controls.into(),
        space().width(Length::Fill).into(),
    ];
    // MIDI und VBAN rechtsbündig, mit etwas mehr Abstand zu ↕ als zwischen
    // den Symbolen rechts.
    let badges: Vec<Element<'a, TopBarMessage>> = state
        .midi_learn
        .map(midi_view)
        .into_iter()
        .chain(vban)
        .collect();
    if !badges.is_empty() {
        items.push(row![row(badges).spacing(6), space().width(VBAN_GAP)].into());
    }
    items.extend([
        compact.into(),
        auto_width.into(),
        settings.into(),
        window_controls,
    ]);
    let content = iced::widget::Row::with_children(items)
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
        .style(|_theme: &Theme| container::Style {
            background: Some(Background::Color(t().rack_bg)),
            border: Border {
                color: t().border,
                width: 0.0,
                radius: 0.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

/// MIDI-Knopf: Klick schaltet den Lernmodus; an = wie ein aktiver Schalter.
fn midi_view(learning: bool) -> Element<'static, TopBarMessage> {
    let color = crate::theme::style::label_color(if learning {
        t().control_text
    } else {
        t().text_3
    });
    let symbol = button(
        text("MIDI")
            .size(10)
            .height(Length::Fill)
            .center()
            .color_maybe(color),
    )
    .height(24)
    .padding(Padding::from([0, 8]))
    .style(crate::theme::style::filled(
        move |_theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if learning {
                    t().control_glow
                } else if hovered {
                    t().surface_hover
                } else {
                    t().surface
                })),
                text_color: if learning {
                    t().control_text
                } else {
                    t().text_3
                },
                border: Border {
                    color: if learning { t().control } else { t().border },
                    width: crate::theme::s().border,
                    radius: crate::theme::s().radius_small.into(),
                },
                ..button::Style::default()
            }
        },
    ))
    .on_press(TopBarMessage::ToggleMidiLearn);
    let tip = if learning {
        tr!("MIDI learn mode (on): click a fader, button or knob, then move a control on your device. Right click removes a link. Esc or click here ends it.")
    } else {
        tr!("MIDI learn mode: link faders, buttons and knobs to your MIDI controller")
    };
    iced::widget::tooltip(
        symbol,
        container(
            text(tip)
                .size(10)
                .color(t().text_1)
                .width(Length::Fixed(260.0)),
        )
        .padding(6)
        .style(|_t: &Theme| container::Style {
            background: Some(Background::Color(t().surface)),
            border: Border {
                color: t().border,
                width: crate::theme::s().border,
                radius: crate::theme::s().radius_mid.into(),
            },
            ..container::Style::default()
        }),
        iced::widget::tooltip::Position::Bottom,
    )
    .into()
}

/// Zusätzlicher Abstand zwischen VBAN-Symbol und ↕ (zum normalen Abstand).
const VBAN_GAP: f32 = 10.0;

/// VBAN-Symbol mit Tooltip (Sender, Empfänger, Streams); Klick öffnet die
/// Netzwerkseite der Einstellungen.
fn vban_view(badge: VbanBadge) -> Element<'static, TopBarMessage> {
    // Gleicher Stil wie die aktiven Schalter (DEFAULT OUT, AUTOSTART).
    let active = badge.active;
    let color =
        crate::theme::style::label_color(if active { t().control_text } else { t().text_3 });
    let symbol = button(
        row![
            label("⇄").size(13).color_maybe(color),
            text("VBAN").size(10).color_maybe(color),
        ]
        .spacing(3)
        .height(Length::Fill)
        .align_y(iced::Alignment::Center),
    )
    .height(24)
    .padding(Padding::from([0, 8]))
    .style(crate::theme::style::filled(
        move |_theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if active {
                    t().control_glow
                } else if hovered {
                    t().surface_hover
                } else {
                    t().surface
                })),
                text_color: if active { t().control_text } else { t().text_3 },
                border: Border {
                    color: if active { t().control } else { t().border },
                    width: crate::theme::s().border,
                    radius: crate::theme::s().radius_small.into(),
                },
                ..button::Style::default()
            }
        },
    ))
    .on_press(TopBarMessage::OpenNetwork);

    let mut list = column![].spacing(2);
    for line in badge.lines {
        list = list.push(match line {
            VbanLine::Head(s) => text(if crate::theme::s().uppercase {
                s.to_uppercase()
            } else {
                s
            })
            .size(9)
            .color(t().text_3),
            VbanLine::Item { text: s, on } => {
                text(s)
                    .size(10)
                    .color(if on { t().text_1 } else { t().text_3 })
            }
            VbanLine::Note(s) => text(s).size(10).color(t().text_3),
        });
    }
    iced::widget::tooltip(
        symbol,
        container(list)
            .padding(6)
            .style(|_t: &Theme| container::Style {
                background: Some(Background::Color(t().surface)),
                border: Border {
                    color: t().border,
                    width: crate::theme::s().border,
                    radius: crate::theme::s().radius_mid.into(),
                },
                ..container::Style::default()
            }),
        iced::widget::tooltip::Position::Bottom,
    )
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
                t().control_text
            } else {
                t().text_3
            })),
    )
    .height(24)
    .padding(Padding::from([0, 8]))
    .style(crate::theme::style::filled(
        move |_theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered);

            button::Style {
                background: Some(Background::Color(if active {
                    t().control_glow
                } else if hovered {
                    t().surface_hover
                } else {
                    t().surface
                })),
                text_color: if active {
                    t().control_text
                } else if hovered {
                    t().text_2
                } else {
                    t().text_3
                },
                border: Border {
                    color: if active { t().control } else { t().border },
                    width: crate::theme::s().border,
                    radius: crate::theme::s().radius_small.into(),
                },
                ..button::Style::default()
            }
        },
    ))
    .on_press(message)
    .into()
}

/// Profil-Button mit Hintergrund und Rahmen.
fn chip_style(_theme: &Theme, status: button::Status) -> button::Style {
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
fn icon_button_style(_theme: &Theme, status: button::Status) -> button::Style {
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
