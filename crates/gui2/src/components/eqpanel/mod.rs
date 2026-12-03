//! EQ-Panel: Modal-Overlay wie das Original (EqPanel.svelte).
//! Scrim + Dialog; Canvas 396x180 mit response-Kurve und 4 Band-Handles.
//! Drag: Frequenz/Gain (Bänder dürfen sich nicht kreuzen), Wheel: Q,
//! Doppelklick: Band-Gain auf 0.

use std::time::{Duration, Instant};

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Border, Element, Length, Padding, Point, Rectangle, Renderer, Size, Theme};

use lm_protocol::{EqBand, EqBandKind, EqParams};

use crate::utils::eq::{freq_to_x, response_curve, x_to_freq, EQ_FMAX, EQ_FMIN};

const W: f32 = 396.0;
const H: f32 = 180.0;
const DB_RANGE: f32 = 18.0;
const GRID_FREQS: [f32; 8] = [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0];
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(350);
const HIT_RADIUS: f32 = 14.0;

/// Panel-Farben aus tokens.css (amber accent).
mod palette {
    use iced::Color;

    pub const BG_0: Color = Color { r: 0x0A as f32 / 255.0, g: 0x0B as f32 / 255.0, b: 0x0D as f32 / 255.0, a: 1.0 };
    pub const BG_2: Color = Color { r: 0x17 as f32 / 255.0, g: 0x18 as f32 / 255.0, b: 0x1D as f32 / 255.0, a: 1.0 };
    pub const BG_3: Color = Color { r: 0x1E as f32 / 255.0, g: 0x20 as f32 / 255.0, b: 0x26 as f32 / 255.0, a: 1.0 };
    pub const BG_4: Color = Color { r: 0x26 as f32 / 255.0, g: 0x29 as f32 / 255.0, b: 0x32 as f32 / 255.0, a: 1.0 };
    pub const BORDER_1: Color = Color { r: 0x34 as f32 / 255.0, g: 0x37 as f32 / 255.0, b: 0x3F as f32 / 255.0, a: 1.0 };
    pub const TEXT_1: Color = Color { r: 0xE8 as f32 / 255.0, g: 0xEA as f32 / 255.0, b: 0xED as f32 / 255.0, a: 1.0 };
    pub const TEXT_2: Color = Color { r: 0x9B as f32 / 255.0, g: 0xA1 as f32 / 255.0, b: 0xAB as f32 / 255.0, a: 1.0 };
    pub const TEXT_3: Color = Color { r: 0x5C as f32 / 255.0, g: 0x61 as f32 / 255.0, b: 0x6B as f32 / 255.0, a: 1.0 };
    pub const ACCENT: Color = Color { r: 0xFF as f32 / 255.0, g: 0xB0 as f32 / 255.0, b: 0x20 as f32 / 255.0, a: 1.0 };
    pub const ACCENT_GLOW: Color = Color { r: 0xFF as f32 / 255.0, g: 0xB0 as f32 / 255.0, b: 0x20 as f32 / 255.0, a: 0.14 };
    pub const WHITE_FAINT: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.05 };
    pub const WHITE_GRID: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 };
    pub const WHITE_FAINT3: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.03 };
}

/// Meldungen des EQ-Panels an die Anwendung.
#[derive(Debug, Clone, Copy)]
pub enum EqPanelMsg {
    /// Band ausgewählt (Canvas-Press oder Chip-Klick).
    Select(usize),
    /// Ziel-Frequenz und -Gain des gezogenen Bands (bereits clampiert).
    Drag(usize, f32, f32),
    /// Doppelklick: Gain dieses Bands auf 0.
    ResetBand(usize),
    /// Wheel am Band: neuer Q-Wert.
    WheelQ(usize, f32),
    Reset,
    ToggleEnabled,
    Close,
}

/// Defaults der vier user-facing Bänder (wie im Original-RESET).
pub fn band_defaults() -> [EqBand; 4] {
    [
        EqBand { kind: EqBandKind::LowShelf, freq_hz: 100.0, gain_db: 0.0, q: 0.7 },
        EqBand { kind: EqBandKind::Peak, freq_hz: 400.0, gain_db: 0.0, q: 1.0 },
        EqBand { kind: EqBandKind::Peak, freq_hz: 2500.0, gain_db: 0.0, q: 1.0 },
        EqBand { kind: EqBandKind::HighShelf, freq_hz: 8000.0, gain_db: 0.0, q: 0.7 },
    ]
}

/// Erstellt das Panel für einen Strip.
pub fn view<'a>(
    eq: &'a EqParams,
    strip_label: &str,
    selected: usize,
) -> Element<'a, EqPanelMsg> {
    let header = row![
        text("EQ").size(12),
        text(strip_label.to_string()).size(12).color(palette::TEXT_2),
        button(text("RESET").size(10))
            .padding(Padding::from([4, 10]))
            .style(enbtn_button(false))
            .on_press(EqPanelMsg::Reset),
        button(text(if eq.enabled { "ON" } else { "OFF" }).size(10))
            .padding(Padding::from([4, 10]))
            .style(enbtn_button(eq.enabled))
            .on_press(EqPanelMsg::ToggleEnabled),
        button(text("X").size(11).color(palette::TEXT_2))
            .padding(Padding::from([4, 8]))
            .style(enbtn_button(false))
            .on_press(EqPanelMsg::Close),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let canvas: Element<'static, EqPanelMsg> = Canvas::new(EqCanvas {
        bands: eq.bands.clone(),
        selected,
        enabled: eq.enabled,
    })
    .width(Length::Fixed(W))
    .height(Length::Fixed(H))
    .into();

    // Band-Chips
    let mut chips = row![].spacing(6);
    for i in 0..4 {
        let b = eq.bands[i];
        chips = chips.push(
            button(
                column![
                    text(kind_label(b.kind)).size(9).color(palette::TEXT_3),
                    text(chip_line(&b)).size(9),
                ]
                .spacing(2)
                .align_x(Alignment::Center),
            )
            .padding(Padding::from([6, 8]))
            .style(enbtn_button(selected == i))
            .on_press(EqPanelMsg::Select(i)),
        );
    }

    container(
        column![header, canvas, chips]
            .spacing(10)
            .padding(12)
            .width(Length::Fixed(420.0)),
    )
    .style(panel_style)
    .into()
}

fn kind_label(kind: EqBandKind) -> &'static str {
    match kind {
        EqBandKind::LowShelf => "LOW",
        EqBandKind::Peak => "PEAK",
        EqBandKind::HighShelf => "HIGH",
    }
}

fn fmt_freq(f: f32) -> String {
    if f >= 1000.0 {
        if f >= 10000.0 { format!("{:.0}k", f / 1000.0) } else { format!("{:.1}k", f / 1000.0) }
    } else {
        format!("{}", f.round() as i32)
    }
}

fn chip_line(b: &EqBand) -> String {
    let g = if b.gain_db > 0.0 { format!("+{:.1}", b.gain_db) } else { format!("{:.1}", b.gain_db) };
    format!("{}Hz {}dB Q{:.1}", fmt_freq(b.freq_hz), g, b.q)
}

fn panel_style(_t: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(palette::BG_2)),
        border: Border { color: palette::BORDER_1, width: 1.0, radius: 6.0.into() },
        text_color: Some(palette::TEXT_1),
        ..container::Style::default()
    }
}

fn enbtn_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(iced::Background::Color(if hovered && !active { palette::BG_4 } else { palette::BG_3 })),
            text_color: if active { palette::ACCENT } else { palette::TEXT_3 },
            border: Border {
                color: if active { palette::ACCENT } else { palette::BORDER_1 },
                width: 1.0,
                radius: 2.0.into(),
            },
            ..button::Style::default()
        }
    }
}

/// y-Position zu dB, relativ zur Canvas-Höhe.
fn y_for_db(db: f32, h: f32) -> f32 {
    h / 2.0 - (db / DB_RANGE) * (h / 2.0 - 8.0)
}

fn db_for_y(y: f32, h: f32) -> f32 {
    ((h / 2.0 - y) / (h / 2.0 - 8.0)) * DB_RANGE
}

struct EqCanvas {
    bands: Vec<EqBand>,
    selected: usize,
    enabled: bool,
}

#[derive(Default)]
struct CanvasState {
    dragging: Option<usize>,
    last_click: Option<Instant>,
}

impl canvas::Program<EqPanelMsg> for EqCanvas {
    type State = CanvasState;

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let size = bounds.size();

        frame.fill(&Path::rectangle(Point::ORIGIN, size), palette::BG_0);

        // Grid
        let grid_stroke = Stroke::default().with_color(palette::WHITE_FAINT).with_width(1.0);
        for f in GRID_FREQS {
            let x = freq_to_x(f, size.width).round() + 0.5;
            frame.stroke(&Path::line(Point::new(x, 0.0), Point::new(x, size.height)), grid_stroke);
        }
        for db in [-12.0, -6.0, 6.0, 12.0] {
            let y = y_for_db(db, size.height).round() + 0.5;
            frame.stroke(&Path::line(Point::new(0.0, y), Point::new(size.width, y)), grid_stroke);
        }
        let y0 = y_for_db(0.0, size.height).round() + 0.5;
        frame.stroke(
            &Path::line(Point::new(0.0, y0), Point::new(size.width, y0)),
            Stroke::default().with_color(palette::WHITE_GRID).with_width(1.0),
        );

        // Frequenz-Labels
        for f in [100.0, 1000.0, 10000.0] {
            frame.fill_text(canvas::Text {
                content: fmt_freq(f),
                size: iced::Pixels(8.0),
                color: palette::TEXT_3,
                position: Point::new(freq_to_x(f, size.width) + 3.0, size.height - 12.0),
                ..canvas::Text::default()
            });
        }

        // Response-Kurve
        let curve = response_curve(&self.bands, 160);
        let fill_path = Path::new(|p| {
            for (i, (f, db)) in curve.iter().enumerate() {
                let x = freq_to_x(*f, size.width);
                let y = y_for_db(db.clamp(-DB_RANGE, DB_RANGE), size.height);
                if i == 0 { p.move_to(Point::new(x, y)); } else { p.line_to(Point::new(x, y)); }
            }
            p.line_to(Point::new(size.width, y_for_db(0.0, size.height)));
            p.line_to(Point::new(0.0, y_for_db(0.0, size.height)));
            p.close();
        });
        frame.fill(&fill_path, if self.enabled { palette::ACCENT_GLOW } else { palette::WHITE_FAINT3 });

        let line_path = Path::new(|p| {
            for (i, (f, db)) in curve.iter().enumerate() {
                let x = freq_to_x(*f, size.width);
                let y = y_for_db(db.clamp(-DB_RANGE, DB_RANGE), size.height);
                if i == 0 { p.move_to(Point::new(x, y)); } else { p.line_to(Point::new(x, y)); }
            }
        });
        frame.stroke(
            &line_path,
            Stroke::default().with_color(if self.enabled { palette::ACCENT } else { palette::TEXT_3 }).with_width(2.0),
        );

        // Band-Handles
        for i in 0..4 {
            let b = match self.bands.get(i) { Some(b) => *b, None => continue };
            let x = freq_to_x(b.freq_hz, size.width);
            let y = y_for_db(b.gain_db.clamp(-DB_RANGE, DB_RANGE), size.height);
            let center = Point::new(x, y);
            let r = if i == self.selected { 6.0 } else { 5.0 };
            let handle = Path::circle(center, r);
            frame.fill(&handle, palette::BG_2);
            frame.stroke(
                &handle,
                Stroke::default().with_color(if self.enabled { palette::ACCENT } else { palette::TEXT_2 }).with_width(2.0),
            );
            if i == self.selected {
                frame.stroke(
                    &Path::circle(center, 9.0),
                    Stroke::default().with_color(palette::ACCENT_GLOW).with_width(3.0),
                );
            }
        }

        vec![frame.into_geometry()]
    }

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<EqPanelMsg>> {
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(pos) = cursor.position_in(bounds) else { return None };
                let Some(hit) = band_at(&self.bands, pos, bounds.size()) else { return None };
                let now = Instant::now();
                if state.last_click.is_some_and(|last| now.duration_since(last) <= DOUBLE_CLICK_TIME) {
                    state.last_click = None;
                    state.dragging = None;
                    return Some(canvas::Action::publish(EqPanelMsg::ResetBand(hit)).and_capture());
                }
                state.last_click = Some(now);
                state.dragging = Some(hit);
                Some(canvas::Action::publish(EqPanelMsg::Select(hit)).and_capture())
            }

            // Nur einen eigenen Drag beenden/einfangen – sonst verschluckt der
            // Canvas das Loslassen und nachfolgende Buttons lösen nie aus
            // (siehe BUG-001/BUG-002).
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.dragging.is_some() =>
            {
                state.dragging = None;
                Some(canvas::Action::capture())
            }

            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let Some(i) = state.dragging else { return Some(canvas::Action::capture()) };
                let Some(pos) = cursor.position_in(bounds) else { return Some(canvas::Action::capture()) };
                let size = bounds.size();
                // Bänder dürfen sich nicht kreuzen: zwischen den Nachbarn.
                let lo = if i > 0 { self.bands[i - 1].freq_hz * 1.1 } else { EQ_FMIN };
                let hi = if i < 3 { self.bands[i + 1].freq_hz / 1.1 } else { EQ_FMAX };
                let lo = lo.max(EQ_FMIN);
                let hi = hi.max(lo).min(EQ_FMAX);
                let freq = x_to_freq(pos.x, size.width).clamp(lo, hi).round();
                let gain = (db_for_y(pos.y, size.height).clamp(-DB_RANGE, DB_RANGE) * 10.0).round() / 10.0;
                Some(canvas::Action::publish(EqPanelMsg::Drag(i, freq, gain)).and_capture())
            }

            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let Some(pos) = cursor.position_in(bounds) else { return None };
                let size = bounds.size();
                let Some(hit) = band_at(&self.bands, pos, size).or(Some(self.selected)) else { return None };
                let Some(b) = self.bands.get(hit) else { return None };
                let b = *b;
                let y = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => {
                        if *y > 0.0 { 1.0 } else if *y < 0.0 { -1.0 } else { 0.0 }
                    }
                };
                if y == 0.0 { return Some(canvas::Action::capture()); }
                let q = (b.q * if y > 0.0 { 1.15 } else { 1.0 / 1.15 }).clamp(0.1, 10.0);
                let q = (q * 100.0).round() / 100.0;
                Some(canvas::Action::publish(EqPanelMsg::WheelQ(hit, q)).and_capture())
            }

            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

fn band_at(bands: &[EqBand], pos: Point, size: Size) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut best_dist = HIT_RADIUS;
    for i in 0..4 {
        let b = match bands.get(i) { Some(b) => *b, None => continue };
        let dx = freq_to_x(b.freq_hz, size.width) - pos.x;
        let dy = y_for_db(b.gain_db.clamp(-DB_RANGE, DB_RANGE), size.height) - pos.y;
        let d = (dx * dx + dy * dy).sqrt();
        if d < best_dist {
            best_dist = d;
            best = Some(i);
        }
    }
    best
}
