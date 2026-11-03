
use std::fmt;

use iced::widget::{button, container, pick_list, text};
use iced::{Element, Length};

/// Ein Eintrag in der Geräteauswahl.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceOption {
    pub value: String,
    pub label: String,
}

impl DeviceOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

impl fmt::Display for DeviceOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// Geräteauswahl für InputStrip und BusStrip.
///
/// `value` ist der interne Gerätename.
/// `display` ist der sichtbare Name, wenn kein passender Eintrag
/// in der Optionsliste ausgewählt ist.
pub fn view<'a, Message: Clone + 'a>(
    value: Option<&str>,
    display: &'a str,
    options: &[DeviceOption],
    disabled: bool,
    on_change: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let selected = value.and_then(|value| {
        options
            .iter()
            .find(|option| option.value == value)
            .cloned()
    });

    if disabled {
        return container(
            button(text(display).size(11))
                .width(Length::Fill)
                .padding([3, 6])
                .style(iced::widget::button::secondary),
        )
        .width(Length::Fill)
        .into();
    }

    pick_list(
        options.to_vec(),
        selected,
        move |option: DeviceOption| on_change(option.value),
    )
    .placeholder(display)
    .text_size(11)
    .padding([3, 6])
    .width(Length::Fill)
    .into()
}
