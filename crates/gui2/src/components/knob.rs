use std::time::{Duration, Instant};

use iced::keyboard::{self, key};
use iced::mouse;
use iced::widget::canvas::{Frame, Geometry, Path, Program, Stroke};
use iced::widget::{button, canvas, column, text};
use iced::{Alignment, Color, Element, Length, Point, Rectangle, Renderer, Theme};

const KNOB_SIZE: f32 = 28.0;
const KNOB_RADIUS: f32 = 8.5;
const ARC_RADIUS: f32 = 12.0;
const START_ANGLE: f32 = -135.0;
const SWEEP_ANGLE: f32 = 270.0;
const DRAG_PIXELS: f32 = 150.0;
const WHEEL_STEP: f32 = 0.025;
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(350);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobId {
    Gate,
    Compressor,
    Limiter,
}

#[derive(Debug, Clone)]
pub enum KnobMessage {
    ValueChanged { id: KnobId, value: f32 },
    EnabledChanged { id: KnobId, enabled: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taper {
    Linear,
    Log,
}

#[derive(Debug, Clone, Copy)]
pub struct KnobColors {
    pub track: Color,
    pub accent: Color,
    pub bypassed: Color,
    pub body: Color,
    pub border: Color,
    pub pointer: Color,
}

impl Default for KnobColors {
    fn default() -> Self {
        Self {
            track: Color::from_rgb8(65, 65, 73),
            accent: Color::from_rgb8(105, 160, 255),
            bypassed: Color::from_rgb8(145, 145, 153),
            body: Color::from_rgb8(42, 42, 48),
            border: Color::from_rgb8(65, 65, 73),
            pointer: Color::from_rgb8(225, 225, 230),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct KnobState {
    dragging: bool,
    last_y: f32,
    last_click: Option<Instant>,
}

impl Default for KnobState {
    fn default() -> Self {
        Self {
            dragging: false,
            last_y: 0.0,
            last_click: None,
        }
    }
}

/// Controlled native equivalent of Knob.svelte.
///
/// The parent owns `value` and `enabled`.
/// Function pointers construct the corresponding Iced messages.
pub struct Knob<Message> {
    id: KnobId,
    label: String,
    min: f32,
    max: f32,
    value: f32,
    default_value: f32,
    enabled: Option<bool>,
    taper: Taper,
    format: fn(f32) -> String,
    onchange: fn(f32) -> Message,
    onenabledchange: Option<fn(bool) -> Message>,
    colors: KnobColors,
}

impl<Message: Clone + 'static> Knob<Message> {
    pub fn new(
        id: KnobId,
        label: impl Into<String>,
        min: f32,
        max: f32,
        value: f32,
        default_value: f32,
        onchange: fn(f32) -> Message,
    ) -> Self {
        assert!(min.is_finite() && max.is_finite() && min < max);
        assert!(value.is_finite() && default_value.is_finite());

        Self {
            id,
            label: label.into(),
            min,
            max,
            value: value.clamp(min, max),
            default_value: default_value.clamp(min, max),
            enabled: None,
            taper: Taper::Linear,
            format: |v| format!("{v:.1} dB"),
            onchange,
            onenabledchange: None,
            colors: KnobColors::default(),
        }
    }

    pub fn taper(mut self, taper: Taper) -> Self {
        if taper == Taper::Log {
            assert!(self.min > 0.0, "Logarithmic taper requires min > 0");
        }

        self.taper = taper;
        self
    }

    pub fn format(mut self, format: fn(f32) -> String) -> Self {
        self.format = format;
        self
    }

    pub fn bypass(mut self, enabled: bool, onenabledchange: fn(bool) -> Message) -> Self {
        self.enabled = Some(enabled);
        self.onenabledchange = Some(onenabledchange);
        self
    }

    pub fn colors(mut self, colors: KnobColors) -> Self {
        self.colors = colors;
        self
    }

    fn to_t(&self, value: f32) -> f32 {
        match self.taper {
            Taper::Linear => (value - self.min) / (self.max - self.min),
            Taper::Log => (value / self.min).ln() / (self.max / self.min).ln(),
        }
    }

    fn from_t(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);

        match self.taper {
            Taper::Linear => self.min + (self.max - self.min) * t,
            Taper::Log => self.min * (self.max / self.min).powf(t),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let bypassed = self.enabled == Some(false);

        let knob = canvas(KnobCanvas {
            id: self.id,
            t: self.to_t(self.value).clamp(0.0, 1.0),
            bypassed,
            min: self.min,
            max: self.max,
            taper: self.taper,
            colors: self.colors,
            onchange: self.onchange,
            default_t: self.to_t(self.default_value),
        })
        .width(Length::Fixed(KNOB_SIZE))
        .height(Length::Fixed(KNOB_SIZE));

        let label = if let Some(onenabledchange) = self.onenabledchange {
            let label_text = self.label.clone();

            button(text(label_text).size(10))
                .padding([0, 3])
                .on_press(onenabledchange(!self.enabled.unwrap_or(true)))
                .style(move |theme: &Theme, status| {
                    let palette = theme.palette();

                    let color = if bypassed {
                        palette.text
                    } else {
                        self.colors.accent
                    };

                    let background = match status {
                        button::Status::Hovered => {
                            Some(iced::Background::Color(Color::from_rgb8(55, 55, 63)))
                        }
                        _ => None,
                    };

                    button::Style {
                        background,
                        text_color: color,
                        border: iced::Border {
                            radius: 2.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                })
                .into()
        } else {
            text((self.format)(self.value)).size(10).into()
        };

        column![knob, label]
            .width(Length::Fixed(34.0))
            .align_x(Alignment::Center)
            .spacing(2)
            .into()
    }

}

fn from_t(t: f32, min: f32, max: f32, taper: Taper) -> f32 {
    let t = t.clamp(0.0, 1.0);

    match taper {
        Taper::Linear => min + (max - min) * t,
        Taper::Log => min * (max / min).powf(t),
    }
}

struct KnobCanvas<Message> {
    /// Identität des Knobs; der Elternbaustein erzeugt die Botschaft selbst.
    #[allow(dead_code)]
    id: KnobId,
    t: f32,
    min: f32,
    max: f32,
    taper: Taper,
    bypassed: bool,
    colors: KnobColors,
    onchange: fn(f32) -> Message,
    default_t: f32,
}

impl<Message: Clone> Program<Message> for KnobCanvas<Message> {
    type State = KnobState;

    fn draw(
        &self,
        _state: &Self::State,
        _renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(_renderer, bounds.size());
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);

        let track = arc_path(center, ARC_RADIUS, START_ANGLE, START_ANGLE + SWEEP_ANGLE);

        frame.stroke(
            &track,
            Stroke::default()
                .with_color(self.colors.track)
                .with_width(2.0),
        );

        let angle = START_ANGLE + SWEEP_ANGLE * self.t.clamp(0.0, 1.0);

        if self.t > 0.004 {
            let value_arc = arc_path(center, ARC_RADIUS, START_ANGLE, angle);

            frame.stroke(
                &value_arc,
                Stroke::default()
                    .with_color(if self.bypassed {
                        self.colors.bypassed
                    } else {
                        self.colors.accent
                    })
                    .with_width(2.0),
            );
        }

        let body = Path::circle(center, KNOB_RADIUS);
        frame.fill(&body, self.colors.body);
        frame.stroke(
            &body,
            Stroke::default()
                .with_color(self.colors.border)
                .with_width(1.0),
        );

        let pointer_start = polar(center, 2.5, angle);
        let pointer_end = polar(center, 7.0, angle);

        frame.stroke(
            &Path::line(pointer_start, pointer_end),
            Stroke::default()
                .with_color(self.colors.pointer)
                .with_width(2.0)
                .with_line_cap(iced::widget::canvas::LineCap::Round),
        );

        vec![frame.into_geometry()]
    }

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (canvas::event::Status, Option<Message>) {
        let cursor_position = cursor.position_in(bounds);

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if cursor_position.is_some() =>
            {
                let Some(position) = cursor_position else {
                    return (canvas::event::Status::Ignored, None);
                };

                let now = Instant::now();

                // Doppelklick: auf den Standardwert zurücksetzen.
                if state
                    .last_click
                    .is_some_and(|last| now.duration_since(last) <= DOUBLE_CLICK_TIME)
                {
                    state.last_click = None;
                    state.dragging = false;

                    return (
                        canvas::event::Status::Captured,
                        Some((self.onchange)(from_t(
                            self.default_t,
                            self.min,
                            self.max,
                            self.taper,
                        ))),
                    );
                }

                state.last_click = Some(now);
                state.dragging = true;
                state.last_y = position.y;

                (canvas::event::Status::Captured, None)
            }

            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.dragging = false;
                (canvas::event::Status::Captured, None)
            }

            canvas::Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                let y = position.y;
                let delta = (state.last_y - y) / DRAG_PIXELS;
                state.last_y = y;

                let next = (self.t + delta).clamp(0.0, 1.0);

                (
                    canvas::event::Status::Captured,
                    Some((self.onchange)(from_t(
                        next,
                        self.min,
                        self.max,
                        self.taper,
                    ))),
                )
            }

            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta })
                if cursor_position.is_some() =>
            {
                let amount = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                };

                let next = (self.t + amount * WHEEL_STEP).clamp(0.0, 1.0);

                (
                    canvas::event::Status::Captured,
                    Some((self.onchange)(from_t(
                        next,
                        self.min,
                        self.max,
                        self.taper,
                    ))),
                )
            }

            canvas::Event::Keyboard(keyboard::Event::KeyPressed {
                key: key::Key::Named(key::Named::ArrowUp),
                modifiers,
                ..
            }) => {
                let step = if modifiers.shift() { 0.002 } else { 0.02 };
                let next = (self.t + step).clamp(0.0, 1.0);

                (
                    canvas::event::Status::Captured,
                    Some((self.onchange)(from_t(
                        next,
                        self.min,
                        self.max,
                        self.taper,
                    ))),
                )
            }

            canvas::Event::Keyboard(keyboard::Event::KeyPressed {
                key: key::Key::Named(key::Named::ArrowDown),
                modifiers,
                ..
            }) => {
                let step = if modifiers.shift() { 0.002 } else { 0.02 };
                let next = (self.t - step).clamp(0.0, 1.0);

                (
                    canvas::event::Status::Captured,
                    Some((self.onchange)(from_t(
                        next,
                        self.min,
                        self.max,
                        self.taper,
                    ))),
                )
            }

            _ => (canvas::event::Status::Ignored, None),
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging {
            mouse::Interaction::ResizingVertically
        } else {
            mouse::Interaction::Grab
        }
    }
}

fn polar(center: Point, radius: f32, degrees: f32) -> Point {
    let radians = (degrees - 90.0).to_radians();

    Point::new(
        center.x + radius * radians.cos(),
        center.y + radius * radians.sin(),
    )
}

fn arc_path(center: Point, radius: f32, start: f32, end: f32) -> Path {
    Path::new(|builder| {
        let steps = ((end - start).abs() / 4.0).ceil() as usize;

        for i in 0..=steps {
            let angle = start + (end - start) * i as f32 / steps.max(1) as f32;
            let point = polar(center, radius, angle);

            if i == 0 {
                builder.move_to(point);
            } else {
                builder.line_to(point);
            }
        }
    })
}
