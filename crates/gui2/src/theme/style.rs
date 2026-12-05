//! Stil-Hüllen, die den Formsatz (`Shapes`) auf die Stile der Komponenten
//! anwenden. Im Standard (`SHAPES_DEFAULT`) geben sie den Stil unverändert
//! zurück; die Komponenten behalten ihre ganze Logik (aktiv, Hover, Farben).

use iced::widget::{button, container};
use iced::{Background, Border, Color, Element, Padding, Theme};

use super::tokens::{contrast, mix, Tokens};
use super::{label, s, t, ButtonStyle, HeaderStyle, Shapes};

/// Hülle für den Stil eines Bedienknopfs: `.style(filled(mein_stil))`.
pub fn filled<F>(style: F) -> impl Fn(&Theme, button::Status) -> button::Style
where
    F: Fn(&Theme, button::Status) -> button::Style,
{
    move |theme, status| apply(style(theme, status), status, s(), t(), true)
}

/// Wie `filled`, aber nie als Pille: für hohe, mehrzeilige Knöpfe (die
/// Bandkacheln des EQ), die als Pille zu Ovalen würden.
pub fn filled_block<F>(style: F) -> impl Fn(&Theme, button::Status) -> button::Style
where
    F: Fn(&Theme, button::Status) -> button::Style,
{
    move |theme, status| apply(style(theme, status), status, s(), t(), false)
}

/// Formt einen fertigen Knopfstil nach `shapes` um.
fn apply(mut style: button::Style, status: button::Status, shapes: &Shapes, t: &Tokens, pill_ok: bool) -> button::Style {
    if shapes.pill && pill_ok {
        // iced begrenzt den Radius auf die halbe Höhe: eine Pille.
        style.border.radius = 1000.0.into();
    }
    if shapes.button == ButtonStyle::Outline {
        return style;
    }
    let background = match style.background {
        Some(Background::Color(c)) => c,
        _ => Color::TRANSPARENT,
    };
    // Die Randfarbe zählt auch, wenn das Theme die Randstärke auf 0 setzt.
    let mut fill = if style.border.color.a > 0.0 { style.border.color } else { background };
    match status {
        button::Status::Hovered | button::Status::Pressed => fill = mix(fill, t.ink, 0.18),
        button::Status::Disabled => fill.a *= 0.4,
        button::Status::Active => {}
    }
    let (dark, light) = (t.text_on_color, t.text_1);
    let mut text = if contrast(dark, fill) >= contrast(light, fill) { dark } else { light };
    text.a = style.text_color.a.min(if matches!(status, button::Status::Disabled) { 0.6 } else { 1.0 });
    style.background = Some(Background::Color(fill));
    style.text_color = text;
    style.border.width = 0.0;
    style
}

/// Farbe für den Text *in* einem Bedienknopf: im Outline-Stil die
/// gewünschte, bei `Filled` keine (dann wählt `filled` sie passend zur
/// Füllung). Mit `Text::color_maybe`.
pub fn label_color(color: Color) -> Option<Color> {
    (s().button == ButtonStyle::Outline).then_some(color)
}

/// Titel eines Dialogs (EQ, DYNAMICS, EFFECTS, UPMIX, SETTINGS).
/// `HeaderStyle::Line`: der Text wie bisher; `Bar`: der Text dunkel in einem
/// Balken der Akzentfarbe mit gerundeter linker Kappe.
pub fn title<'a, M: 'a>(caption: &'static str, color: Option<Color>) -> Element<'a, M> {
    match s().header {
        HeaderStyle::Line => {
            let text = label(caption).size(12);
            match color {
                Some(c) => text.color(c).into(),
                None => text.into(),
            }
        }
        HeaderStyle::Bar => container(label(caption).size(12).color(t().text_on_color))
            .padding(Padding::from([1, 10]))
            .style(|_t: &Theme| container::Style {
                background: Some(Background::Color(t().accent)),
                border: Border {
                    radius: iced::border::Radius::default().top_left(1000.0).bottom_left(1000.0),
                    ..Border::default()
                },
                ..container::Style::default()
            })
            .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DARK_AMBER, SHAPES_DEFAULT};

    fn outline(active: bool) -> button::Style {
        let t = &DARK_AMBER;
        button::Style {
            background: Some(Background::Color(if active { t.control_glow } else { t.surface })),
            text_color: if active { t.control } else { t.text_3 },
            border: Border { color: if active { t.control } else { t.border }, width: 1.0, radius: 2.0.into() },
            ..button::Style::default()
        }
    }

    #[test]
    fn default_shapes_leave_the_style_alone() {
        for status in [button::Status::Active, button::Status::Hovered, button::Status::Disabled] {
            for active in [false, true] {
                assert_eq!(apply(outline(active), status, &SHAPES_DEFAULT, &DARK_AMBER, true), outline(active));
            }
        }
    }

    #[test]
    fn filled_uses_the_border_color_and_the_better_text() {
        let shapes = Shapes { button: ButtonStyle::Filled, pill: true, ..SHAPES_DEFAULT };
        let on = apply(outline(true), button::Status::Active, &shapes, &DARK_AMBER, true);
        assert_eq!(on.background, Some(Background::Color(DARK_AMBER.control)));
        assert_eq!(on.text_color, DARK_AMBER.text_on_color, "dark text on the light blue");
        assert_eq!(on.border.width, 0.0);
        assert_eq!(on.border.radius, 1000.0.into());
        let off = apply(outline(false), button::Status::Active, &shapes, &DARK_AMBER, true);
        assert_eq!(off.background, Some(Background::Color(DARK_AMBER.border)));
        assert_eq!(off.text_color, DARK_AMBER.text_1, "light text on the dark gray");
        let hover = apply(outline(false), button::Status::Hovered, &shapes, &DARK_AMBER, true);
        assert_ne!(hover.background, off.background);
        let borderless = Shapes { border: 0.0, ..shapes };
        let mut thin = outline(true);
        thin.border.width = 0.0;
        let on0 = apply(thin, button::Status::Active, &borderless, &DARK_AMBER, true);
        assert_eq!(on0.background, Some(Background::Color(DARK_AMBER.control)), "border width 0 keeps the color");
        let block = apply(outline(true), button::Status::Active, &shapes, &DARK_AMBER, false);
        assert_eq!(block.border.radius, 2.0.into(), "blocks never become pills");
    }
}
