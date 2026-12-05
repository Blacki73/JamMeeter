use iced::widget::{container};
use iced::{Alignment, Element, Font, Length};
use crate::theme::text;

/// dB-Anzeige unter dem Fader. Ohne `Shapes::fader_readout` bleibt die Zeile
/// leer, aber gleich hoch: Formen ändern keine Geometrie.
pub fn view<Message: 'static>(value: f32) -> Element<'static, Message> {
    let color = if crate::theme::s().fader_readout {
        crate::theme::t().text_1
    } else {
        iced::Color::TRANSPARENT
    };
    container(
        text(fmt_db(value))
            .font(Font::MONOSPACE)
            .size(11)
            .color(color),
    )
    .width(Length::Fill)
    .align_x(Alignment::Center)
    .into()
}

/// Entspricht der ursprünglichen TypeScript-Funktion fmtDb().
fn fmt_db(db: f32) -> String {
    if db == f32::NEG_INFINITY || db <= -71.0 {
        return "-∞".to_string();
    }

    format!("{:+.1}", db).trim_start_matches('+').to_string()
}