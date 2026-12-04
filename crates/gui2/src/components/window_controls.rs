
use iced::widget::{button, row};
use iced::{Background, Border, Element, Theme};
use crate::theme::text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowControlMessage {
    Minimize,
    ToggleMaximize,
    Close,
}

pub fn view() -> Element<'static, WindowControlMessage> {
    row![
        control_button("—", WindowControlMessage::Minimize),
        control_button("□", WindowControlMessage::ToggleMaximize),
        control_button("×", WindowControlMessage::Close),
    ]
    .spacing(2)
    .align_y(iced::Alignment::Center)
    .into()
}

fn control_button(
    label: &'static str,
    message: WindowControlMessage,
) -> Element<'static, WindowControlMessage> {
    button(text(label).size(13).width(iced::Length::Fill).height(iced::Length::Fill).center())
        .width(28)
        .height(24)
        .padding(0)
        .style(|_theme: &Theme, status| {
            let hovered = matches!(status, button::Status::Hovered);

            button::Style {
                background: if hovered {
                    Some(Background::Color(crate::theme::t().surface_hover))
                } else {
                    None
                },
                text_color: if hovered {
                    crate::theme::t().text_1
                } else {
                    crate::theme::t().text_2
                },
                border: Border {
                    radius: crate::theme::s().radius_small.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        })
        .on_press(message)
        .into()
}
