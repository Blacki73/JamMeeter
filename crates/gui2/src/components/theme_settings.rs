//! Seite „Themes“ des Einstellungsdialogs (docs/PlanThemes.md, Phase 3):
//! eine Kachel pro Theme, jede in den Farben ihres eigenen Themes gezeichnet;
//! ein Klick wählt es (sofort sichtbar, gespeichert in `window.json`).
//! Darunter die eigenen Themes aus `~/.config/jammeeter/themes/` (Phase 4)
//! mit RELOAD, EXAMPLES (gelöschte Beispiel-Themes zurückholen), EXPORT und OPEN FOLDER.

use iced::widget::{button, column, container, row, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding, Theme};

use crate::theme::presets::BUILTIN;
use crate::theme::user::UserTheme;
use crate::theme::{alpha, t, ButtonStyle, FontStyle, FrameStyle, HeaderStyle, Shapes, Tokens};
use crate::theme::{label, text};
use lm_i18n::tr;

const TILE_WIDTH: f32 = 160.0;
const PREVIEW_HEIGHT: f32 = 88.0;
const PER_ROW: usize = 3;
/// Höchstens so viele Fehler stehen in einer Kachel (alle in der Konsole).
const MAX_ERRORS: usize = 3;

#[derive(Debug, Clone)]
pub enum ThemeMsg {
    Select(String),
    Reload,
    Restore,
    Export,
    OpenFolder,
}

/// Die Seite. `current`: Kennung des aktiven Themes; `note`: Rückmeldung
/// der letzten Aktion.
pub fn view(current: &str, users: Vec<UserTheme>, note: Option<String>) -> Element<'static, ThemeMsg> {
    let header = column![
        label(tr!("THEMES")).size(12),
        label(tr!("Colors of the whole window. Applies at once and for all profiles."))
            .size(11)
            .color(t().panel_text_2),
    ]
    .spacing(6);

    let builtin = BUILTIN
        .iter()
        .map(|b| tile(b.id.to_string(), b.name.to_string(), Some((b.tokens, b.shapes)), Vec::new(), b.id == current))
        .collect();

    let folder = crate::theme::user::dir();
    let user_header = column![
        row![
            label(tr!("USER THEMES")).size(12),
            Space::new().width(Length::Fill),
            action(tr!("RELOAD"), ThemeMsg::Reload),
            action(tr!("EXAMPLES"), ThemeMsg::Restore),
            action(tr!("EXPORT"), ThemeMsg::Export),
            action(tr!("OPEN FOLDER"), ThemeMsg::OpenFolder),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        text(tr!(
            "TOML files in {path}. EXPORT writes the current theme there as a complete template.",
            path = folder.display()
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
        page = page.push(label(tr!("No themes of your own yet.")).size(11).color(t().panel_text_3));
    } else {
        let tiles = users
            .into_iter()
            .map(|u| {
                let active = u.id == current;
                tile(u.id, u.name, u.tokens.map(|k| (k, u.shapes)), u.errors, active)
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
    k: Option<(&'static Tokens, &'static Shapes)>,
    errors: Vec<String>,
    active: bool,
) -> Element<'static, ThemeMsg> {
    let top: Element<'static, ThemeMsg> = match k {
        Some((k, shapes)) => preview(k, shapes),
        None => container(label(tr!("not readable")).size(11).color(t().error))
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
            list = list.push(text(tr!("+ {count} more (see console)", count = errors.len() - MAX_ERRORS)).size(10).color(t().error));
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

/// Mini-Fenster in Farben *und* Formen des Themes: Grund, ein Kanal mit
/// Meter, Fader, A1 und M, ein Dialogfeld mit Titel und Akzentknopf.
fn preview(k: &'static Tokens, sh: &'static Shapes) -> Element<'static, ThemeMsg> {
    let font = match sh.font {
        FontStyle::System => iced::Font::DEFAULT,
        FontStyle::Condensed => iced::Font::with_name("Antonio"),
    };
    let word = move |w: &'static str, size: u32, color: iced::Color| {
        let w = if sh.uppercase { w.to_uppercase() } else { w.to_string() };
        iced::widget::text(w).size(size).font(font).color(color)
    };
    let fill = |color: iced::Color| {
        move |_t: &Theme| container::Style { background: Some(Background::Color(color)), ..container::Style::default() }
    };
    let bar = move |color: iced::Color, h: f32| container(Space::new().width(4).height(h)).style(fill(color));
    // Meter: Rinne mit grün/gelb/rot; segmentiert als Blöcke.
    let meter_col = if sh.meter != crate::theme::MeterStyle::Bar {
        let mut c = column![].spacing(1);
        for (color, n) in [(k.meter_high, 1), (k.meter_mid, 2), (k.meter_low, 5)] {
            for _ in 0..n {
                c = c.push(bar(color, 4.0));
            }
        }
        c
    } else {
        column![bar(k.meter_high, 6.0), bar(k.meter_mid, 10.0), bar(k.meter_low, 26.0)].spacing(1)
    };
    let meter = container(meter_col)
        .padding(1)
        .height(Length::Fill)
        .align_y(Alignment::End)
        .style(fill(k.meter_bg));
    let fader = column![container(Space::new().width(2).height(Length::Fill)).style(fill(k.fader_slot))]
        .align_x(Alignment::Center)
        .width(10);
    // Knopf: Outline = Text/Rand `fg` auf `bg`; Filled = Fläche `solid` mit
    // dunklem Text (wie `style::filled`: die Randfarbe wird zur Füllung).
    let pill = move |w: &'static str, fg: iced::Color, bg: iced::Color, solid: iced::Color| {
        let radius = if sh.pill { 1000.0 } else { sh.radius_small };
        let (text_color, bg, border, shadow) = match sh.button {
            ButtonStyle::Outline => {
                (fg, Background::Color(bg), Border { color: fg, width: sh.border.max(1.0), radius: radius.into() }, iced::Shadow::default())
            }
            ButtonStyle::Filled => {
                (k.text_on_color, Background::Color(solid), Border { radius: radius.into(), ..Border::default() }, iced::Shadow::default())
            }
            // Wie `style::glow` für einen eingeschalteten Knopf.
            ButtonStyle::Glow => {
                let top = crate::theme::tokens::mix(solid, iced::Color::WHITE, 0.3);
                let g = iced::gradient::Linear::new(iced::Degrees(180.0)).add_stop(0.0, top).add_stop(1.0, solid);
                (
                    k.text_on_color,
                    Background::Gradient(g.into()),
                    Border { color: crate::theme::tokens::mix(solid, iced::Color::BLACK, 0.3), width: 1.0, radius: radius.into() },
                    iced::Shadow { color: crate::theme::alpha(solid, 0.6), offset: iced::Vector::ZERO, blur_radius: 5.0 },
                )
            }
        };
        container(word(w, 9, text_color)).padding(Padding::from([1, 5])).style(move |_t: &Theme| container::Style {
            background: Some(bg),
            border,
            shadow,
            ..container::Style::default()
        })
    };
    let elbow = sh.frame == FrameStyle::Elbow;
    let strip_body = row![meter, fader, column![pill("A1", k.control, k.control_glow, k.control), pill("M", k.text_on_color, k.mute, k.mute)].spacing(3)]
        .spacing(4)
        .height(Length::Fill);
    let strip: Element<'static, ThemeMsg> = if elbow {
        // Kopfbalken mit Namen, darunter linker Balken + Inhalt.
        let head = container(word("Mic", 9, k.text_on_color)).padding(Padding::from([0, 4])).width(Length::Fill).style(
            move |_t: &Theme| container::Style {
                background: Some(Background::Color(k.frame_input)),
                border: Border { radius: iced::border::Radius::default().top_left(6.0), ..Border::default() },
                ..container::Style::default()
            },
        );
        let side = container(Space::new().width(3).height(Length::Fill)).style(fill(k.frame_input));
        container(column![head, row![side, container(strip_body).padding(Padding { top: 3.0, right: 0.0, bottom: 0.0, left: 3.0 })]])
            .width(58)
            .height(Length::Fill)
            .style(fill(k.strip_bg))
            .into()
    } else {
        container(column![word("Mic", 9, k.text_1), strip_body].spacing(2))
            .padding(4)
            .width(58)
            .height(Length::Fill)
            .style(move |_t: &Theme| container::Style {
                background: Some(Background::Color(k.strip_bg)),
                border: Border { color: k.border, width: sh.border, radius: sh.radius_mid.into() },
                ..container::Style::default()
            })
            .into()
    };
    let title: Element<'static, ThemeMsg> = match sh.header {
        HeaderStyle::Line => word("EQ", 9, k.panel_text_1).into(),
        HeaderStyle::Bar => container(word("EQ", 9, k.text_on_color))
            .padding(Padding::from([0, 5]))
            .style(move |_t: &Theme| container::Style {
                background: Some(Background::Color(k.accent)),
                border: Border { radius: iced::border::Radius::default().top_left(1000.0).bottom_left(1000.0), ..Border::default() },
                ..container::Style::default()
            })
            .into(),
    };
    let panel = container(
        column![title, word("Preset", 8, k.panel_text_2), pill("ON", k.accent, alpha(k.accent, 0.14), k.accent)].spacing(3),
    )
    .padding(4)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_t: &Theme| container::Style {
        background: Some(Background::Color(k.panel_bg)),
        border: Border {
            color: if elbow { k.frame_dialog } else { k.panel_border },
            width: if elbow { 2.0 } else { sh.border },
            radius: sh.radius_mid.into(),
        },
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
