//! Effect switcher: an own window (opened from the tray menu) with every
//! input channel side by side and every FX preset as a button below it. A
//! click loads that preset into the channel at once (no question, unlike
//! the FX window: switching is the point here).

use crate::theme::{label, t, text};
use iced::widget::{button, column, container, row, scrollable, space};
use iced::{Alignment, Background, Border, Element, Length, Padding, Size, Theme};
use lm_i18n::tr;
use lm_protocol::{StripId, StripState};

#[derive(Debug, Clone)]
pub enum SwitcherMsg {
    /// Load the preset into the channel.
    Load(StripId, String),
    /// FX of the channel on/off (like a left click on FX).
    ToggleBypass(StripId),
}

/// Width of one channel column.
pub const COLUMN_WIDTH: f32 = 150.0;
const SPACING: f32 = 8.0;
const PADDING: f32 = 12.0;
const BUTTON_HEIGHT: f32 = 26.0;
/// Head of a column: name, FX switch, gap.
const HEAD_HEIGHT: f32 = 64.0;

/// Window size for `channels` columns and `presets` buttons: everything
/// visible, within 1600 × 900 (beyond that the content scrolls).
pub fn window_size(channels: usize, presets: usize) -> Size {
    let n = channels.max(1) as f32;
    let width = 2.0 * PADDING + n * COLUMN_WIDTH + (n - 1.0) * SPACING + 12.0;
    let height = 2.0 * PADDING + 24.0 + HEAD_HEIGHT + presets.max(2) as f32 * (BUTTON_HEIGHT + 4.0) + 40.0;
    Size::new(width.clamp(340.0, 1600.0), height.clamp(220.0, 900.0))
}

/// `hidden`: presets switched off for the switcher in the FX window.
pub fn view<'a>(strips: &'a [StripState], all: &'a [String], hidden: &'a [String], error: Option<&'a str>) -> Element<'a, SwitcherMsg> {
    let presets: Vec<&'a String> = all.iter().filter(|p| !hidden.contains(p)).collect();
    let presets = &presets[..];
    let mut columns = row![].spacing(SPACING);
    for strip in strips {
        columns = columns.push(channel(strip, presets));
    }
    let body: Element<'a, SwitcherMsg> = if strips.is_empty() {
        text(tr!("No input channels.")).size(12).color(t().panel_text_3).into()
    } else {
        // Embedded scrollbars (spacing): they take their own room instead of
        // covering the last row of buttons.
        scrollable(columns).direction(scrollable::Direction::Both {
            vertical: scrollable::Scrollbar::default().spacing(4),
            horizontal: scrollable::Scrollbar::default().spacing(4),
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };
    let mut content = column![label(tr!("FX PRESETS PER CHANNEL")).size(10).color(t().panel_text_3)].spacing(10);
    if all.is_empty() {
        content = content.push(
            text(tr!("No FX presets yet. Save one in a channel's FX window: right click on FX → PRESETS → “+ Save chain as preset”."))
                .size(11)
                .color(t().panel_text_2),
        );
    } else if presets.is_empty() {
        content = content.push(
            text(tr!("Every FX preset is switched off for the effect switcher (switch in the FX window's preset list)."))
                .size(11)
                .color(t().panel_text_2),
        );
    }
    content = content.push(body);
    if let Some(e) = error {
        content = content.push(text(e.to_owned()).size(11).color(t().danger));
    }
    container(content)
        .padding(PADDING)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_: &Theme| container::Style { background: Some(Background::Color(t().panel_bg)), ..container::Style::default() })
        .into()
}

fn channel<'a>(strip: &'a StripState, presets: &[&'a String]) -> Element<'a, SwitcherMsg> {
    let id = strip.id;
    let has_fx = !strip.plugins.is_empty();
    let fx = button(
        text(if !has_fx {
            tr!("no plugins")
        } else if strip.fx_bypass {
            "BYPASS"
        } else {
            tr!("ACTIVE")
        })
        .size(10)
        .center()
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::from([3, 6]))
    .style(move |_: &Theme, s| fx_button(s, has_fx && !strip.fx_bypass))
    .on_press_maybe(has_fx.then_some(SwitcherMsg::ToggleBypass(id)));

    let mut col = column![
        text(strip.label.clone())
            .size(13)
            .color(t().panel_text_1)
            .wrapping(iced::widget::text::Wrapping::None),
        fx,
        space().height(Length::Fixed(4.0)),
    ]
    .spacing(4)
    .width(Length::Fixed(COLUMN_WIDTH));
    for &name in presets {
        let current = strip.fx_preset.as_deref() == Some(name.as_str());
        col = col.push(
            button(
                row![
                    text(if current { "●" } else { "" }).size(9).color(t().accent).width(Length::Fixed(12.0)),
                    text(name.clone())
                        .size(12)
                        .color(if current { t().accent } else { t().panel_text_1 })
                        .wrapping(iced::widget::text::Wrapping::None),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(BUTTON_HEIGHT))
            .padding(Padding::from([4, 6]))
            .style(move |_: &Theme, s| preset_button(s, current))
            .on_press(SwitcherMsg::Load(id, name.clone())),
        );
    }
    col.into()
}

fn preset_button(status: button::Status, current: bool) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered);
    button::Style {
        background: Some(Background::Color(if current {
            t().accent_glow
        } else if hovered {
            t().panel_hover
        } else {
            t().panel_surface
        })),
        text_color: t().panel_text_1,
        border: Border {
            color: if current { t().accent } else { t().panel_border },
            width: crate::theme::s().border,
            radius: crate::theme::s().radius_small.into(),
        },
        ..button::Style::default()
    }
}

fn fx_button(status: button::Status, active: bool) -> button::Style {
    let (bg, fg) = match status {
        button::Status::Disabled => (t().panel_surface, t().panel_text_3),
        button::Status::Hovered => (t().panel_hover, t().panel_text_1),
        _ if active => (t().accent_glow, t().accent_text),
        _ => (t().panel_surface, t().panel_text_2),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: fg,
        border: Border { color: t().panel_border, width: crate::theme::s().border, radius: crate::theme::s().radius_small.into() },
        ..button::Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_grows_with_channels_and_presets_and_stays_on_screen() {
        let small = window_size(1, 0);
        assert!(small.width >= 340.0 && small.height >= 220.0);
        let four = window_size(4, 5);
        assert_eq!(four.width, 2.0 * PADDING + 4.0 * COLUMN_WIDTH + 3.0 * SPACING + 12.0);
        assert!(window_size(4, 10).height > four.height);
        let huge = window_size(40, 100);
        assert_eq!(huge, Size::new(1600.0, 900.0));
    }
}
