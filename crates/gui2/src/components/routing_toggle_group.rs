use iced::widget::{button, column, row, text};
use iced::{Background, Border, Color, Element, Length, Theme};

use crate::state::mixer::Route;

/// Native Entsprechung von RoutingToggleGroup.svelte.
///
/// Rendert die Routing-Matrix eines Strips: ein Knopf je Bus
/// (A1, A2, B1, B2), aktiv, wenn die Route dieses Busses enabled ist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoutingToggleMessage {
    /// Die Route zu `bus_id` soll auf `enabled` gesetzt werden.
    Toggle {
        bus_id: String,
        enabled: bool,
    },
}

/// `bus_ids` ist die Reihenfolge der Busse, hier in Zweiergruppen
/// wie im Svelte-Grid (2 Spalten).
pub fn view<'a>(
    routes: &'a [Route],
    bus_ids: &'a [String],
) -> Element<'a, RoutingToggleMessage> {
    let mut rows = Vec::new();

    for chunk in bus_ids.chunks(2) {
        let mut r = row![].spacing(4);
        for bus in chunk {
            let active = routes
                .iter()
                .any(|route| route.bus_id == *bus && route.enabled);
            r = r.push(route_button(
                bus,
                active,
                RoutingToggleMessage::Toggle {
                    bus_id: bus.clone(),
                    enabled: !active,
                },
            ));
        }
        rows.push(r);
    }

    let mut matrix = column![];
    for r in rows {
        matrix = matrix.push(r);
    }

    matrix
        .spacing(4)
        .width(Length::Fill)
        .height(Length::Shrink)
        .into()
}

fn route_button<'a>(
    bus: &'a str,
    active: bool,
    message: RoutingToggleMessage,
) -> Element<'a, RoutingToggleMessage> {
    button(text(bus).size(10))
        .width(Length::Fill)
        .height(22)
        .padding(0)
        .style(move |_theme: &Theme, status| {
            let hovered = matches!(status, iced::widget::button::Status::Hovered);

            iced::widget::button::Style {
                background: Some(Background::Color(if active {
                    ACCENT_GLOW
                } else if hovered {
                    BG_4
                } else {
                    BG_3
                })),
                text_color: if active {
                    ACCENT
                } else if hovered {
                    TEXT_2
                } else {
                    TEXT_3
                },
                border: Border {
                    color: if active { ACCENT } else { BORDER },
                    width: 1.0,
                    radius: 2.0.into(),
                },
                ..iced::widget::button::Style::default()
            }
        })
        .on_press(message)
        .into()
}

// Passend zur Input-Strip-Palette.
const BG_3: Color = Color::from_rgb(36.0 / 255.0, 39.0 / 255.0, 44.0 / 255.0);
const BG_4: Color = Color::from_rgb(48.0 / 255.0, 52.0 / 255.0, 58.0 / 255.0);
const BORDER: Color = Color::from_rgb(58.0 / 255.0, 62.0 / 255.0, 69.0 / 255.0);
const TEXT_2: Color = Color::from_rgb(176.0 / 255.0, 181.0 / 255.0, 190.0 / 255.0);
const TEXT_3: Color = Color::from_rgb(125.0 / 255.0, 132.0 / 255.0, 144.0 / 255.0);
const ACCENT: Color = Color::from_rgb(113.0 / 255.0, 184.0 / 255.0, 255.0 / 255.0);
const ACCENT_GLOW: Color = Color::from_rgb(37.0 / 255.0, 52.0 / 255.0, 72.0 / 255.0);
