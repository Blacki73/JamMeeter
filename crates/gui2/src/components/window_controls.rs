
use iced::widget::{button, row, text};
use iced::{Background, Border, Element, Theme};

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
                    Some(Background::Color(ColorPalette::BG_HOVER))
                } else {
                    None
                },
                text_color: if hovered {
                    ColorPalette::TEXT_HOVER
                } else {
                    ColorPalette::TEXT
                },
                border: Border {
                    radius: 2.0.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        })
        .on_press(message)
        .into()
}

struct ColorPalette;

impl ColorPalette {
    const BG_HOVER: iced::Color =
        iced::Color::from_rgb(0x30 as f32 / 255.0, 0x34 as f32 / 255.0, 0x3A as f32 / 255.0);

    const TEXT: iced::Color =
        iced::Color::from_rgb(0xB0 as f32 / 255.0, 0xB5 as f32 / 255.0, 0xBE as f32 / 255.0);

    const TEXT_HOVER: iced::Color =
        iced::Color::from_rgb(0xE5 as f32 / 255.0, 0xE7 as f32 / 255.0, 0xEB as f32 / 255.0);
}
