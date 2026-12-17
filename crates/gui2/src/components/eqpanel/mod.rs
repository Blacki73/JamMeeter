//! EQ-Panel: Modal-Overlay. Canvas mit Live-Analyse (vor/nach dem EQ),
//! Response-Kurve und 11 Band-Handles (`EQ_USER_BANDS`), darunter die
//! Band-Chips (nach Frequenz sortiert) und der Preamp-Regler.
//! Drag: Frequenz/Gain, Wheel: Q, Doppelklick: Band-Gain auf 0.

use crate::theme::{t, alpha};
use std::time::{Duration, Instant};

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{button, column, container, pick_list, row, slider, space};
use iced::{Alignment, Border, Element, Length, Padding, Point, Rectangle, Renderer, Size, Theme};

use lm_protocol::{spectrum_freq, EqBand, EqBandKind, EqParams, EQ_PREAMP_MAX_DB, EQ_PREAMP_MIN_DB, EQ_USER_BANDS};

use crate::utils::eq::{freq_to_x, response_curve, x_to_freq, EQ_FMAX, EQ_FMIN};
use crate::utils::eq_presets::EqPreset;
use crate::theme::{label, text};
use lm_i18n::tr;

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
        crate::theme::style::title("EQ", None),
        text(strip_label.to_string()).size(12).color(t().panel_text_2),
        space().width(Length::Fill),
        button(label("RESET").size(10))
            .padding(Padding::from([4, 10]))
            .style(crate::theme::style::filled(enbtn_button(false)))
            .on_press(EqPanelMsg::Reset),
        button(text(if eq.enabled { "ON" } else { "OFF" }).size(10))
            .padding(Padding::from([4, 10]))
            .style(crate::theme::style::filled(enbtn_button(eq.enabled)))
            .on_press(EqPanelMsg::ToggleEnabled),
        button(label("×").size(12).color_maybe(crate::theme::style::label_color(t().panel_text_2)))
            .padding(Padding::from([2, 8]))
            .style(crate::theme::style::filled(enbtn_button(false)))
            .on_press(EqPanelMsg::Close),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // Preset-Auswahl über der Kurve; „Manual“, sobald die Bänder zu keinem
    // Preset passen.
    let presets = row![
        label("PRESET").size(10).color(t().panel_text_2),
        pick_list(EqPreset::ALL, Some(EqPreset::detect(eq)), EqPanelMsg::Preset).font(crate::theme::font_or_default())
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
                    text(kind_label(b.kind)).size(8).color_maybe(crate::theme::style::label_color(t().panel_text_3)),
                    text(format!("{} Hz", fmt_freq(b.freq_hz))).size(9),
                    text(fmt_gain(b.gain_db)).size(9).color_maybe(crate::theme::style::label_color(if b.gain_db == 0.0 { t().panel_text_3 } else { t().panel_text_1 })),
                ]
                .spacing(1)
                .width(Length::Fill)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([5, 2]))
            .style(crate::theme::style::filled_block(enbtn_button(selected == i)))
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
        label("PREAMP").size(10).color(t().panel_text_2),
        slider(EQ_PREAMP_MIN_DB..=EQ_PREAMP_MAX_DB, eq.preamp_db, EqPanelMsg::Preamp)
            .step(0.5_f32)
            .default(0.0_f32)
            .width(Length::Fixed(220.0))
            .style(preamp_style),
        text(format!("{} dB", fmt_gain(eq.preamp_db))).size(10).width(Length::Fixed(52.0)),
        space().width(Length::Fill),
        text(detail).size(10).color(t().panel_text_2),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let legend = row![
        label("■").size(9).color(t().panel_text_3),
        label(tr!("before EQ")).size(9).color(t().panel_text_3),
        label("■").size(9).color(alpha(t().meter_low, 0.75)),
        label(tr!("after EQ")).size(9).color(t().panel_text_3),
        space().width(Length::Fill),
        label(tr!("Drag: frequency/level · Mouse wheel: Q · Double-click: 0 dB")).size(9).color(t().panel_text_3),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    container(crate::components::elbow::dialog(
        column![header, presets, canvas, legend, chips, preamp]
            .spacing(10)
            .padding(12)
            .width(Length::Fixed(PANEL_W)),
    ))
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
            backgrounds: (iced::Background::Color(t().accent), iced::Background::Color(t().panel_hover)),
            width: 3.0,
            border: Border { radius: 1.5.into(), ..Border::default() },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Rectangle { width: 8, border_radius: 2.0.into() },
            background: iced::Background::Color(if hover { t().panel_text_1 } else { t().panel_text_2 }),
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
        background: Some(iced::Background::Color(t().panel_bg)),
        border: Border { color: t().panel_border, width: crate::theme::s().border, radius: crate::theme::s().radius_dialog.into() },
        text_color: Some(t().panel_text_1),
        ..container::Style::default()
    }
}

fn enbtn_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(iced::Background::Color(if hovered && !active { t().panel_hover } else { t().panel_surface })),
            text_color: if active { t().accent_text } else { t().panel_text_3 },
            border: Border {
                color: if active { t().accent } else { t().panel_border },
                width: crate::theme::s().border,
                radius: crate::theme::s().radius_small.into(),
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

        frame.fill(&Path::rectangle(Point::ORIGIN, size), t().panel_deep);

        // Grid
        let grid_stroke = Stroke::default().with_color(alpha(t().ink, 0.05)).with_width(1.0);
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
            Stroke::default().with_color(alpha(t().ink, 0.14)).with_width(1.0),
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
                frame.fill(&path(&spec.pre, true), alpha(t().graph_ref, 0.16));
            }
            if !spec.post.is_empty() {
                frame.fill(&path(&spec.post, true), alpha(t().meter_low, 0.10));
                frame.stroke(&path(&spec.post, false), Stroke::default().with_color(alpha(t().meter_low, 0.75)).with_width(1.0));
            }
            for db in [-20.0, -40.0, -60.0] {
                frame.fill_text(canvas::Text {
                    content: format!("{db:.0}"),
                    size: iced::Pixels(8.0),
                    color: t().panel_text_3,
                    position: Point::new(size.width - 18.0, y_for_spectrum(db, size.height) - 10.0),
                    font: crate::theme::font_or_default(),
                    ..canvas::Text::default()
                });
            }
        }

        // Frequenz-Labels
        for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
            frame.fill_text(canvas::Text {
                content: fmt_freq(f),
                size: iced::Pixels(8.0),
                color: t().panel_text_3,
                position: Point::new(freq_to_x(f, size.width) + 3.0, size.height - 12.0),
                font: crate::theme::font_or_default(),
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
        frame.fill(&fill_path, if self.enabled { t().accent_glow } else { alpha(t().ink, 0.03) });

        let line_path = Path::new(|p| {
            for (i, (f, db)) in curve.iter().enumerate() {
                let x = freq_to_x(*f, size.width);
                let y = y_for_db(db.clamp(-DB_RANGE, DB_RANGE), size.height);
                if i == 0 { p.move_to(Point::new(x, y)); } else { p.line_to(Point::new(x, y)); }
            }
        });
        frame.stroke(
            &line_path,
            Stroke::default().with_color(if self.enabled { t().accent } else { t().panel_text_3 }).with_width(2.0),
        );

        // Band-Handles
        for i in EQ_USER_BANDS {
            let b = match self.bands.get(i) { Some(b) => *b, None => continue };
            let x = freq_to_x(b.freq_hz, size.width);
            let y = y_for_db(b.gain_db.clamp(-DB_RANGE, DB_RANGE), size.height);
            let center = Point::new(x, y);
            let r = if i == self.selected { 6.0 } else { 5.0 };
            let handle = Path::circle(center, r);
            frame.fill(&handle, t().panel_bg);
            frame.stroke(
                &handle,
                Stroke::default().with_color(if self.enabled { t().accent } else { t().panel_text_2 }).with_width(2.0),
            );
            if i == self.selected {
                frame.stroke(
                    &Path::circle(center, 9.0),
                    Stroke::default().with_color(t().accent_glow).with_width(3.0),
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
                // Auch außerhalb der Fläche weiter ziehen (Werte werden begrenzt).
                let Some(pos) = cursor.position_from(bounds.position()) else { return Some(canvas::Action::capture()) };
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
