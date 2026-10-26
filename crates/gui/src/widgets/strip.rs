use iced::widget::{button, slider, text, Row};
use iced::Element;

use crate::Message;

pub fn input_strip(idx: usize, name: &str, gain_db: f32, muted: bool) -> Element<'static, Message> {
    let gain_norm = ((gain_db + 72.0) / 84.0).clamp(0.0, 1.0);
    let name = name.to_owned();

    Row::new()
        .spacing(10)
        .push(text(name))
        .push(
            slider(0.0..=1.0, gain_norm, move |v| {
                let db = v * 84.0 - 72.0;
                Message::GainChanged(idx, db)
            })
            .step(0.01),
        )
        .push(button(if muted { "Unmute" } else { "Mute" }).on_press(Message::MuteToggled(idx)))
        .into()
}

pub fn bus_strip(idx: usize, name: &str, gain_db: f32, muted: bool) -> Element<'static, Message> {
    input_strip(idx, name, gain_db, muted)
}
