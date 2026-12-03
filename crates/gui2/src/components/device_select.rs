
use std::fmt;

use iced::widget::text::Wrapping;
use iced::widget::{button, container, pick_list, stack, text};
use iced::{Element, Length, Padding, Theme};

/// Platz rechts für den Pfeil des Dropdowns.
const HANDLE_SPACE: f32 = 18.0;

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
    value: Option<&'a str>,
    display: String,
    options: Vec<DeviceOption>,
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
            button(text(display).size(11).wrapping(Wrapping::None))
                .width(Length::Fill)
                .clip(true)
                .padding([3, 6])
                .style(iced::widget::button::secondary),
        )
        .width(Length::Fill)
        .into();
    }

    // iced 0.14 bricht den gewählten Eintrag eines pick_list immer um (nicht
    // abschaltbar) → lange Gerätenamen standen mehrzeilig im Feld. Daher
    // zeichnet das Dropdown selbst keinen Text (leerer Platzhalter, keine
    // Auswahl), und der Name liegt einzeilig und abgeschnitten darüber. Text
    // fängt keine Mausereignisse ab; Klicks erreichen das Dropdown.
    let is_selected = selected.is_some();
    let label = selected.map(|o| o.label).unwrap_or(display);
    let dropdown = pick_list(options, None::<DeviceOption>, move |option: DeviceOption| on_change(option.value))
        .placeholder("")
        .text_size(11)
        .padding([3, 6])
        .width(Length::Fill);
    // Innerer Container: schneidet vor dem Pfeil ab (clip gilt für die
    // Grenzen des Containers selbst, nicht für seinen Innenabstand).
    let name = container(container(
        text(label)
            .size(11)
            .wrapping(Wrapping::None)
            .style(move |theme: &Theme| text::Style {
                color: Some(if is_selected {
                    theme.extended_palette().background.weak.text
                } else {
                    theme.extended_palette().secondary.base.color
                }),
            }),
    )
    .width(Length::Fill)
    .clip(true))
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding { left: 6.0, right: HANDLE_SPACE, top: 0.0, bottom: 0.0 })
    .center_y(Length::Fill);
    stack![dropdown, name].width(Length::Fill).into()
}
