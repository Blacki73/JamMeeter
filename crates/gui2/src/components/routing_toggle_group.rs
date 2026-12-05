use crate::theme::t;
use iced::widget::{button, column};
use iced::{Background, Border, Element, Length, Theme};

use crate::state::mixer::Route;
use crate::theme::text;

/// Umschalter der Bus-Zuordnung (A1 … B2) eines Kanals.
///
/// Rendert die Routing-Knöpfe eines Strips: ein Knopf je Bus
/// (A1, A2, B1, B2), aktiv, wenn die Route dieses Busses enabled ist.
/// Das 2×2-Raster des Originals wurde durch eine Spalte ersetzt (BUG-004).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoutingToggleMessage {
    /// Die Route zu `bus_id` soll auf `enabled` gesetzt werden.
    Toggle {
        bus_id: String,
        enabled: bool,
    },
}

/// Höhe eines Knopfs und Abstand (auch für die Lernzonen, `midi_learn`).
pub const BUTTON_HEIGHT: f32 = 22.0;
pub const SPACING: f32 = 4.0;

/// Senkrechte Variante: ein Knopf pro Zeile (A1, A2, B1, B2 untereinander),
/// für die Spalte rechts neben dem Fader (BUG-004).
pub fn view_column<'a>(
    routes: &'a [Route],
    bus_ids: &'a [String],
) -> Element<'a, RoutingToggleMessage> {
    let mut matrix = column![].spacing(SPACING);

    for bus in bus_ids {
        let active = routes
            .iter()
            .any(|route| route.bus_id == *bus && route.enabled);
        matrix = matrix.push(route_button(
            bus,
            active,
            RoutingToggleMessage::Toggle {
                bus_id: bus.clone(),
                enabled: !active,
            },
        ));
    }

    matrix
        .width(Length::Fill)
        .height(Length::Shrink)
        .into()
}

fn route_button<'a>(
    bus: &'a str,
    active: bool,
    message: RoutingToggleMessage,
) -> Element<'a, RoutingToggleMessage> {
    // `route_arrow`: ▶ vor dem Namen (eigenes Textstück, Systemschrift).
    let caption: Element<'a, RoutingToggleMessage> = if crate::theme::s().route_arrow {
        iced::widget::row![text("▶").size(7), text(bus).size(10)]
            .spacing(2)
            .align_y(iced::Alignment::Center)
            .into()
    } else {
        text(bus).size(10).into()
    };
    button(iced::widget::container(caption).width(Length::Fill).height(Length::Fill).center(Length::Fill))
        .width(Length::Fill)
        .height(BUTTON_HEIGHT)
        .padding(0)
        .style(crate::theme::style::filled(move |_theme: &Theme, status| {
            let hovered = matches!(status, iced::widget::button::Status::Hovered);

            iced::widget::button::Style {
                background: Some(Background::Color(if active {
                    t().control_glow
                } else if hovered {
                    t().surface_hover
                } else {
                    t().surface
                })),
                text_color: if active {
                    t().control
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
                ..iced::widget::button::Style::default()
            }
        }))
        .on_press(message)
        .into()
}

// Passend zur Input-Strip-Palette.
