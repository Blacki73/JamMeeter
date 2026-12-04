//! Seite „Themes“ des Einstellungsdialogs (docs/PlanThemes.md, Phase 3):
//! eine Kachel pro Theme, jede in den Farben ihres eigenen Themes gezeichnet;
//! ein Klick wählt es (sofort sichtbar, gespeichert in `window.json`).

use iced::widget::{button, column, container, row, text, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding, Theme};

use crate::theme::presets::BUILTIN;
use crate::theme::{alpha, t, Tokens};

const TILE_WIDTH: f32 = 160.0;
const PREVIEW_HEIGHT: f32 = 88.0;
const PER_ROW: usize = 3;

#[derive(Debug, Clone)]
pub enum ThemeMsg {
    Select(String),
}

/// Die Seite. `current`: Kennung des aktiven Themes.
pub fn view(current: &str) -> Element<'static, ThemeMsg> {
    let header = column![
        text("THEMES").size(12),
        text("Colors of the whole window. Applies at once and for all profiles.")
            .size(11)
            .color(t().panel_text_2),
    ]
    .spacing(6);

    let mut grid = column![].spacing(14);
    for chunk in BUILTIN.chunks(PER_ROW) {
        let mut line = row![].spacing(14);
        for b in chunk {
            line = line.push(tile(b.id, b.name, b.tokens, b.id == current));
        }
        grid = grid.push(line);
    }

    column![header, Space::new().height(4), grid].spacing(10).width(Length::Fill).into()
}

/// Eine Kachel: Vorschau in den Farben von `k`, darunter der Name.
fn tile(id: &'static str, name: &'static str, k: &'static Tokens, active: bool) -> Element<'static, ThemeMsg> {
    let content = column![
        preview(k),
        row![
            text(name).size(12).color(if active { t().accent } else { t().panel_text_1 }),
            Space::new().width(Length::Fill),
            text(if active { "✓" } else { "" }).size(12).color(t().accent),
        ]
        .padding(Padding::from([4, 6]))
        .align_y(Alignment::Center),
    ];
    // Innenabstand = Rahmenbreite, damit die Vorschau den Rahmen nicht
    // überdeckt.
    button(content)
        .padding(2)
        .width(Length::Fixed(TILE_WIDTH))
        .clip(true)
        .style(move |_t: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered);
            button::Style {
                background: Some(Background::Color(if hovered { t().panel_hover } else { t().panel_surface })),
                border: Border {
                    color: if active { t().accent } else if hovered { t().panel_text_3 } else { t().panel_border },
                    width: if active { 2.0 } else { 1.0 },
                    radius: 5.0.into(),
                },
                text_color: t().panel_text_1,
                ..button::Style::default()
            }
        })
        .on_press(ThemeMsg::Select(id.to_string()))
        .into()
}

/// Mini-Fenster: Grund, ein Kanal mit Meter und Fader, zwei Knöpfe
/// (Bedienung, Akzent), Textproben.
fn preview(k: &'static Tokens) -> Element<'static, ThemeMsg> {
    let bar = |color: iced::Color, h: f32| {
        container(Space::new().width(4).height(h)).style(move |_t: &Theme| container::Style {
            background: Some(Background::Color(color)),
            ..container::Style::default()
        })
    };
    // Meter: Rinne mit grün/gelb/rot von unten nach oben.
    let meter = container(column![bar(k.meter_high, 6.0), bar(k.meter_mid, 10.0), bar(k.meter_low, 26.0)].spacing(1))
        .padding(1)
        .height(Length::Fill)
        .align_y(Alignment::End)
        .style(move |_t: &Theme| container::Style {
            background: Some(Background::Color(k.panel_deep)),
            ..container::Style::default()
        });
    let fader = column![
        container(Space::new().width(2).height(Length::Fill)).style(move |_t: &Theme| container::Style {
            background: Some(Background::Color(k.fader_slot)),
            ..container::Style::default()
        }),
    ]
    .align_x(Alignment::Center)
    .width(10);
    let pill = |label: &'static str, fg: iced::Color, bg: iced::Color| {
        container(text(label).size(9).color(fg)).padding(Padding::from([1, 4])).style(move |_t: &Theme| container::Style {
            background: Some(Background::Color(bg)),
            border: Border { color: fg, width: 1.0, radius: 2.0.into() },
            ..container::Style::default()
        })
    };
    let strip = container(
        column![
            text("Mic").size(9).color(k.text_1),
            row![meter, fader, column![pill("A1", k.control, k.control_glow), pill("M", k.text_on_color, k.mute)].spacing(3)]
                .spacing(4)
                .height(Length::Fill),
        ]
        .spacing(2),
    )
    .padding(4)
    .width(58)
    .height(Length::Fill)
    .style(move |_t: &Theme| container::Style {
        background: Some(Background::Color(k.strip_bg)),
        border: Border { color: k.border, width: 1.0, radius: 3.0.into() },
        ..container::Style::default()
    });
    let panel = container(
        column![
            text("EQ").size(9).color(k.panel_text_1),
            text("Preset").size(8).color(k.panel_text_2),
            pill("ON", k.accent, alpha(k.accent, 0.14)),
        ]
        .spacing(3),
    )
    .padding(4)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_t: &Theme| container::Style {
        background: Some(Background::Color(k.panel_bg)),
        border: Border { color: k.panel_border, width: 1.0, radius: 3.0.into() },
        ..container::Style::default()
    });
    container(row![strip, panel].spacing(6))
        .padding(6)
        .width(Length::Fill)
        .height(PREVIEW_HEIGHT)
        .style(move |_t: &Theme| container::Style {
            background: Some(Background::Color(k.rack_bg)),
            border: Border { radius: iced::border::Radius::default().top_left(4.0).top_right(4.0), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}
