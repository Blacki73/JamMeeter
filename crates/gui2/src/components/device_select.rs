
use std::fmt;

use iced::widget::text::Wrapping;
use iced::widget::{button, container, pick_list, stack, text, tooltip};
use super::wide_menu::{self, wide_menu};
use iced::{Background, Border, Color, Element, Length, Padding, Theme};

/// Platz rechts für den Pfeil des Dropdowns.
const HANDLE_SPACE: f32 = 18.0;

/// Name eines fehlenden Geräts (Textfarbe 3).
const MISSING_TEXT: Color = Color::from_rgb(0x6B as f32 / 255.0, 0x70 as f32 / 255.0, 0x78 as f32 / 255.0);
/// Tooltip wie `bus_strip::hint` (BG_3, Rand, TEXT_1).
const TIP_BG: Color = Color::from_rgb(36.0 / 255.0, 39.0 / 255.0, 44.0 / 255.0);
const TIP_BORDER: Color = Color::from_rgb(58.0 / 255.0, 62.0 / 255.0, 69.0 / 255.0);
const TIP_TEXT: Color = Color::from_rgb(0.90, 0.91, 0.93);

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
    // Zugeordnetes Gerät fehlt gerade (ausgeschaltet, abgesteckt): zuletzt
    // bekannter Name, ausgegraut, mit Hinweis.
    let missing = value.is_some() && !is_selected;
    let label = selected.map(|o| o.label).unwrap_or(display);
    // Das Flyout so breit wie der längste Gerätename (das Feld selbst ist
    // im Kanalzug schmal), höchstens `wide_menu::MAX_WIDTH`.
    let longest = options.iter().map(|o| o.label.chars().count()).max().unwrap_or(0);
    let menu_width = wide_menu::width_for(longest, 11.0, 6.0);
    let dropdown = pick_list(options, None::<DeviceOption>, move |option: DeviceOption| on_change(option.value))
        .placeholder("")
        .text_size(11)
        .padding([3, 6])
        .width(Length::Fill);
    let dropdown = wide_menu(dropdown, menu_width);
    // Innerer Container: schneidet vor dem Pfeil ab (clip gilt für die
    // Grenzen des Containers selbst, nicht für seinen Innenabstand).
    let name = container(container(
        text(label)
            .size(11)
            .wrapping(Wrapping::None)
            .style(move |theme: &Theme| text::Style {
                color: Some(if is_selected {
                    theme.extended_palette().background.weak.text
                } else if missing {
                    MISSING_TEXT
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
    let field = stack![dropdown, name].width(Length::Fill);
    if !missing {
        return field.into();
    }
    tooltip(
        field,
        container(text("Nicht verbunden – wird wieder verwendet, sobald das Gerät da ist").size(10).color(TIP_TEXT))
            .padding(6)
            .style(|_t: &Theme| container::Style {
                background: Some(Background::Color(TIP_BG)),
                border: Border { color: TIP_BORDER, width: 1.0, radius: 3.0.into() },
                ..container::Style::default()
            }),
        tooltip::Position::Top,
    )
    .into()
}
