use crate::theme::t;
use std::time::{Duration, Instant};

use iced::keyboard::{self, key};
use iced::mouse;
use iced::widget::canvas::{self as canvas_mod, Frame, Geometry, Path, Program, Stroke};
use iced::widget::canvas;
use iced::{Color, Element, Font, Length, Point, Rectangle, Renderer, Size, Theme};

/// Durchmesser des Reglers ohne Theme-Vorgabe; Radien und Zeiger sind
/// darauf bemessen und wachsen mit `Shapes::knob_size`.
const DEFAULT_KNOB_SIZE: f32 = 28.0;
/// Durchmesser des Reglers im aktiven Theme.
fn knob_size() -> f32 {
    crate::theme::s().knob_size
}
/// Maßstab gegenüber `DEFAULT_KNOB_SIZE`.
fn scale() -> f32 {
    knob_size() / DEFAULT_KNOB_SIZE
}
/// Grenze zwischen Drehknopf (Wert) und Beschriftung (An/Aus), für den
/// MIDI-Lernmodus (`midi_learn::Zone`).
pub fn learn_split() -> f32 {
    knob_size()
}
fn knob_radius() -> f32 {
    8.5 * scale()
}
fn arc_radius() -> f32 {
    12.0 * scale()
}
/// Breite des Widgets: mindestens `WIDGET_WIDTH` (Wertanzeige), bei großen
/// Reglern der Regler plus Rand.
fn widget_width() -> f32 {
    WIDGET_WIDTH.max(knob_size() + 4.0)
}
const START_ANGLE: f32 = -135.0;
const SWEEP_ANGLE: f32 = 270.0;
const DRAG_PIXELS: f32 = 150.0;
const WHEEL_STEP: f32 = 0.025;
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(350);

/// Breite des Reglers inkl. Beschriftung. Breiter als das 34-px-Original-SVG,
/// weil Werte wie „-18.0 dB“ sonst nicht in eine Zeile passen.
const WIDGET_WIDTH: f32 = 46.0;
/// Abstand Regler → Beschriftung und Höhe der Beschriftungszeile.
const LABEL_GAP: f32 = 2.0;
const LABEL_HEIGHT: f32 = 14.0;
const LABEL_SIZE: f32 = 10.0;
const VALUE_SIZE: f32 = 9.0;


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobId {
    Gate,
    Compressor,
    Limiter,
    CompThreshold,
    CompRatio,
    CompMakeup,
    CompAttack,
    CompRelease,
    GateThreshold,
    GateAttack,
    GateRelease,
    GateHold,
    /// Absenkung des geschlossenen Gates (dB, −90 = Stille).
    GateRange,
    /// Zusatz-Verzögerung eines A-Busses (SYNC), bipolar.
    ExtraDelay,
    /// Upmix-Fenster: Pegel von Center, Surround, LFE; Grenzfrequenzen; Verzögerung.
    UpmixCenter,
    UpmixSurround,
    UpmixLfe,
    UpmixLfeCutoff,
    UpmixFcCutoff,
    UpmixDelay,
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
    /// Null in der Mitte (oben), `min` < 0 links, `max` > 0 rechts. Jede
    /// Hälfte quadratisch: fein um 0, grob zu den Enden (Feinjustage von
    /// wenigen ms bei einem Bereich bis 1500 ms).
    Bipolar,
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
            track: t().knob_track,
            accent: t().knob_accent,
            bypassed: t().knob_label,
            body: t().knob_body,
            border: t().knob_track,
            pointer: t().text_1,
        }
    }
}

struct KnobState {
    dragging: bool,
    /// Maus über dem Regler: Beschriftung zeigt den Wert statt des Namens.
    hovered: bool,
    /// Maus über der Beschriftungszeile (Hover-Hintergrund des An/Aus-Schalters).
    label_hovered: bool,
    /// Letzte Maus-y beim Ziehen, in **Fensterkoordinaten** (wie
    /// `CursorMoved { position }`).
    last_y: f32,
    /// Reglerstellung (0..1) während des Ziehens. Wird hier fortgeschrieben,
    /// statt auf den nächsten Neuaufbau (`self.t`) zu warten – sonst gehen
    /// schnelle Bewegungen zwischen zwei Neuaufbauten verloren.
    drag_t: f32,
    last_click: Option<Instant>,
    /// Zeichnung, solange sich nichts Sichtbares ändert.
    cache: super::cached::Cached,
}

impl Default for KnobState {
    fn default() -> Self {
        Self {
            dragging: false,
            hovered: false,
            label_hovered: false,
            last_y: 0.0,
            drag_t: 0.0,
            last_click: None,
            cache: Default::default(),
        }
    }
}

/// Controlled rotary knob (value owned by the caller).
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
    /// Bipolar: Bogenfarbe (negativ, positiv).
    bipolar: Option<(Color, Color)>,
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
            bipolar: None,
        }
    }

    /// Bipolarer Regler: 0 oben mittig, Bogen von dort nach links in
    /// `negative`, nach rechts in `positive`. Verlangt `min < 0 < max`.
    pub fn bipolar(mut self, negative: Color, positive: Color) -> Self {
        assert!(self.min < 0.0 && self.max > 0.0, "Bipolar taper requires min < 0 < max");
        self.taper = Taper::Bipolar;
        self.bipolar = Some((negative, positive));
        self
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
        to_t(value, self.min, self.max, self.taper)
    }

    pub fn view(&self) -> Element<'static, Message> {
        // Regler und Beschriftung sind ein einziger Canvas: nur so kennt die
        // Beschriftung den Hover-Zustand des Reglers (Name,
        // beim Überfahren der Wert).
        canvas(KnobCanvas {
            id: self.id,
            t: self.to_t(self.value).clamp(0.0, 1.0),
            bypassed: self.enabled == Some(false),
            min: self.min,
            max: self.max,
            taper: self.taper,
            colors: self.colors,
            onchange: self.onchange,
            default_t: self.to_t(self.default_value),
            label: self.label.clone(),
            value_text: (self.format)(self.value),
            toggle: self
                .onenabledchange
                .map(|f| f(!self.enabled.unwrap_or(true))),
            enabled: self.enabled,
            bipolar: self.bipolar,
        })
        .width(Length::Fixed(widget_width()))
        .height(Length::Fixed(knob_size() + LABEL_GAP + LABEL_HEIGHT))
        .into()
    }

}

fn to_t(value: f32, min: f32, max: f32, taper: Taper) -> f32 {
    match taper {
        Taper::Linear => (value - min) / (max - min),
        Taper::Log => (value / min).ln() / (max / min).ln(),
        Taper::Bipolar => {
            if value >= 0.0 {
                0.5 + 0.5 * (value / max).clamp(0.0, 1.0).sqrt()
            } else {
                0.5 - 0.5 * (value / min).clamp(0.0, 1.0).sqrt()
            }
        }
    }
}

fn from_t(t: f32, min: f32, max: f32, taper: Taper) -> f32 {
    let t = t.clamp(0.0, 1.0);

    match taper {
        Taper::Linear => min + (max - min) * t,
        Taper::Log => min * (max / min).powf(t),
        Taper::Bipolar => {
            let u = (t - 0.5).abs() * 2.0;
            if t >= 0.5 {
                max * u * u
            } else {
                min * u * u
            }
        }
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
    /// Name, im Ruhezustand unter dem Regler angezeigt.
    label: String,
    /// Formatierter Wert, angezeigt solange die Maus über dem Regler ist.
    value_text: String,
    /// Klick auf die Beschriftung: Funktion an/aus (nur Regler mit Bypass).
    toggle: Option<Message>,
    /// `Some(true)`: Beschriftung in Akzentfarbe (Funktion aktiv).
    enabled: Option<bool>,
    /// Bipolar: Bogen ab 0 (oben) in (negativ, positiv)-Farbe.
    bipolar: Option<(Color, Color)>,
}

/// Liegt der Punkt (relativ zum Canvas) in der Beschriftungszeile?
fn in_label(position: Point) -> bool {
    position.y > knob_size()
}

impl<Message> KnobCanvas<Message> {
    /// Beschriftung: Name; solange die Maus über dem Regler
    /// ist (oder gezogen wird), stattdessen der formatierte Wert.
    fn draw_label(&self, frame: &mut Frame, state: &KnobState, size: Size) {
        let show_value = state.hovered || state.dragging;
        let y_mid = knob_size() + LABEL_GAP + LABEL_HEIGHT / 2.0;

        let (content, font, text_size) = if show_value {
            (self.value_text.clone(), Font::MONOSPACE, VALUE_SIZE)
        } else {
            (self.label.clone(), crate::theme::font_or_default(), LABEL_SIZE)
        };

        // Hover-Hintergrund nur für den klickbaren An/Aus-Schalter.
        let toggle_hovered = self.toggle.is_some() && state.label_hovered;
        if toggle_hovered {
            let width = (content.chars().count() as f32 * text_size * 0.62 + 6.0).min(size.width);
            let bg = Path::rounded_rectangle(
                Point::new((size.width - width) / 2.0, knob_size() + LABEL_GAP),
                Size::new(width, LABEL_HEIGHT),
                crate::theme::s().radius_small.into(),
            );
            frame.fill(&bg, t().knob_hover);
        }

        let color = if show_value || toggle_hovered {
            t().text_1
        } else if self.enabled == Some(true) {
            self.colors.accent
        } else {
            t().knob_label
        };

        frame.fill_text(canvas_mod::Text {
            content,
            position: Point::new(size.width / 2.0, y_mid),
            color,
            size: text_size.into(),
            font,
            align_x: iced::Alignment::Center.into(),
            align_y: iced::alignment::Vertical::Center,
            ..canvas_mod::Text::default()
        });
    }
}

impl<Message> KnobCanvas<Message> {
    /// `KnobStyle::Bar`: waagerechte Pille über die Breite, gefüllt vom
    /// Anfang (bipolar: von der Mitte) bis zum Wert.
    fn draw_bar(&self, frame: &mut Frame, size: Size) {
        const H: f32 = 10.0;
        let x0 = 3.0;
        let w = (size.width - 2.0 * x0).max(1.0);
        let y = (knob_size() - H) / 2.0;
        let pill = |x: f32, w: f32| Path::rounded_rectangle(Point::new(x, y), Size::new(w.max(0.0), H), (H / 2.0).into());
        frame.fill(&pill(x0, w), self.colors.track);
        let t = self.t.clamp(0.0, 1.0);
        let (from, to, color) = match self.bipolar {
            Some((negative, positive)) => (t.min(0.5), t.max(0.5), if t < 0.5 { negative } else { positive }),
            None => (0.0, t, self.colors.accent),
        };
        let color = if self.bypassed { self.colors.bypassed } else { color };
        if to - from > 0.004 {
            // Mindestbreite H, damit die Pille rund bleibt.
            let (a, b) = (x0 + w * from, x0 + w * to);
            let fw = (b - a).max(H);
            let start = if self.bipolar.is_some() && t < 0.5 { b - fw } else { a };
            frame.fill(&pill(start.max(x0), fw.min(w)), color);
        }
    }
}

impl<Message> KnobCanvas<Message> {
    /// `KnobStyle::Ring`: voller Ring, ein Punkt innen am Ring zeigt die
    /// Stellung (gleiche Winkel wie `Arc`). Der Ring ist in Akzentfarbe, sobald
    /// der Regler aus der Ruhestellung bewegt ist (bipolar: aus der Mitte) und
    /// nicht ausgeschaltet; sonst in der Spurfarbe.
    fn draw_ring(&self, frame: &mut Frame, center: Point) {
        let t = self.t.clamp(0.0, 1.0);
        let moved = match self.bipolar {
            Some(_) => (t - 0.5).abs() > 0.004,
            None => t > 0.004,
        };
        // Ausgeschaltet wirkt wie Ruhestellung (grauer Ring), wie im Vorbild.
        let ring_color = if !moved || self.bypassed {
            self.colors.track
        } else {
            match self.bipolar {
                Some((negative, positive)) => if t < 0.5 { negative } else { positive },
                None => self.colors.accent,
            }
        };
        let ring = Path::circle(center, arc_radius());
        frame.fill(&ring, self.colors.body);
        frame.stroke(&ring, Stroke::default().with_color(ring_color).with_width(2.0));

        let angle = START_ANGLE + SWEEP_ANGLE * t;
        let dot = Path::circle(polar(center, arc_radius() - 4.5 * scale(), angle), 2.2 * scale());
        frame.fill(&dot, self.colors.pointer);
    }
}

impl<Message> KnobCanvas<Message> {
    /// `KnobStyle::Dome`: plastische Kuppel in `knob_body` mit Schatten,
    /// Rand, Licht von oben links und einer eingesetzten Kappe; die Kerbe
    /// zeigt die Stellung (gleiche Winkel wie `Arc`). Kerbe in der
    /// Akzentfarbe (bipolar: negativ/positiv), ausgeschaltet in `bypassed`.
    fn draw_dome(&self, frame: &mut Frame, center: Point) {
        use super::plastic::{linear, shade};
        let body = self.colors.body;
        let r = arc_radius();
        // Schatten: zwei weiche Kreise nach unten rechts.
        frame.fill(&Path::circle(Point::new(center.x + 0.6, center.y + 1.4), r + 0.6), crate::theme::alpha(Color::BLACK, 0.16));
        frame.fill(&Path::circle(Point::new(center.x + 0.3, center.y + 0.8), r), crate::theme::alpha(Color::BLACK, 0.22));
        // Kuppel: Licht von oben links.
        let dome = Path::circle(center, r);
        let tl = Point::new(center.x - r, center.y - r);
        let br = Point::new(center.x + r, center.y + r);
        frame.fill(&dome, linear(tl, br, &[shade(body, 0.55), body, shade(body, -0.22)]));
        frame.stroke(&dome, Stroke::default().with_color(shade(body, -0.38)).with_width(1.0));
        // Eingesetzte Kappe: Verlauf umgekehrt, wirkt leicht vertieft.
        let cap_r = r * 0.68;
        let cap = Path::circle(center, cap_r);
        let ctl = Point::new(center.x - cap_r, center.y - cap_r);
        let cbr = Point::new(center.x + cap_r, center.y + cap_r);
        frame.fill(&cap, linear(ctl, cbr, &[shade(body, -0.06), shade(body, 0.32)]));
        frame.stroke(&cap, Stroke::default().with_color(crate::theme::alpha(Color::WHITE, 0.35)).with_width(0.8));

        let t = self.t.clamp(0.0, 1.0);
        let color = if self.bypassed {
            self.colors.bypassed
        } else {
            match self.bipolar {
                Some((negative, positive)) if (t - 0.5).abs() > 0.004 => if t < 0.5 { negative } else { positive },
                _ => self.colors.accent,
            }
        };
        let angle = START_ANGLE + SWEEP_ANGLE * t;
        let notch = Path::line(polar(center, r * 0.42, angle), polar(center, r - 1.6, angle));
        frame.stroke(&notch, Stroke::default().with_color(color).with_width(2.4).with_line_cap(canvas_mod::LineCap::Round));
    }

    /// Regler und Beschriftung in `frame` (über `KnobState::cache`).
    fn paint(&self, frame: &mut Frame, state: &KnobState, size: Size) {
        // Regler oben im Canvas, darunter die Beschriftungszeile.
        let center = Point::new(size.width / 2.0, knob_size() / 2.0);

        // Grafiken des Themes (`[images]`): Hintergrund still, Regler gedreht.
        let images = crate::theme::images();
        if images.knob.is_some() || images.knob_back.is_some() || images.knob_back_lit.is_some() {
            let square = Rectangle::new(Point::new(center.x - knob_size() / 2.0, 0.0), Size::new(knob_size(), knob_size()));
            if let Some(back) = &images.knob_back {
                frame.draw_svg(square, iced::advanced::svg::Svg::new(back.handle.clone()));
            }
            // Leuchtende Fassung im Ausschnitt bis zum Wert (LED-Kranz);
            // ausgeschaltet gedämpft, wie der Zeiger.
            if let Some(lit) = &images.knob_back_lit {
                let to = (START_ANGLE + SWEEP_ANGLE * self.t.clamp(0.0, 1.0)).round() as i32;
                let from = if self.bipolar.is_some() { 0 } else { START_ANGLE as i32 };
                if let Some(handle) = lit.sector(from, to) {
                    let svg = iced::advanced::svg::Svg::new(handle).opacity(if self.bypassed { 0.35_f32 } else { 1.0 });
                    frame.draw_svg(square, svg);
                }
            }
            if let Some(knob) = &images.knob {
                let angle = START_ANGLE + SWEEP_ANGLE * self.t.clamp(0.0, 1.0);
                let svg = iced::advanced::svg::Svg::new(knob.handle.clone())
                    .rotation(iced::Radians(angle.to_radians()))
                    .opacity(if self.bypassed { 0.55_f32 } else { 1.0 });
                frame.draw_svg(square, svg);
                self.draw_label(frame, state, size);
                return;
            }
        }

        if crate::theme::s().knob == crate::theme::KnobStyle::Ring {
            self.draw_ring(frame, center);
            self.draw_label(frame, state, size);
            return;
        }

        if crate::theme::s().knob == crate::theme::KnobStyle::Dome {
            self.draw_dome(frame, center);
            self.draw_label(frame, state, size);
            return;
        }

        if crate::theme::s().knob == crate::theme::KnobStyle::Bar {
            self.draw_bar(frame, size);
            self.draw_label(frame, state, size);
            return;
        }

        let track = arc_path(center, arc_radius(), START_ANGLE, START_ANGLE + SWEEP_ANGLE);

        frame.stroke(
            &track,
            Stroke::default()
                .with_color(self.colors.track)
                .with_width(2.0),
        );

        let angle = START_ANGLE + SWEEP_ANGLE * self.t.clamp(0.0, 1.0);

        if let Some((negative, positive)) = self.bipolar {
            // Bogen von 0 (oben, Mitte des Bereichs) zum Wert.
            let zero = START_ANGLE + SWEEP_ANGLE * 0.5;
            if (self.t - 0.5).abs() > 0.004 {
                let color = if self.bypassed {
                    self.colors.bypassed
                } else if self.t < 0.5 {
                    negative
                } else {
                    positive
                };
                frame.stroke(
                    &arc_path(center, arc_radius(), zero, angle),
                    Stroke::default().with_color(color).with_width(2.0),
                );
            }
        } else if self.t > 0.004 {
            let value_arc = arc_path(center, arc_radius(), START_ANGLE, angle);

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

        let body = Path::circle(center, knob_radius());
        frame.fill(&body, self.colors.body);
        frame.stroke(
            &body,
            Stroke::default()
                .with_color(self.colors.border)
                .with_width(1.0),
        );

        let pointer_start = polar(center, 2.5 * scale(), angle);
        let pointer_end = polar(center, 7.0 * scale(), angle);

        frame.stroke(
            &Path::line(pointer_start, pointer_end),
            Stroke::default()
                .with_color(self.colors.pointer)
                .with_width(2.0)
                .with_line_cap(iced::widget::canvas::LineCap::Round),
        );

        self.draw_label(frame, state, size);

    }
}

impl<Message: Clone> Program<Message> for KnobCanvas<Message> {
    type State = KnobState;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        // Alles, was die Zeichnung bestimmt (Farben und Form kommen mit dem Theme).
        let key = (
            self.t.to_bits(),
            self.bypassed,
            format!("{:?}{:?}", self.colors, self.bipolar),
            (&self.label, &self.value_text, self.enabled, self.toggle.is_some()),
            (state.hovered, state.dragging, state.label_hovered),
        );
        vec![state.cache.draw(renderer, bounds.size(), key, |frame| self.paint(frame, state, bounds.size()))]
    }

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let cursor_position = cursor.position_in(bounds);

        // Hover-Zustand für die Beschriftung (Name ↔ Wert) nachführen; bei
        // Änderung neu zeichnen lassen.
        let hovered = cursor_position.is_some();
        let label_hovered = cursor_position.is_some_and(in_label);
        let hover_changed = hovered != state.hovered || label_hovered != state.label_hovered;
        state.hovered = hovered;
        state.label_hovered = label_hovered;

        let action = self.handle(state, event, cursor_position, cursor.position());

        match action {
            None if hover_changed => Some(canvas::Action::request_redraw()),
            action => action,
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match cursor.position_in(bounds) {
            _ if state.dragging => mouse::Interaction::Grabbing,
            Some(position) if in_label(position) && self.toggle.is_some() => {
                mouse::Interaction::Pointer
            }
            Some(_) => mouse::Interaction::ResizingVertically,
            None => mouse::Interaction::default(),
        }
    }
}

impl<Message: Clone> KnobCanvas<Message> {
    fn handle(
        &self,
        state: &mut KnobState,
        event: &canvas::Event,
        cursor_position: Option<Point>,
        cursor_absolute: Option<Point>,
    ) -> Option<canvas::Action<Message>> {
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if cursor_position.is_some() =>
            {
                let Some(position) = cursor_position else {
                    return None;
                };

                // Klick auf die Beschriftung eines Reglers mit Bypass: Funktion
                // an/aus (wie der Label-Button im Original), kein Drag.
                if in_label(position) {
                    if let Some(toggle) = self.toggle.clone() {
                        state.last_click = None;
                        return Some(canvas::Action::publish(toggle).and_capture());
                    }
                }

                let now = Instant::now();

                // Doppelklick: auf den Standardwert zurücksetzen.
                if state
                    .last_click
                    .is_some_and(|last| now.duration_since(last) <= DOUBLE_CLICK_TIME)
                {
                    state.last_click = None;
                    state.dragging = false;

                    return Some(
                        canvas::Action::publish((self.onchange)(from_t(
                            self.default_t,
                            self.min,
                            self.max,
                            self.taper,
                        )))
                        .and_capture(),
                    );
                }

                state.last_click = Some(now);
                state.dragging = true;
                // Fensterkoordinate merken: CursorMoved liefert Fensterkoordinaten.
                // Mit der Canvas-relativen `position.y` sah die erste Bewegung wie
                // ein Sprung um die Fensterhöhe aus → Regler sprang auf 0 (BUG-015).
                state.last_y = cursor_absolute.map_or(position.y, |p| p.y);
                state.drag_t = self.t;

                Some(canvas::Action::capture())
            }

            // Nur ein eigener Drag darf das Loslassen einfangen. Ein
            // unbedingtes capture() verschluckt jedes ButtonReleased im
            // Fenster – iced-Buttons lösen on_press aber erst beim
            // Loslassen aus und brechen bei bereits eingefangenem Event ab
            // (BUG-001/BUG-002: EQ/DYN-Buttons ohne Wirkung).
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.dragging =>
            {
                state.dragging = false;
                Some(canvas::Action::capture())
            }

            canvas::Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                let y = position.y;
                // Vom aktuellen Wert aus: hoch = mehr, runter = weniger.
                let delta = (state.last_y - y) / DRAG_PIXELS;
                state.last_y = y;

                let next = (state.drag_t + delta).clamp(0.0, 1.0);
                state.drag_t = next;

                Some(
                    canvas::Action::publish((self.onchange)(from_t(
                        next,
                        self.min,
                        self.max,
                        self.taper,
                    )))
                    .and_capture(),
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

                Some(
                    canvas::Action::publish((self.onchange)(from_t(
                        next,
                        self.min,
                        self.max,
                        self.taper,
                    )))
                    .and_capture(),
                )
            }

            canvas::Event::Keyboard(keyboard::Event::KeyPressed {
                key: key::Key::Named(key::Named::ArrowUp),
                modifiers,
                ..
            }) if cursor_position.is_some() => {
                // Nur der Regler unter dem Mauszeiger (Ersatz für Tastaturfokus,
                // den ein iced-Canvas nicht hat). Ohne diese Bedingung bekommt
                // jeder Regler im Fenster die Taste (BUG-011).
                let step = if modifiers.shift() { 0.002 } else { 0.02 };
                let next = (self.t + step).clamp(0.0, 1.0);

                Some(
                    canvas::Action::publish((self.onchange)(from_t(
                        next,
                        self.min,
                        self.max,
                        self.taper,
                    )))
                    .and_capture(),
                )
            }

            canvas::Event::Keyboard(keyboard::Event::KeyPressed {
                key: key::Key::Named(key::Named::ArrowDown),
                modifiers,
                ..
            }) if cursor_position.is_some() => {
                // Nur der Regler unter dem Mauszeiger (Ersatz für Tastaturfokus,
                // den ein iced-Canvas nicht hat). Ohne diese Bedingung bekommt
                // jeder Regler im Fenster die Taste (BUG-011).
                let step = if modifiers.shift() { 0.002 } else { 0.02 };
                let next = (self.t - step).clamp(0.0, 1.0);

                Some(
                    canvas::Action::publish((self.onchange)(from_t(
                        next,
                        self.min,
                        self.max,
                        self.taper,
                    )))
                    .and_capture(),
                )
            }

            _ => None,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bipolar_taper_has_zero_on_top_and_inverts() {
        let (min, max) = (-500.0, 1500.0);
        assert_eq!(to_t(0.0, min, max, Taper::Bipolar), 0.5);
        assert_eq!(to_t(max, min, max, Taper::Bipolar), 1.0);
        assert_eq!(to_t(min, min, max, Taper::Bipolar), 0.0);
        for v in [-500.0, -120.0, -3.0, 0.0, 1.0, 34.0, 300.0, 1500.0] {
            let back = from_t(to_t(v, min, max, Taper::Bipolar), min, max, Taper::Bipolar);
            assert!((back - v).abs() < 1e-2, "{v} -> {back}");
        }
    }

    #[test]
    fn bipolar_taper_is_fine_around_zero() {
        // One drag pixel near the user's 34 ms must move only a few ms.
        let (min, max) = (-500.0, 1500.0);
        let t = to_t(34.0, min, max, Taper::Bipolar);
        let next = from_t(t + 1.0 / DRAG_PIXELS, min, max, Taper::Bipolar);
        assert!(next - 34.0 < 10.0, "34 ms -> {next} ms per pixel");
    }
}

