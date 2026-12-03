//! Dyn-Panel: Modal-Overlay wie das Original (DynPanel.svelte).
//! Comp-Transfer-Canvas (150x150, -60..0 dBFS): Knee-Punkt ziehen
//! (threshold/makeup), Slope-Segment ziehen (ratio), Doppelklick = Comp-Reset.
//! Dazu Comp- und Gate-Knobs.

use std::time::{Duration, Instant};

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Border, Element, Length, Padding, Point, Rectangle, Renderer, Theme};

use lm_protocol::{CompParams, GateParams};

use crate::components::knob::{Knob, KnobColors, KnobId, Taper};

const CW: f32 = 150.0;
const CH: f32 = 150.0;
const DB_MIN: f32 = -60.0;
const DOUBLE_CLICK_TIME: Duration = Duration::from_millis(350);
const KNEE_HIT: f32 = 14.0;

pub const COMP_DEFAULTS: CompParams = CompParams {
    enabled: false,
    threshold_db: -18.0,
    ratio: 4.0,
    attack_ms: 20.0,
    release_ms: 100.0,
    makeup_db: 0.0,
};

pub const GATE_DEFAULTS: GateParams = GateParams {
    enabled: false,
    threshold_db: -40.0,
    attack_ms: 20.0,
    release_ms: 100.0,
    hold_ms: 50.0,
} ;

/// Meldungen des Dyn-Panels an die Anwendung.
#[derive(Debug, Clone, Copy)]
pub enum DynPanelMsg {
    CompKnob(KnobId, f32),
    GateKnob(KnobId, f32),
    ToggleComp,
    ToggleGate,
    ResetComp,
    ResetGate,
    /// Knee-Drag: neuer Threshold + Makeup (clampiert).
    CompDrag { threshold_db: f32, makeup_db: f32 },
    /// Slope-Drag: neuer Ratio.
    CompRatio(f32),
    /// Doppelklick ins Canvas: Comp-Parameter zurücksetzen (ohne Enable).
    ResetCompCanvas,
    Close,
}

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
}

fn amber_knobs() -> KnobColors {
    KnobColors {
        accent: palette::ACCENT,
        ..KnobColors::default()
    }
}

fn fmt_ms(v: f32) -> String {
    if v < 10.0 { format!("{v:.1} ms") } else { format!("{v:.0} ms") }
}

fn fmt_ratio(v: f32) -> String {
    format!("{v:.1}:1")
}

fn x_for(db: f32, w: f32) -> f32 {
    (db - DB_MIN) / (0.0 - DB_MIN) * w
}

fn y_for(db: f32, h: f32) -> f32 {
    h - (db - DB_MIN) / (0.0 - DB_MIN) * h
}

fn x_db(x: f32, w: f32) -> f32 {
    DB_MIN + x / w * (0.0 - DB_MIN)
}

fn y_db(y: f32, h: f32) -> f32 {
    DB_MIN + (h - y) / h * (0.0 - DB_MIN)
}

fn transfer(c: &CompParams, input: f32) -> f32 {
    if input <= c.threshold_db {
        input
    } else {
        c.threshold_db + (input - c.threshold_db) / c.ratio.max(1.0) + c.makeup_db
    }
}

/// Erstellt das Panel für einen Strip.
pub fn view<'a>(
    comp: &'a CompParams,
    gate: &'a GateParams,
    strip_label: &str,
) -> Element<'a, DynPanelMsg> {
    let header = row![
        text("DYNAMICS").size(12),
        text(strip_label.to_string()).size(12).color(palette::TEXT_2),
        button(text("X").size(11).color(palette::TEXT_2))
            .padding(Padding::from([4, 8]))
            .style(enbtn_button(false))
            .on_press(DynPanelMsg::Close),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // Canvas
    let canvas: Element<'static, DynPanelMsg> = Canvas::new(CompCanvas {
        comp: *comp,
        enabled: comp.enabled,
    })
    .width(Length::Fixed(CW))
    .height(Length::Fixed(CH))
    .into();

    // Comp-Knobs: zwei Reihen (3 + 2) wie im Original (DynPanel.svelte, Grid
    // mit 3 Spalten). Fünf Regler in einer Reihe sind breiter als das 340-px-
    // Panel; RELEASE wurde abgeschnitten (BUG-012).
    let comp_knobs = row![
        Knob::new(KnobId::CompThreshold, "THRESH", -60.0, 0.0, comp.threshold_db, -18.0,
            |v| DynPanelMsg::CompKnob(KnobId::CompThreshold, v))
            .format(|v| format!("{v:.1} dB")).colors(amber_knobs()).view(),
        Knob::new(KnobId::CompRatio, "RATIO", 1.0, 20.0, comp.ratio, 4.0,
            |v| DynPanelMsg::CompKnob(KnobId::CompRatio, v))
            .taper(Taper::Log).format(fmt_ratio).colors(amber_knobs()).view(),
        Knob::new(KnobId::CompMakeup, "MAKEUP", -12.0, 24.0, comp.makeup_db, 0.0,
            |v| DynPanelMsg::CompKnob(KnobId::CompMakeup, v))
            .format(|v| format!("{:.1} dB", (v * 2.0).round() / 2.0)).colors(amber_knobs()).view(),
    ]
    .spacing(6);

    let comp_knobs_2 = row![
        Knob::new(KnobId::CompAttack, "ATTACK", 0.1, 500.0, comp.attack_ms, 20.0,
            |v| DynPanelMsg::CompKnob(KnobId::CompAttack, v))
            .taper(Taper::Log).format(fmt_ms).colors(amber_knobs()).view(),
        Knob::new(KnobId::CompRelease, "RELEASE", 10.0, 2000.0, comp.release_ms, 100.0,
            |v| DynPanelMsg::CompKnob(KnobId::CompRelease, v))
            .taper(Taper::Log).format(fmt_ms).colors(amber_knobs()).view(),
    ]
    .spacing(6);

    let comp_controls = row![
        text("COMP").size(10).color(palette::TEXT_2),
        button(text(if comp.enabled { "ON" } else { "OFF" }).size(10))
            .padding(Padding::from([4, 10]))
            .style(enbtn_button(comp.enabled))
            .on_press(DynPanelMsg::ToggleComp),
        button(text("RESET").size(10))
            .padding(Padding::from([4, 10]))
            .style(enbtn_button(false))
            .on_press(DynPanelMsg::ResetComp),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // Gate-Knobs
    let gate_knobs = row![
        Knob::new(KnobId::GateThreshold, "THRESH", -70.0, 0.0, gate.threshold_db, -40.0,
            |v| DynPanelMsg::GateKnob(KnobId::GateThreshold, v))
            .format(|v| format!("{v:.1} dB")).colors(amber_knobs()).view(),
        Knob::new(KnobId::GateAttack, "ATTACK", 0.1, 500.0, gate.attack_ms, 20.0,
            |v| DynPanelMsg::GateKnob(KnobId::GateAttack, v))
            .taper(Taper::Log).format(fmt_ms).colors(amber_knobs()).view(),
        Knob::new(KnobId::GateRelease, "RELEASE", 10.0, 2000.0, gate.release_ms, 100.0,
            |v| DynPanelMsg::GateKnob(KnobId::GateRelease, v))
            .taper(Taper::Log).format(fmt_ms).colors(amber_knobs()).view(),
        Knob::new(KnobId::GateHold, "HOLD", 1.0, 1000.0, gate.hold_ms, 50.0,
            |v| DynPanelMsg::GateKnob(KnobId::GateHold, v))
            .taper(Taper::Log).format(fmt_ms).colors(amber_knobs()).view(),
    ]
    .spacing(6);

    let gate_controls = row![
        text("GATE").size(10).color(palette::TEXT_2),
        button(text(if gate.enabled { "ON" } else { "OFF" }).size(10))
            .padding(Padding::from([4, 10]))
            .style(enbtn_button(gate.enabled))
            .on_press(DynPanelMsg::ToggleGate),
        button(text("RESET").size(10))
            .padding(Padding::from([4, 10]))
            .style(enbtn_button(false))
            .on_press(DynPanelMsg::ResetGate),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    container(
        column![
            header,
            row![canvas, column![comp_controls, comp_knobs, comp_knobs_2].spacing(4)].spacing(10).align_y(Alignment::Center),
            column![gate_controls, gate_knobs].spacing(4),
        ]
        .spacing(10)
        .padding(12)
        .width(Length::Fixed(340.0)),
    )
    .style(panel_style)
    .into()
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

/// Drag-Zustand im Canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    Knee,
    Slope,
}

#[derive(Default)]
struct CanvasState {
    drag: Option<Drag>,
    /// Grab-Offset: Punkt im Element relativ zum Griff-Punkt.
    grab: (f32, f32),
    hover: usize, // 0 = none, 1 = knee, 2 = slope
    last_click: Option<Instant>,
}

struct CompCanvas {
    comp: CompParams,
    enabled: bool,
}

impl canvas::Program<DynPanelMsg> for CompCanvas {
    type State = CanvasState;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;

        frame.fill(&Path::rectangle(Point::ORIGIN, bounds.size()), palette::BG_0);

        // Grid alle 12 dB
        let grid = Stroke::default().with_color(palette::WHITE_FAINT).with_width(1.0);
        for db in [-48.0, -36.0, -24.0, -12.0, 0.0] {
            let x = x_for(db, w).round() + 0.5;
            frame.stroke(&Path::line(Point::new(x, 0.0), Point::new(x, h)), grid);
            let y = y_for(db, h).round() + 0.5;
            frame.stroke(&Path::line(Point::new(0.0, y), Point::new(w, y)), grid);
        }

        // Unity-Diagonale gestrichelt
        let unity = Path::new(|p| {
            let steps = 10;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let x = t * w;
                let y = h - t * h;
                if i % 2 == 0 { p.move_to(Point::new(x, y)); } else { p.line_to(Point::new(x, y)); }
            }
        });
        frame.stroke(&unity, Stroke::default().with_color(palette::WHITE_GRID).with_width(1.0));

        // Transfer-Kurve
        let curve = Path::new(|p| {
            let x0 = 0.0;
            let y0 = y_for(transfer(&self.comp, x_db(x0, w)), h);
            p.move_to(Point::new(x0, y0));
            let steps = 60;
            for i in 1..=steps {
                let in_db = DB_MIN + (0.0 - DB_MIN) * i as f32 / steps as f32;
                let x = x_for(in_db, w);
                let y = y_for(transfer(&self.comp, in_db).clamp(DB_MIN, 0.0), h);
                p.line_to(Point::new(x, y));
            }
        });
        frame.stroke(
            &curve,
            Stroke::default().with_color(if self.enabled { palette::ACCENT } else { palette::TEXT_2 }).with_width(2.0),
        );

        // Knee-Punkt
        let kx = x_for(self.comp.threshold_db, w);
        let ky = y_for(self.comp.threshold_db + self.comp.makeup_db, h);
        let knee = Point::new(kx, ky);
        let hl = state.drag == Some(Drag::Knee) || state.hover == 1;
        let kp = Path::circle(knee, 7.0);
        frame.fill(&kp, if self.enabled { palette::ACCENT_GLOW } else { palette::BG_3 });
        frame.stroke(
            &kp,
            Stroke::default().with_color(if hl { palette::ACCENT } else { palette::TEXT_2 }).with_width(if hl { 2.5 } else { 1.5 }),
        );

        // Slope-Marker am Kurvenende
        let sx = x_for(self.comp.threshold_db.max(-58.0) + 2.0, w).min(w - 4.0);
        let sy = y_for(transfer(&self.comp, x_db(sx, w)).clamp(DB_MIN, 0.0), h);
        let slope_pt = Point::new(sx, sy);
        frame.fill(
            &Path::circle(slope_pt, 3.0),
            if state.drag == Some(Drag::Slope) || state.hover == 2 { palette::ACCENT } else { palette::TEXT_2 },
        );

        vec![frame.into_geometry()]
    }

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<DynPanelMsg>> {
        let w = bounds.width;
        let h = bounds.height;
        let comp = self.comp;

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(pos) = cursor.position_in(bounds) else { return None };
                let hit = hit_test(&comp, pos, w, h);
                let now = Instant::now();
                if state.last_click.is_some_and(|last| now.duration_since(last) <= DOUBLE_CLICK_TIME) {
                    state.last_click = None;
                    state.drag = None;
                    return Some(canvas::Action::publish(DynPanelMsg::ResetCompCanvas).and_capture());
                }
                state.last_click = Some(now);
                match hit {
                    Some(Drag::Knee) => {
                        state.drag = Some(Drag::Knee);
                        state.grab = (
                            x_for(comp.threshold_db, w) - pos.x,
                            y_for(comp.threshold_db + comp.makeup_db, h) - pos.y,
                        );
                    }
                    Some(Drag::Slope) => {
                        state.drag = Some(Drag::Slope);
                        let sx = x_for(comp.threshold_db.max(-58.0) + 2.0, w).min(w - 4.0);
                        let sy = y_for(transfer(&comp, x_db(sx, w)).clamp(DB_MIN, 0.0), h);
                        state.grab = (pos.x - sx, pos.y - sy);
                    }
                    None => return None,
                }
                Some(canvas::Action::capture())
            }

            // Nur einen eigenen Drag beenden/einfangen – sonst verschluckt der
            // Canvas das Loslassen und nachfolgende Buttons lösen nie aus
            // (siehe BUG-001/BUG-002).
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.drag.is_some() =>
            {
                state.drag = None;
                Some(canvas::Action::capture())
            }

            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let Some(pos) = cursor.position_in(bounds) else { return Some(canvas::Action::capture()) };
                state.hover = match hit_test(&comp, pos, w, h) {
                    Some(Drag::Knee) => 1,
                    Some(Drag::Slope) => 2,
                    None => 0,
                };
                let Some(drag) = state.drag else { return Some(canvas::Action::capture()) };
                let (ox, oy) = state.grab;
                match drag {
                    Drag::Knee => {
                        let mx = pos.x + ox;
                        let my = pos.y + oy;
                        let threshold = x_db(mx, w).clamp(-60.0, 0.0);
                        let makeup = (y_db(my, h) - threshold) * 0.5;
                        let makeup = makeup.clamp(-12.0, 24.0);
                        Some(canvas::Action::publish(DynPanelMsg::CompDrag { threshold_db: threshold, makeup_db: makeup }).and_capture())
                    }
                    Drag::Slope => {
                        let mx = pos.x - ox;
                        let my = pos.y - oy;
                        let in_db = comp.threshold_db.max(-58.0) + 2.0;
                        let in_db = in_db.max(x_db(mx, w));
                        let out = y_db(my, h);
                        let delta_out = (out - comp.threshold_db - comp.makeup_db).max(0.15);
                        let ratio = ((in_db - comp.threshold_db) / delta_out).clamp(1.0, 20.0);
                        Some(canvas::Action::publish(DynPanelMsg::CompRatio(ratio)).and_capture())
                    }
                }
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
        if state.drag.is_some() {
            mouse::Interaction::Grabbing
        } else if state.hover != 0 {
            mouse::Interaction::Grab
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

/// Treffer-Test: Knee-Punkt (Distanz < KNEE_HIT) oder Slope-Segment.
fn hit_test(comp: &CompParams, pos: Point, w: f32, h: f32) -> Option<Drag> {
    let kx = x_for(comp.threshold_db, w);
    let ky = y_for(comp.threshold_db + comp.makeup_db, h);
    let dx = kx - pos.x;
    let dy = ky - pos.y;
    if (dx * dx + dy * dy).sqrt() < KNEE_HIT {
        return Some(Drag::Knee);
    }
    if pos.x > kx + 6.0 {
        let curve_y = y_for(transfer(comp, x_db(pos.x, w)).clamp(DB_MIN, 0.0), h);
        if (curve_y - pos.y).abs() < KNEE_HIT {
            return Some(Drag::Slope);
        }
    }
    None
}
