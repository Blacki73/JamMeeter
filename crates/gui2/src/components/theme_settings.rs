//! Seite „Themes“ des Einstellungsdialogs (docs/PlanThemes.md, Phase 3):
//! eine Kachel pro Theme, jede in den Farben ihres eigenen Themes gezeichnet;
//! ein Klick wählt es (sofort sichtbar, gespeichert in `window.json`).
//! Darunter die eigenen Themes aus `~/.config/linuxmeeter/themes/` (Phase 4)
//! mit RELOAD, EXPORT und OPEN FOLDER.

use iced::widget::{button, column, container, row, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding, Theme};

use crate::theme::presets::BUILTIN;
use crate::theme::user::UserTheme;
use crate::theme::{alpha, t, Tokens};
use crate::theme::{label, text};

const TILE_WIDTH: f32 = 160.0;
const PREVIEW_HEIGHT: f32 = 88.0;
const PER_ROW: usize = 3;
/// Höchstens so viele Fehler stehen in einer Kachel (alle in der Konsole).
const MAX_ERRORS: usize = 3;

#[derive(Debug, Clone)]
pub enum ThemeMsg {
    Select(String),
    Reload,
    Export,
    OpenFolder,
}

/// Die Seite. `current`: Kennung des aktiven Themes; `note`: Rückmeldung
/// der letzten Aktion.
pub fn view(current: &str, users: Vec<UserTheme>, note: Option<String>) -> Element<'static, ThemeMsg> {
    let header = column![
        label("THEMES").size(12),
        label("Colors of the whole window. Applies at once and for all profiles.")
            .size(11)
            .color(t().panel_text_2),
    ]
    .spacing(6);

    let builtin = BUILTIN
        .iter()
        .map(|b| tile(b.id.to_string(), b.name.to_string(), Some(b.tokens), Vec::new(), b.id == current))
        .collect();

    let folder = crate::theme::user::dir();
    let user_header = column![
        row![
            label("USER THEMES").size(12),
            Space::new().width(Length::Fill),
            action("RELOAD", ThemeMsg::Reload),
            action("EXPORT", ThemeMsg::Export),
            action("OPEN FOLDER", ThemeMsg::OpenFolder),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        text(format!(
            "TOML files in {}. EXPORT writes the current theme there as a complete template.",
            folder.display()
        ))
        .size(11)
        .color(t().panel_text_2),
    ]
    .spacing(6);
    let mut page = column![header, Space::new().height(4), grid(builtin), Space::new().height(8), user_header]
        .spacing(10)
        .width(Length::Fill);
    if let Some(note) = note {
        page = page.push(text(note).size(11).color(t().accent));
    }
    if users.is_empty() {
        page = page.push(label("No themes of your own yet.").size(11).color(t().panel_text_3));
    } else {
        let tiles = users
            .into_iter()
            .map(|u| {
                let active = u.id == current;
                tile(u.id, u.name, u.tokens, u.errors, active)
            })
            .collect();
        page = page.push(grid(tiles));
    }
    page.into()
}

fn grid(tiles: Vec<Element<'static, ThemeMsg>>) -> Element<'static, ThemeMsg> {
    let mut grid = column![].spacing(14);
    let mut tiles = tiles.into_iter().peekable();
    while tiles.peek().is_some() {
        let mut line = row![].spacing(14).align_y(Alignment::Start);
        for tile in tiles.by_ref().take(PER_ROW) {
            line = line.push(tile);
        }
        grid = grid.push(line);
    }
    grid.into()
}

/// Kleiner Knopf im Dialogstil.
fn action(label: &'static str, msg: ThemeMsg) -> Element<'static, ThemeMsg> {
    button(text(label).size(10))
        .padding(Padding::from([3, 8]))
        .style(crate::theme::style::filled(|_t: &Theme, status| button::Style {
            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                t().panel_hover
            } else {
                t().panel_surface
            })),
            text_color: t().panel_text_1,
            border: Border { color: t().panel_border, width: 1.0, radius: 2.0.into() },
            ..button::Style::default()
        }))
        .on_press(msg)
        .into()
}

/// Eine Kachel: Vorschau in den Farben von `k`, darunter der Name und
/// Fehler der Datei. Ohne `k` (nicht lesbar) nicht wählbar.
fn tile(
    id: String,
    name: String,
    k: Option<&'static Tokens>,
    errors: Vec<String>,
    active: bool,
) -> Element<'static, ThemeMsg> {
    let top: Element<'static, ThemeMsg> = match k {
        Some(k) => preview(k),
        None => container(label("not readable").size(11).color(t().error))
            .center(Length::Fill)
            .height(PREVIEW_HEIGHT)
            .into(),
    };
    let mut content = column![
        top,
        row![
            text(name).size(12).color(if active { t().accent } else { t().panel_text_1 }),
            Space::new().width(Length::Fill),
            text(if active { "✓" } else { "" }).size(12).color(t().accent),
        ]
        .padding(Padding::from([4, 6]))
        .align_y(Alignment::Center),
    ];
    if !errors.is_empty() {
        let mut list = column![].spacing(2);
        for e in errors.iter().take(MAX_ERRORS) {
            list = list.push(text(e.clone()).size(10).color(t().error));
        }
        if errors.len() > MAX_ERRORS {
            list = list.push(text(format!("+ {} more (see console)", errors.len() - MAX_ERRORS)).size(10).color(t().error));
        }
        content = content.push(container(list).padding(Padding { top: 0.0, right: 6.0, bottom: 6.0, left: 6.0 }));
    }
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
        .on_press_maybe(k.map(|_| ThemeMsg::Select(id)))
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
            label("Mic").size(9).color(k.text_1),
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
            label("EQ").size(9).color(k.panel_text_1),
            label("Preset").size(8).color(k.panel_text_2),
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
