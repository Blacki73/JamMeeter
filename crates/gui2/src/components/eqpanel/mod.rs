//! EQ-Panel: Modal-Overlay. Canvas mit Live-Analyse (vor/nach dem EQ),
//! Response-Kurve und 11 Band-Handles (`EQ_USER_BANDS`), darunter die
//! Band-Chips (nach Frequenz sortiert) und der Preamp-Regler.
//! Drag: Frequenz/Gain, Wheel: Q, Doppelklick: Band-Gain auf 0.

use std::time::{Duration, Instant};

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{button, column, container, pick_list, row, slider, space, text};
use iced::{Alignment, Border, Element, Length, Padding, Point, Rectangle, Renderer, Size, Theme};

use lm_protocol::{spectrum_freq, EqBand, EqBandKind, EqParams, EQ_PREAMP_MAX_DB, EQ_PREAMP_MIN_DB, EQ_USER_BANDS};

use crate::utils::eq::{freq_to_x, response_curve, x_to_freq, EQ_FMAX, EQ_FMIN};
use crate::utils::eq_presets::EqPreset;

const W: f32 = 736.0;
const H: f32 = 240.0;
/// Panelbreite = Canvas + Innenabstand.
const PANEL_W: f32 = W + 24.0;
/// Skala der Analyse: 0 dBFS oben, SPECTRUM_FLOOR unten.
const SPECTRUM_FLOOR: f32 = -90.0;
const DB_RANGE: f32 = 18.0;
const GRID_FREQS: [f32; 9] = [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0];
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(350);
const HIT_RADIUS: f32 = 14.0;

/// Panel-Farben (Werte des früheren tokens.css, Akzent amber).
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
    /// Analyse vor dem EQ: blasses Grau.
    pub const SPEC_PRE: Color = Color { r: 0.61, g: 0.63, b: 0.67, a: 0.16 };
    /// Analyse nach dem EQ: Meter-Grün (Meter-Grün der Pegelanzeigen).
    pub const SPEC_POST: Color = Color { r: 0x2B as f32 / 255.0, g: 0xD9 as f32 / 255.0, b: 0x6A as f32 / 255.0, a: 0.75 };
    pub const SPEC_POST_FILL: Color = Color { r: 0x2B as f32 / 255.0, g: 0xD9 as f32 / 255.0, b: 0x6A as f32 / 255.0, a: 0.10 };
}

/// Live-Analyse für das Panel (bereits geglättet), je `SPECTRUM_POINTS` dBFS.
#[derive(Debug, Clone, Default)]
pub struct SpectrumView {
    pub pre: Vec<f32>,
    pub post: Vec<f32>,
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
    /// Preamp in dB (Regler).
    Preamp(f32),
    /// Preset aus dem Dropdown gewählt.
    Preset(EqPreset),
    Reset,
    ToggleEnabled,
    Close,
}

/// Bandindizes des Panels, nach Frequenz sortiert (Chip-Reihenfolge).
fn bands_by_freq(bands: &[EqBand]) -> Vec<usize> {
    let mut idx: Vec<usize> = EQ_USER_BANDS.iter().copied().filter(|&i| i < bands.len()).collect();
    idx.sort_by(|&a, &b| bands[a].freq_hz.total_cmp(&bands[b].freq_hz));
    idx
}

/// Erstellt das Panel für einen Strip.
pub fn view<'a>(
    eq: &'a EqParams,
    strip_label: &str,
    selected: usize,
    spectrum: Option<&SpectrumView>,
) -> Element<'a, EqPanelMsg> {
    let header = row![
        text("EQ").size(12),
        text(strip_label.to_string()).size(12).color(palette::TEXT_2),
        space().width(Length::Fill),
        button(text("RESET").size(10))
            .padding(Padding::from([4, 10]))
            .style(enbtn_button(false))
            .on_press(EqPanelMsg::Reset),
        button(text(if eq.enabled { "ON" } else { "OFF" }).size(10))
            .padding(Padding::from([4, 10]))
            .style(enbtn_button(eq.enabled))
            .on_press(EqPanelMsg::ToggleEnabled),
        button(text("×").size(12).color(palette::TEXT_2))
            .padding(Padding::from([2, 8]))
            .style(enbtn_button(false))
            .on_press(EqPanelMsg::Close),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // Preset-Auswahl über der Kurve; „Manual“, sobald die Bänder zu keinem
    // Preset passen.
    let presets = row![
        text("PRESET").size(10).color(palette::TEXT_2),
        pick_list(EqPreset::ALL, Some(EqPreset::detect(eq)), EqPanelMsg::Preset)
            .text_size(11)
            .padding([3, 8])
            .width(Length::Fixed(150.0)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let canvas: Element<'static, EqPanelMsg> = Canvas::new(EqCanvas {
        bands: eq.bands.clone(),
        selected,
        enabled: eq.enabled,
        preamp_db: eq.preamp_db,
        spectrum: spectrum.cloned(),
    })
    .width(Length::Fixed(W))
    .height(Length::Fixed(H))
    .into();

    // Band-Chips, nach Frequenz sortiert
    let mut chips = row![].spacing(4);
    for i in bands_by_freq(&eq.bands) {
        let b = eq.bands[i];
        chips = chips.push(
            button(
                column![
                    text(kind_label(b.kind)).size(8).color(palette::TEXT_3),
                    text(format!("{} Hz", fmt_freq(b.freq_hz))).size(9),
                    text(fmt_gain(b.gain_db)).size(9).color(if b.gain_db == 0.0 { palette::TEXT_3 } else { palette::TEXT_1 }),
                ]
                .spacing(1)
                .width(Length::Fill)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([5, 2]))
            .style(enbtn_button(selected == i))
            .on_press(EqPanelMsg::Select(i)),
        );
    }

    // Details des gewählten Bands + Preamp
    let detail = eq
        .bands
        .get(selected)
        .map(|b| format!("{}  {} Hz  {} dB  Q {:.2}", kind_label(b.kind), fmt_freq(b.freq_hz), fmt_gain(b.gain_db), b.q))
        .unwrap_or_default();
    let preamp = row![
        text("PREAMP").size(10).color(palette::TEXT_2),
        slider(EQ_PREAMP_MIN_DB..=EQ_PREAMP_MAX_DB, eq.preamp_db, EqPanelMsg::Preamp)
            .step(0.5_f32)
            .default(0.0_f32)
            .width(Length::Fixed(220.0))
            .style(preamp_style),
        text(format!("{} dB", fmt_gain(eq.preamp_db))).size(10).width(Length::Fixed(52.0)),
        space().width(Length::Fill),
        text(detail).size(10).color(palette::TEXT_2),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let legend = row![
        text("■").size(9).color(palette::TEXT_3),
        text("vor EQ").size(9).color(palette::TEXT_3),
        text("■").size(9).color(palette::SPEC_POST),
        text("nach EQ").size(9).color(palette::TEXT_3),
        space().width(Length::Fill),
        text("Ziehen: Frequenz/Pegel · Mausrad: Güte · Doppelklick: 0 dB").size(9).color(palette::TEXT_3),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    container(
        column![header, presets, canvas, legend, chips, preamp]
            .spacing(10)
            .padding(12)
            .width(Length::Fixed(PANEL_W)),
    )
    .style(panel_style)
    .into()
}

fn fmt_gain(db: f32) -> String {
    if db > 0.0 { format!("+{db:.1}") } else { format!("{db:.1}") }
}

fn preamp_style(_t: &Theme, status: slider::Status) -> slider::Style {
    let hover = !matches!(status, slider::Status::Active);
    slider::Style {
        rail: slider::Rail {
            backgrounds: (iced::Background::Color(palette::ACCENT), iced::Background::Color(palette::BG_4)),
            width: 3.0,
            border: Border { radius: 1.5.into(), ..Border::default() },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Rectangle { width: 8, border_radius: 2.0.into() },
            background: iced::Background::Color(if hover { palette::TEXT_1 } else { palette::TEXT_2 }),
            border_width: 0.0,
            border_color: iced::Color::TRANSPARENT,
        },
    }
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
    preamp_db: f32,
    spectrum: Option<SpectrumView>,
}

/// y-Position eines dBFS-Werts der Analyse.
fn y_for_spectrum(db: f32, h: f32) -> f32 {
    (db.clamp(SPECTRUM_FLOOR, 0.0) / SPECTRUM_FLOOR) * h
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

        // Live-Analyse hinter der Kurve: vor dem EQ als graue Fläche, nach
        // dem EQ als grüne Linie mit leichter Füllung.
        if let Some(spec) = &self.spectrum {
            let path = |values: &[f32], close: bool| {
                Path::new(|p| {
                    for (i, &db) in values.iter().enumerate() {
                        let pt = Point::new(freq_to_x(spectrum_freq(i), size.width), y_for_spectrum(db, size.height));
                        if i == 0 { p.move_to(pt) } else { p.line_to(pt) }
                    }
                    if close {
                        let last = freq_to_x(spectrum_freq(values.len().saturating_sub(1)), size.width);
                        p.line_to(Point::new(last, size.height));
                        p.line_to(Point::new(freq_to_x(spectrum_freq(0), size.width), size.height));
                        p.close();
                    }
                })
            };
            if !spec.pre.is_empty() {
                frame.fill(&path(&spec.pre, true), palette::SPEC_PRE);
            }
            if !spec.post.is_empty() {
                frame.fill(&path(&spec.post, true), palette::SPEC_POST_FILL);
                frame.stroke(&path(&spec.post, false), Stroke::default().with_color(palette::SPEC_POST).with_width(1.0));
            }
            for db in [-20.0, -40.0, -60.0] {
                frame.fill_text(canvas::Text {
                    content: format!("{db:.0}"),
                    size: iced::Pixels(8.0),
                    color: palette::TEXT_3,
                    position: Point::new(size.width - 18.0, y_for_spectrum(db, size.height) - 10.0),
                    ..canvas::Text::default()
                });
            }
        }

        // Frequenz-Labels
        for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
            frame.fill_text(canvas::Text {
                content: fmt_freq(f),
                size: iced::Pixels(8.0),
                color: palette::TEXT_3,
                position: Point::new(freq_to_x(f, size.width) + 3.0, size.height - 12.0),
                ..canvas::Text::default()
            });
        }

        // Response-Kurve
        let mut curve = response_curve(&self.bands, 200);
        for (_, db) in curve.iter_mut() {
            *db += self.preamp_db;
        }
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
        for i in EQ_USER_BANDS {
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
                // Parametrisch: Bänder dürfen sich überholen (die Chips
                // sortieren sich nach Frequenz).
                let freq = x_to_freq(pos.x, size.width).clamp(EQ_FMIN, EQ_FMAX).round();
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
    for i in EQ_USER_BANDS {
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
