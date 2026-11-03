
use iced::widget::{column, container, row, text};
use iced::{Element, Length, Padding, Theme};
use crate::components::device_select::{self, DeviceOption};


#[derive(Debug, Clone)]
pub enum StripHeaderMessage {
    DeviceChanged(String),
    DeviceSelect(device_select::DeviceSelectMessage),
}

/// Rendert den gemeinsamen Header für Input-Strips und Bus-Strips.
///
/// `bus_badge` ist bei Input-Strips `None` und bei Bus-Strips
/// beispielsweise die Bus-ID.
pub fn view<'a>(
    label: &'a str,
    bus_badge: Option<&'a str>,
    device_value: Option<&'a str>,
    device_display: &'a str,
    device_options: &'a [DeviceOption],
    device_disabled: bool,
) -> Element<'a, StripHeaderMessage> {
    let mut name_row = row![];

    if let Some(bus_id) = bus_badge {
        name_row = name_row.push(
            text(bus_id)
                .size(10)
                .color(iced::Color::from_rgb(
                    0.44, 0.72, 1.0,
                )),
        );
    }

    name_row = name_row.push(
        container(
            text(label)
                .size(12)
                .color(iced::Color::from_rgb(
                    0.90, 0.91, 0.93,
                )),
        )
        .width(Length::Fill)
        .clip(true),
    );

    let device = device_select::view(
        device_value,
        device_display,
        device_options,
        device_disabled,
        StripHeaderMessage::DeviceChanged,
    );

    container(
        column![
            name_row,
            device,
        ]
        .spacing(5)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::ZERO)
    .style(|_theme: &Theme| container::Style::default())
    .into()
}
