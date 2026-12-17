use crate::theme::t;
use iced::widget::button;
use iced::{Background, Border, Element, Length, Theme};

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

/// Ein einzelner Routing-Knopf (Knopfspalte des Input-Strips, scrollbar).
pub fn route_button<'a>(
    bus: &'a str,
    active: bool,
    message: RoutingToggleMessage,
) -> Element<'a, RoutingToggleMessage> {
    // `route_arrow`: ▶ vor dem Namen (eigenes Textstück, Systemschrift).
    use crate::theme::buttons::{self as look, Group};
    let size = look::font_size(Group::Target, 10.0);
    let caption = move |t: &str| -> Element<'a, RoutingToggleMessage> {
        if crate::theme::s().route_arrow {
            iced::widget::row![text("▶").size(7), text(t.to_string()).size(size).wrapping(iced::widget::text::Wrapping::None)]
                .spacing(2)
                .align_y(iced::Alignment::Center)
                .into()
        } else {
            text(t.to_string()).size(size).wrapping(iced::widget::text::Wrapping::None).into()
        }
    };
    button(look::face(Group::Target, active, bus, caption))
        .width(Length::Fill)
        .height(look::length(Group::Target, BUTTON_HEIGHT))
        .padding(0)
        .style(look::style(Group::Target, active, crate::theme::style::filled(move |_theme: &Theme, status| {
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
                ..iced::widget::button::Style::default()
            }
        })))
        .on_press(message)
        .into()
}

// Passend zur Input-Strip-Palette.
