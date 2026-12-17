
use crate::theme::t;
use std::time::{Duration, Instant};

use iced::mouse;
use iced::widget::canvas::{
    self, Canvas, Frame, Geometry, Path, Stroke,
};
use iced::widget::container;
use iced::{
    Element, Length, Point, Rectangle, Renderer, Size, Theme,
};

use crate::utils::db::{db_to_pos, pos_to_db, FADER_MAX_DB, FADER_MIN_DB};

/// Breite des Bus-Faders (Eingangskanäle: `input_strip::FADER_WIDTH`).
pub const FADER_WIDTH: f32 = 34.0;
/// Breite des Faders in Eingangskanälen.
pub const INPUT_WIDTH: f32 = 24.0;
const HANDLE_HEIGHT: f32 = 14.0;
const TRACK_WIDTH: f32 = 4.0;
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(350);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FaderMessage {
    /// Drag wurde begonnen. Der Wert ist die Position des ersten Klicks.
    Start(f32),

    /// Gain wurde verändert.
    Changed(f32),

    /// Drag wurde beendet.
    End,
}

/// Fader mit eigener Breite; der Griff füllt die Breite aus. Input-Strips nutzen
/// einen schmaleren Fader, damit rechts daneben die Routing-/M/S-Spalte Platz
/// hat (BUG-004).
pub fn view_with_width(value: f32, width: f32) -> Element<'static, FaderMessage> {
    let canvas = Canvas::new(FaderCanvas { value })
        .width(width)
        .height(Length::Fill);

    container(canvas)
        .width(width)
        .height(Length::Fill)
        .into()
}

struct FaderCanvas {
    value: f32,
}

#[derive(Default)]
struct InteractionState {
    dragging: bool,
    last_click: Option<Instant>,
    cache: super::cached::Cached,
}

impl canvas::Program<FaderMessage> for FaderCanvas {
    type State = InteractionState;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        vec![state.cache.draw(renderer, bounds.size(), self.value.to_bits(), |frame| {
            draw_fader(frame, bounds.size(), self.value)
        })]
    }

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<FaderMessage>> {
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left,
            )) => {
                let Some(position) = cursor.position_in(bounds) else {
                    return None;
                };

                let now = Instant::now();

                // Doppelklick: auf Unity Gain zurücksetzen.
                if state
                    .last_click
                    .is_some_and(|last| now.duration_since(last) <= DOUBLE_CLICK_TIME)
                {
                    state.last_click = None;
                    state.dragging = false;

                    return Some(
                        canvas::Action::publish(FaderMessage::Changed(0.0))
                            .and_capture(),
                    );
                }

                state.last_click = Some(now);
                state.dragging = true;

                let value = position_to_gain(position, bounds.size());

                Some(
                    canvas::Action::publish(FaderMessage::Start(value))
                        .and_capture(),
                )
            }

            canvas::Event::Mouse(mouse::Event::CursorMoved { .. })
                if state.dragging =>
            {
                // Auch neben dem Fader: solange die Taste gedrückt ist, zählt
                // die Höhe des Zeigers (der Wert wird begrenzt).
                let Some(position) = cursor.position_from(bounds.position()) else {
                    return Some(canvas::Action::capture());
                };

                let value = position_to_gain(position, bounds.size());

                Some(
                    canvas::Action::publish(FaderMessage::Changed(value))
                        .and_capture(),
                )
            }

            canvas::Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left,
            )) if state.dragging => {
                state.dragging = false;

                Some(
                    canvas::Action::publish(FaderMessage::End)
                        .and_capture(),
                )
            }

            // Nur der Fader unter dem Mauszeiger: ohne Bounds-Prüfung bekäme
            // jeder Fader-Canvas den Rechtsklick und alle sprängen auf 0 dB
            // (BUG-007).
            canvas::Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Right,
            )) if cursor.is_over(bounds) => {
                state.dragging = false;
                state.last_click = None;

                Some(
                    canvas::Action::publish(FaderMessage::Changed(0.0))
                        .and_capture(),
                )
            }

            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                cursor.position_in(bounds)?;

                let steps = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => {
                        if *y > 0.0 {
                            1.0
                        } else if *y < 0.0 {
                            -1.0
                        } else {
                            0.0
                        }
                    }
                };

                if steps == 0.0 {
                    return None;
                }

                let current = if self.value.is_finite() {
                    self.value
                } else {
                    FADER_MIN_DB
                };

                let next = (current + steps * 0.5)
                    .clamp(FADER_MIN_DB, FADER_MAX_DB);

                Some(
                    canvas::Action::publish(FaderMessage::Changed(next))
                        .and_capture(),
                )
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
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

/// Abstand des Faders zum Rand der Mulde (`Shapes::fader_well`).
pub const WELL_INSET: f32 = 4.0;

/// Weg des Faders in einer Höhe `height`: (oben, Länge). Mit Mulde um
/// [`WELL_INSET`] kürzer; die Skala (`scale.rs`) rechnet genauso.
pub fn travel(height: f32) -> (f32, f32) {
    // `fader_travel_inset` gesetzt: die Wertmarke rückt um die halbe
    // Kappenhöhe nach innen, damit die Kappe ganz sichtbar bleibt; Bahn und
    // Mulde enden `fader_travel_inset` dahinter (`track_span`).
    if crate::theme::s().fader_travel_inset >= 0.0 {
        let m = cap_half().min(height / 2.0 - 0.5).max(0.0);
        return (m, (height - 2.0 * m).max(1.0));
    }
    if crate::theme::s().fader_well {
        (WELL_INSET, (height - 2.0 * WELL_INSET).max(1.0))
    } else {
        (0.0, height)
    }
}

/// Bahn bzw. Mulde mit `fader_travel_inset`: von `fader_travel_inset` px über
/// der obersten bis so weit unter der untersten Wertmarke (oben, Höhe).
fn track_span(height: f32) -> (f32, f32) {
    let (top, span) = travel(height);
    let inset = crate::theme::s().fader_travel_inset.max(0.0);
    let y0 = (top - inset).max(0.0);
    let y1 = (top + span + inset).min(height);
    (y0, (y1 - y0).max(1.0))
}

/// Breite der Fader-Fläche eines Eingangskanals (Mulde bzw. Fader), ohne
/// eine darüber hinausragende Kappe.
fn narrow_width() -> f32 {
    let s = crate::theme::s();
    if s.fader_well && s.fader_well_width > 0.0 {
        s.fader_well_width
    } else {
        INPUT_WIDTH + if s.fader_scale { 0.0 } else { super::scale::freed_width(super::input_strip::METER_FADER_SPACING) }
    }
}

/// Halbe Höhe der Kappe im aktiven Theme (Eingangskanal; mit Mulde, Grip und
/// Kappengrafik sind alle Fader gleich breit). Wie die Formen sie zeichnen.
fn cap_half() -> f32 {
    let s = crate::theme::s();
    let narrow = narrow_width();
    let w = if s.fader_well { (narrow - 2.0 * WELL_INSET).max(s.fader_cap_width).min(well_region(narrow)) } else { narrow };
    if let Some(cap) = &crate::theme::images().fader_cap {
        let cw = cap_width(w.min(34.0), w);
        return (cw * cap.aspect).clamp(8.0, 60.0) / 2.0;
    }
    match s.fader_cap {
        crate::theme::CapStyle::Grip => 13.0,
        crate::theme::CapStyle::Round => (w - 2.0).min(30.0).max((w * 0.7).min(40.0)) / 2.0,
        crate::theme::CapStyle::Track => (w * 0.6).round().clamp(8.0, 22.0) / 2.0,
        _ => HANDLE_HEIGHT / 2.0,
    }
}

/// Zuordnung Wert → y beim Zeichnen, in den Koordinaten der Zeichenfläche
/// einer Kappenform. Standard: über die ganze Fläche, die Kappe bleibt darin
/// (ihre Mitte steht an den Enden dann nicht mehr ganz auf dem Wert). Mit
/// `fader_travel_inset`: der Weg aus [`travel`], die Kappenmitte steht immer
/// auf dem Wert und darf über Bahn und Mulde hinausragen (BUG-028).
#[derive(Debug, Clone, Copy)]
struct Map {
    top: f32,
    span: f32,
    clamp: bool,
}

impl Map {
    fn full(height: f32) -> Map {
        Map { top: 0.0, span: height, clamp: true }
    }

    /// Mitte einer Kappe der halben Höhe `half` für `db` in einer Fläche der
    /// Höhe `height`.
    fn y(&self, db: f32, half: f32, height: f32) -> f32 {
        let y = self.top + (1.0 - db_to_pos(db)) * self.span;
        if self.clamp { y.clamp(half, (height - half).max(half)) } else { y }
    }
}

fn position_to_gain(position: Point, size: Size) -> f32 {
    if size.height <= 0.0 {
        return f32::NEG_INFINITY;
    }

    let (top, span) = travel(size.height);
    let normalized = 1.0 - (position.y - top) / span;
    pos_to_db(normalized.clamp(0.0, 1.0))
}

/// `CapStyle::Round`: breite Bahn, unter dem Knopf in `fader_slot` gefüllt,
/// darüber nur umrandet; runder Knopf mit Ring in `fader_slot` und dem dB-Wert
/// auf einem dunklen Schild. Die Wertzuordnung (Mitte des Knopfs = `db_to_pos`)
/// ist die der anderen Formen.
fn draw_round(frame: &mut Frame, size: Size, value: f32, map: Map) {
    let t = t();
    // Schmal wie bisher neben der Skala; ohne Skala (breiter Fader) wächst die
    // Bahn bis 22 px und der Knopf bis 40 px mit.
    let track_w = (size.width * 0.55).min(14.0).max((size.width * 0.4).min(22.0)).round();
    let x = (size.width - track_w) / 2.0;
    let d = (size.width - 2.0).min(30.0).max((size.width * 0.7).min(40.0));
    let r = d / 2.0;
    let cy = map.y(value, r, size.height);

    // Umriss der ganzen Bahn, Füllung vom Knopf bis unten.
    let outline = Path::rounded_rectangle(
        Point::new(x + 0.75, 0.75),
        Size::new(track_w - 1.5, size.height - 1.5),
        iced::border::Radius::from(track_w / 2.0),
    );
    frame.stroke(&outline, Stroke::default().with_color(t.fader_slot).with_width(1.5));
    let filled = Path::rounded_rectangle(
        Point::new(x, cy),
        Size::new(track_w, (size.height - cy).max(track_w)),
        iced::border::Radius::from(track_w / 2.0),
    );
    frame.fill(&filled, t.fader_slot);

    let center = Point::new(size.width / 2.0, cy);
    let knob = Path::circle(center, r - 1.0);
    frame.fill(&knob, t.fader_cap);
    frame.stroke(&knob, Stroke::default().with_color(t.fader_slot).with_width(2.0));

    let text_size = (d * 0.32).max(7.0);
    let plate_w = d * 0.86;
    let plate_h = text_size + 4.0;
    let plate = Path::rounded_rectangle(
        Point::new(center.x - plate_w / 2.0, center.y - plate_h / 2.0),
        Size::new(plate_w, plate_h),
        iced::border::Radius::from(plate_h / 2.0),
    );
    frame.fill(&plate, crate::theme::alpha(t.panel_deep, 0.55));

    let label = if value.abs() < 0.05 { "0dB".to_string() } else { format!("{value:.1}") };
    frame.fill_text(canvas::Text {
        content: label,
        position: center,
        color: t.text_1,
        size: text_size.into(),
        font: crate::theme::font_or_default(),
        align_x: iced::Alignment::Center.into(),
        align_y: iced::alignment::Vertical::Center,
        ..canvas::Text::default()
    });
}

/// `CapStyle::Track`: breite Bahn in `fader_slot`, oben und unten rund; von
/// unten bis zum Wert in `control` gefüllt. Die obere Rundung der Füllung ist
/// der Knopf, ihr Mittelpunkt steht auf dem Wert (wie bei den anderen Formen).
fn draw_track(frame: &mut Frame, size: Size, value: f32, map: Map) {
    let t = t();
    // Eingangskanal (24 px): 14 px Bahn, Bus (34 px): 20 px, ohne Skala bis 22.
    let track_w = (size.width * 0.6).round().clamp(8.0, 22.0);
    let x = ((size.width - track_w) / 2.0).round();
    let r = track_w / 2.0;
    let radius = iced::border::Radius::from(r);
    let track = Path::rounded_rectangle(Point::new(x, 0.0), Size::new(track_w, size.height), radius);
    frame.fill(&track, t.fader_slot);
    let cy = map.y(value, r, size.height);
    let top = cy - r;
    let filled = Path::rounded_rectangle(Point::new(x, top), Size::new(track_w, (size.height - top).max(track_w)), radius);
    frame.fill(&filled, t.control);
}

/// `CapStyle::Grip`: schmale vertiefte Rinne in `fader_slot`, darauf eine
/// plastische Kappe in `fader_cap` (Verlauf, Rand in `fader_border`,
/// Schatten) mit Griffrillen und einer dunklen Mittellinie. Die Mitte der
/// Kappe steht auf dem Wert, wie bei den anderen Formen.
fn draw_grip(frame: &mut Frame, size: Size, value: f32, map: Map) {
    use super::plastic::{linear, shade};
    use iced::Color;
    let t = t();
    // Rinne: dunkel, links/oben ein Schatten, rechts ein Lichtrand.
    let slot_w = (size.width * 0.18).round().clamp(4.0, 6.0);
    let sx = ((size.width - slot_w) / 2.0).round();
    let slot = Path::rounded_rectangle(Point::new(sx, 0.0), Size::new(slot_w, size.height), (slot_w / 2.0).into());
    frame.fill(&slot, linear(Point::new(sx, 0.0), Point::new(sx + slot_w, 0.0), &[shade(t.fader_slot, -0.35), t.fader_slot, shade(t.fader_slot, 0.15)]));
    // Unity-Markierung wie Classic.
    let unity_y = map.y(0.0, 0.0, size.height);
    frame.stroke(
        &Path::line(Point::new(sx - 4.0, unity_y), Point::new(sx + slot_w + 4.0, unity_y)),
        Stroke::default().with_color(t.scale_tick).with_width(1.0),
    );

    // Kappe: höher als die klassische, gleiche Wertzuordnung (Mitte).
    const H: f32 = 26.0;
    let w = cap_width((size.width - 2.0).min(30.0), size.width);
    let x = ((size.width - w) / 2.0).round();
    let cy = map.y(value, H / 2.0, size.height);
    let top = (cy - H / 2.0).round();
    let radius: iced::border::Radius = 3.0.into();
    let shadow = Path::rounded_rectangle(Point::new(x + 0.5, top + 1.5), Size::new(w, H), radius);
    frame.fill(&shadow, crate::theme::alpha(Color::BLACK, 0.28));
    let cap = Path::rounded_rectangle(Point::new(x, top), Size::new(w, H), radius);
    let c = t.fader_cap;
    frame.fill(&cap, linear(Point::new(x, top), Point::new(x, top + H), &[shade(c, 0.45), c, shade(c, -0.12), shade(c, -0.28)]));
    frame.stroke(&cap, Stroke::default().with_color(t.fader_border).with_width(1.0));
    // Griffrillen: je eine dunkle Linie mit hellem Saum darunter.
    let (x0, x1) = (x + 4.0, x + w - 4.0);
    for dy in [-8.0_f32, -5.0, 5.0, 8.0] {
        let y = (cy + dy).round() + 0.5;
        frame.stroke(&Path::line(Point::new(x0, y), Point::new(x1, y)), Stroke::default().with_color(shade(c, -0.32)).with_width(1.0));
        frame.stroke(&Path::line(Point::new(x0, y + 1.0), Point::new(x1, y + 1.0)), Stroke::default().with_color(shade(c, 0.5)).with_width(1.0));
    }
    // Mittellinie: zeigt den Wert.
    let y = cy.round() + 0.5;
    frame.stroke(&Path::line(Point::new(x + 2.0, y), Point::new(x + w - 2.0, y)), Stroke::default().with_color(t.text_1).with_width(2.0));
}

/// Kappe als Grafik des Themes (`[images] fader_cap`): die Rinne wie bei
/// `Grip`, darauf das SVG so breit wie der Fader (höchstens 34 px), Höhe nach
/// seinem Seitenverhältnis (8–60 px), Mitte auf dem Wert.
fn draw_image_cap(frame: &mut Frame, size: Size, value: f32, cap: &crate::theme::images::Image, map: Map) {
    use super::plastic::{linear, shade};
    let t = t();
    let slot_w = (size.width * 0.18).round().clamp(4.0, 6.0);
    let sx = ((size.width - slot_w) / 2.0).round();
    let slot = Path::rounded_rectangle(Point::new(sx, 0.0), Size::new(slot_w, size.height), (slot_w / 2.0).into());
    frame.fill(&slot, linear(Point::new(sx, 0.0), Point::new(sx + slot_w, 0.0), &[shade(t.fader_slot, -0.35), t.fader_slot, shade(t.fader_slot, 0.15)]));
    let w = cap_width(size.width.min(34.0), size.width);
    let h = (w * cap.aspect).clamp(8.0, 60.0);
    let cy = map.y(value, h / 2.0, size.height);
    let bounds = Rectangle::new(Point::new((size.width - w) / 2.0, cy - h / 2.0), Size::new(w, h));
    frame.draw_svg(bounds, iced::advanced::svg::Svg::new(cap.handle.clone()));
}

/// Versunkener Rahmen (`Shapes::fader_well`): Mulde über die ganze Fläche,
/// dunkler als der Kanal, Schatten an der Ober- und linken Kante, Lichtkante
/// unten und rechts.
fn draw_well(frame: &mut Frame, size: Size) {
    use super::plastic::{linear, shade};
    use iced::Color;
    let t = t();
    let bg = t.strip_bg;
    let r = (crate::theme::s().radius_large + 1.0).clamp(2.0, (size.width / 2.0).min(8.0));
    let (x0, y0, x1, y1) = (0.5, 0.5, size.width - 0.5, size.height - 0.5);
    let body = Path::rounded_rectangle(Point::new(x0, y0), Size::new(x1 - x0, y1 - y0), r.into());
    frame.fill(&body, linear(Point::new(x0, 0.0), Point::new(x1, 0.0), &[shade(bg, -0.34), shade(bg, -0.22), shade(bg, -0.16)]));
    // Schatten innen oben: ein paar Pixel Verlauf von Schwarz nach durchsichtig.
    let depth = 6.0_f32.min(size.height / 4.0);
    let top = Path::rounded_rectangle(Point::new(x0, y0), Size::new(x1 - x0, depth), r.into());
    frame.fill(&top, linear(Point::new(0.0, y0), Point::new(0.0, y0 + depth), &[crate::theme::alpha(Color::BLACK, 0.35), crate::theme::alpha(Color::BLACK, 0.0)]));
    // Lichtkante rundum, darüber der Schatten oben und links.
    frame.stroke(&body, Stroke::default().with_color(shade(bg, 0.45)).with_width(1.0));
    let shadow = Path::new(|p| {
        p.move_to(Point::new(x0, y1 - r));
        p.line_to(Point::new(x0, y0 + r));
        p.arc_to(Point::new(x0, y0), Point::new(x0 + r, y0), r);
        p.line_to(Point::new(x1 - r, y0));
        p.arc_to(Point::new(x1, y0), Point::new(x1, y0 + r), r);
    });
    frame.stroke(&shadow, Stroke::default().with_color(shade(bg, -0.55)).with_width(1.0));
}

/// Plastische Fader (Mulde, `grip`, Kappen-Grafik) sind in Bussen so breit
/// wie in Eingangskanälen (mittig in der breiteren Fläche), sonst sähen sie
/// verschieden groß aus. Ohne Skala bekommen alle deren Breite dazu.
/// Breite der Fader-Fläche: `base` (Eingang/Bus, ohne Skala schon breiter),
/// mindestens so breit wie eine eingestellte Mulde (`fader_well_width`) und
/// eine Kappe, die über die Mulde hinausragt (`fader_cap_width`).
pub fn widget_width(base: f32) -> f32 {
    let s = crate::theme::s();
    if !s.fader_well {
        return base;
    }
    let well = if s.fader_well_width > 0.0 { s.fader_well_width } else { 0.0 };
    base.max(well).max(s.fader_cap_width)
}

/// Mit Mulde: Breite der Zeichenfläche bei einer Mulde von `well` px – die
/// Kappe darf breiter sein als die Mulde (sie ragt dann seitlich heraus).
fn well_region(well: f32) -> f32 {
    well.max(crate::theme::s().fader_cap_width)
}

fn draw_fader(frame: &mut Frame, size: Size, value: f32) {
    let s = crate::theme::s();
    let uniform = s.fader_well || s.fader_cap == crate::theme::CapStyle::Grip || crate::theme::images().fader_cap.is_some();
    let narrow = narrow_width();
    let region = if s.fader_well { well_region(narrow) } else { narrow };
    if uniform && size.width > region + 0.5 {
        let x = ((size.width - region) / 2.0).round();
        frame.with_save(|f| {
            f.translate(iced::Vector::new(x, 0.0));
            draw_fader_sized(f, Size::new(region, size.height), value, narrow);
        });
    } else {
        draw_fader_sized(frame, size, value, narrow.min(size.width));
    }
}

/// Breite der Kappe: `fader_cap_width`, sonst `default`; nie breiter als `room`.
fn cap_width(default: f32, room: f32) -> f32 {
    let set = crate::theme::s().fader_cap_width;
    if set > 0.0 { set.min(room) } else { default }
}

/// `well`: Breite der Mulde, mittig in `size` (die Fläche ist breiter, wenn
/// die Kappe über die Mulde hinausragt).
fn draw_fader_sized(frame: &mut Frame, size: Size, value: f32, well: f32) {
    let explicit = crate::theme::s().fader_travel_inset >= 0.0;
    // Bahn bzw. Mulde: ganze Höhe, mit `fader_travel_inset` nur `track_span`.
    let (y0, h) = if explicit { track_span(size.height) } else { (0.0, size.height) };
    let (mark_top, mark_span) = travel(size.height);
    if crate::theme::s().fader_well {
        let well = well.min(size.width);
        let well_x = ((size.width - well) / 2.0).round();
        frame.with_save(|f| {
            f.translate(iced::Vector::new(well_x, y0));
            draw_well(f, Size::new(well, h));
        });
        let (top, span) = (y0 + WELL_INSET, (h - 2.0 * WELL_INSET).max(1.0));
        // Bahn und Kappe: innen in der Mulde; eine breitere Kappe bekommt
        // ihre ganze Breite (mittig, über den Muldenrand hinaus).
        let width = (well - 2.0 * WELL_INSET).max(crate::theme::s().fader_cap_width).min(size.width).max(1.0);
        let inner = Rectangle::new(Point::new(((size.width - width) / 2.0).round(), top), Size::new(width, span));
        // Mit `fader_travel_inset` steht die Kappenmitte genau auf der Marke
        // (in den Koordinaten der Mulde) und ragt über ihre Enden.
        let map = if explicit { Map { top: mark_top - top, span: mark_span, clamp: false } } else { Map::full(span) };
        // Verschieben statt `with_clip`: in einem Clip-Teilrahmen kamen die
        // Verläufe der Kappe nicht an (Kappe unsichtbar).
        frame.with_save(|f| {
            f.translate(iced::Vector::new(inner.x, inner.y));
            draw_fader_in(f, inner.size(), value, map);
        });
    } else if explicit {
        frame.with_save(|f| {
            f.translate(iced::Vector::new(0.0, y0));
            draw_fader_in(f, Size::new(size.width, h), value, Map { top: mark_top - y0, span: mark_span, clamp: false });
        });
    } else {
        draw_fader_in(frame, size, value, Map::full(size.height));
    }
}

fn draw_fader_in(frame: &mut Frame, size: Size, value: f32, map: Map) {
    let t = t();
    if let Some(cap) = &crate::theme::images().fader_cap {
        return draw_image_cap(frame, size, value, cap, map);
    }
    match crate::theme::s().fader_cap {
        crate::theme::CapStyle::Round => return draw_round(frame, size, value, map),
        crate::theme::CapStyle::Track => return draw_track(frame, size, value, map),
        crate::theme::CapStyle::Grip => return draw_grip(frame, size, value, map),
        _ => {}
    }
    let bg_0 = t.fader_slot;
    let bg_3 = t.fader_cap;
    let bg_4 = t.surface_hover;
    let border = t.fader_border;
    let highlight = t.text_1;

    // Track
    let track_x = (size.width - TRACK_WIDTH) / 2.0;

    let track = Path::rounded_rectangle(
        Point::new(track_x, 0.0),
        Size::new(TRACK_WIDTH, size.height),
        iced::border::Radius::from(TRACK_WIDTH / 2.0),
    );

    frame.fill(&track, bg_0);

    // Unity-Gain-Markierung
    let unity_y = map.y(0.0, 0.0, size.height);

    let unity = Path::line(
        Point::new(track_x - 3.0, unity_y),
        Point::new(track_x + TRACK_WIDTH + 3.0, unity_y),
    );

    frame.stroke(
        &unity,
        Stroke::default()
            .with_color(bg_4)
            .with_width(1.0),
    );

    // Handle
    let handle_top = map.y(value, HANDLE_HEIGHT / 2.0, size.height) - HANDLE_HEIGHT / 2.0;

    // Breite der Kappe (`fader_cap_width`), mittig; Standard: ganze Breite.
    if crate::theme::s().fader_cap == crate::theme::CapStyle::Pill {
        // Pille in der Bedienfarbe, Griffmarkierung in der Schrift auf Farbe.
        let w = cap_width(size.width - 2.0, size.width);
        let x = ((size.width - w) / 2.0).round();
        let pill = Path::rounded_rectangle(
            Point::new(x, handle_top),
            Size::new(w, HANDLE_HEIGHT),
            (HANDLE_HEIGHT / 2.0).min(w / 2.0).into(),
        );
        frame.fill(&pill, t.control);
        let line_y = handle_top + HANDLE_HEIGHT / 2.0;
        let inset = (HANDLE_HEIGHT / 2.0).min(w / 3.0);
        frame.stroke(
            &Path::line(Point::new(x + inset, line_y), Point::new(x + w - inset, line_y)),
            Stroke::default().with_color(t.text_on_color).with_width(2.0),
        );
        return;
    }

    let w = cap_width(size.width, size.width);
    let x = ((size.width - w) / 2.0).round();
    let handle = Path::rectangle(
        Point::new(x, handle_top),
        Size::new(w, HANDLE_HEIGHT),
    );

    frame.fill(&handle, bg_3);

    frame.stroke(
        &handle,
        Stroke::default()
            .with_color(border)
            .with_width(1.0),
    );

    // Griffmarkierung
    let line_y = handle_top + HANDLE_HEIGHT / 2.0;
    let inset = 4.0_f32.min(w / 4.0);

    let line = Path::line(
        Point::new(x + inset, line_y),
        Point::new(x + w - inset, line_y),
    );

    frame.stroke(
        &line,
        Stroke::default()
            .with_color(highlight)
            .with_width(2.0),
    );
}
