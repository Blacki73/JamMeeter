//! Dyn-Panel: Modal-Overlay mit zwei getrennten Kennlinien (je 190x190,
//! −60..0 dBFS) – Kompressor oben, Gate darunter –, jeweils links neben den
//! eigenen Reglern; die Regler stehen in einem gemeinsamen Spaltenraster.
//! Kompressor: Knee-Punkt ziehen (threshold/makeup), Slope-Segment ziehen
//! (ratio). Gate: Griff an der Schwelle waagerecht ziehen. Doppelklick setzt
//! den jeweiligen Teil zurück. Im Hintergrund jeder Kennlinie der Pegelverlauf
//! der letzten ~5 s (Eingang/Ausgang dieser Stufe) und ein Live-Punkt.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{button, column, container, pick_list, row, space, text};
use iced::{Alignment, Border, Color, Element, Length, Padding, Point, Rectangle, Renderer, Size, Theme};

use lm_protocol::{CompParams, GateParams, GATE_RANGE_DEFAULT_DB, GATE_RANGE_MIN_DB};

use crate::components::knob::{Knob, KnobColors, KnobId, Taper};
use crate::utils::dyn_presets::DynPreset;

const CW: f32 = 190.0;
const CH: f32 = 190.0;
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
    range_db: lm_protocol::GATE_RANGE_DEFAULT_DB,
};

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
    /// Preset aus dem Dropdown (Manual: keine Änderung).
    Preset(DynPreset),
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

/// Gate-Tiefe; ganz unten schließt das Gate vollständig.
fn fmt_range(v: f32) -> String {
    if v <= GATE_RANGE_MIN_DB + 0.5 { "−∞ dB".into() } else { format!("{v:.0} dB") }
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

/// Kennlinie des Compressors: dieselbe Rechnung wie der eingebaute
/// Compressor (`lm_dsp::comp`), Makeup wirkt auf jeden Pegel.
fn transfer(c: &CompParams, input: f32) -> f32 {
    lm_dsp::comp::transfer(c, input)
}

/// Pegel-Verlauf hinter den Kennlinien: so viele Meter-Ticks (30 Hz ≈ 5 s).
pub const HISTORY_LEN: usize = 150;

/// Ein Eintrag des Verlaufs (dBFS): vor dem Gate, nach dem Gate (=
/// Kompressor-Eingang), nach dem Kompressor (siehe `EngineEvent::Dynamics`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynLevels {
    pub input: f32,
    pub gate: f32,
    pub output: f32,
}


/// Spaltenraster der Regler: COMP und GATE teilen sich die Spalten, gleiche
/// Parameter (THRESH, ATTACK, RELEASE) stehen bündig untereinander.
const KNOB_COLUMNS: f32 = 46.0;
const KNOB_SPACING: f32 = 6.0;
/// Kennlinie + Abstand + fünf Reglerspalten + Innenabstand.
const PANEL_W: f32 = CW + 16.0 + 5.0 * KNOB_COLUMNS + 4.0 * KNOB_SPACING + 24.0;

/// Erstellt das Panel für einen Strip. `history`: älteste zuerst.
pub fn view<'a>(
    comp: &'a CompParams,
    gate: &'a GateParams,
    strip_label: &str,
    history: Option<&VecDeque<DynLevels>>,
) -> Element<'a, DynPanelMsg> {
    let header = row![
        text("DYNAMICS").size(12),
        text(strip_label.to_string()).size(12).color(palette::TEXT_2),
        space().width(Length::Fill),
        button(text("×").size(12).color(palette::TEXT_2))
            .padding(Padding::from([2, 8]))
            .style(enbtn_button(false))
            .on_press(DynPanelMsg::Close),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // Preset-Auswahl wie im EQ-Fenster; „Manual“, sobald Gate und Compressor
    // zu keinem Preset passen.
    let presets = row![
        text("PRESET").size(10).color(palette::TEXT_2),
        pick_list(DynPreset::ALL, Some(DynPreset::detect(gate, comp)), DynPanelMsg::Preset)
            .text_size(11)
            .padding([3, 8])
            .width(Length::Fixed(150.0)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let levels: Vec<DynLevels> = history.map(|h| h.iter().copied().collect()).unwrap_or_default();
    // Gate: Eingang → nach dem Gate; Kompressor: nach dem Gate → Ausgang.
    let gate_hist: Vec<(f32, f32)> = levels.iter().map(|l| (l.input, l.gate)).collect();
    let comp_hist: Vec<(f32, f32)> = levels.iter().map(|l| (l.gate, l.output)).collect();

    let section = |enabled: bool, toggle: DynPanelMsg, reset: DynPanelMsg| {
        row![
            button(text(if enabled { "ON" } else { "OFF" }).size(10))
                .padding(Padding::from([4, 10]))
                .style(enbtn_button(enabled))
                .on_press(toggle),
            button(text("RESET").size(10))
                .padding(Padding::from([4, 10]))
                .style(enbtn_button(false))
                .on_press(reset),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
    };
    // Spalten: THRESH | RATIO/RANGE | ATTACK | RELEASE | MAKEUP/HOLD
    let comp_knobs = row![
        Knob::new(KnobId::CompThreshold, "THRESH", -60.0, 0.0, comp.threshold_db, -18.0,
            |v| DynPanelMsg::CompKnob(KnobId::CompThreshold, v))
            .format(|v| format!("{v:.1} dB")).colors(amber_knobs()).view(),
        Knob::new(KnobId::CompRatio, "RATIO", 1.0, 20.0, comp.ratio, 4.0,
            |v| DynPanelMsg::CompKnob(KnobId::CompRatio, v))
            .taper(Taper::Log).format(fmt_ratio).colors(amber_knobs()).view(),
        Knob::new(KnobId::CompAttack, "ATTACK", 0.1, 500.0, comp.attack_ms, 20.0,
            |v| DynPanelMsg::CompKnob(KnobId::CompAttack, v))
            .taper(Taper::Log).format(fmt_ms).colors(amber_knobs()).view(),
        Knob::new(KnobId::CompRelease, "RELEASE", 10.0, 2000.0, comp.release_ms, 100.0,
            |v| DynPanelMsg::CompKnob(KnobId::CompRelease, v))
            .taper(Taper::Log).format(fmt_ms).colors(amber_knobs()).view(),
        Knob::new(KnobId::CompMakeup, "MAKEUP", -12.0, 24.0, comp.makeup_db, 0.0,
            |v| DynPanelMsg::CompKnob(KnobId::CompMakeup, v))
            .format(|v| format!("{:.1} dB", (v * 2.0).round() / 2.0)).colors(amber_knobs()).view(),
    ]
    .spacing(KNOB_SPACING);

    let gate_knobs = row![
        Knob::new(KnobId::GateThreshold, "THRESH", -70.0, 0.0, gate.threshold_db, -40.0,
            |v| DynPanelMsg::GateKnob(KnobId::GateThreshold, v))
            .format(|v| format!("{v:.1} dB")).colors(amber_knobs()).view(),
        Knob::new(KnobId::GateRange, "RANGE", GATE_RANGE_MIN_DB, 0.0, gate.range_db, GATE_RANGE_DEFAULT_DB,
            |v| DynPanelMsg::GateKnob(KnobId::GateRange, v))
            .format(fmt_range).colors(amber_knobs()).view(),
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
    .spacing(KNOB_SPACING);

    let comp_row = stage_row(
        "Compressor",
        Stage::Comp(*comp),
        comp_hist,
        column![section(comp.enabled, DynPanelMsg::ToggleComp, DynPanelMsg::ResetComp), comp_knobs].spacing(8),
    );
    let gate_row = stage_row(
        "Gate",
        Stage::Gate(*gate),
        gate_hist,
        column![section(gate.enabled, DynPanelMsg::ToggleGate, DynPanelMsg::ResetGate), gate_knobs].spacing(8),
    );

    container(
        column![
            header,
            presets,
            comp_row,
            container(space()).height(Length::Fixed(1.0)).width(Length::Fill).style(divider_style),
            gate_row,
        ]
        .spacing(10)
        .padding(12)
        .width(Length::Fixed(PANEL_W)),
    )
    .style(panel_style)
    .into()
}

/// Eine Stufe: Überschrift, darunter Kennlinie mit Legende links, Regler rechts.
fn stage_row<'a>(
    title: &'static str,
    stage: Stage,
    history: Vec<(f32, f32)>,
    controls: iced::widget::Column<'a, DynPanelMsg>,
) -> Element<'a, DynPanelMsg> {
    let live = history.last().copied().filter(|(i, _)| *i > DB_MIN);
    let canvas: Element<'static, DynPanelMsg> = Canvas::new(StageCanvas { stage, history })
        .width(Length::Fixed(CW))
        .height(Length::Fixed(CH))
        .into();

    let swatch = |c: Color| {
        container(space()).width(Length::Fixed(8.0)).height(Length::Fixed(8.0)).style(move |_t: &Theme| container::Style {
            background: Some(iced::Background::Color(c)),
            ..container::Style::default()
        })
    };
    let readout = match live {
        Some((i, o)) => format!("{i:.1} → {o:.1} dB"),
        None => "kein Signal".to_string(),
    };
    let legend = row![
        swatch(HIST_IN), text("ein").size(9).color(palette::TEXT_3),
        swatch(HIST_OUT), text("aus").size(9).color(palette::TEXT_3),
        swatch(LIVE), text("jetzt").size(9).color(palette::TEXT_3),
        space().width(Length::Fill),
        text(readout).size(9).color(palette::TEXT_2).wrapping(iced::widget::text::Wrapping::None),
    ]
    .spacing(4)
    .align_y(Alignment::Center)
    .width(Length::Fixed(CW));

    column![
        text(title).size(11).color(palette::TEXT_1),
        row![column![canvas, legend].spacing(5), controls]
            .spacing(16)
            .align_y(Alignment::Center),
    ]
    .spacing(6)
    .into()
}

fn divider_style(_t: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(palette::BORDER_1)),
        ..container::Style::default()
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

/// Welche Stufe eine Kennlinie zeigt.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    Comp(CompParams),
    Gate(GateParams),
}

/// Drag-Zustand im Canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    Knee,
    Slope,
    Gate,
}

#[derive(Default)]
struct CanvasState {
    drag: Option<Drag>,
    /// Grab-Offset: Punkt im Element relativ zum Griff-Punkt.
    grab: (f32, f32),
    hover: Option<Drag>,
    last_click: Option<Instant>,
}

struct StageCanvas {
    stage: Stage,
    /// (Eingang, Ausgang) dieser Stufe, älteste zuerst.
    history: Vec<(f32, f32)>,
}

/// Verlauf: Eingang (grau) und Ausgang (grün) der Stufe, wie die EQ-Analyse.
const HIST_IN: Color = Color { r: 0.62, g: 0.65, b: 0.70, a: 0.22 };
const HIST_OUT: Color = Color { r: 0.17, g: 0.85, b: 0.42, a: 0.30 };
const LIVE: Color = Color { r: 0.17, g: 0.85, b: 0.42, a: 1.0 };

/// Kennlinie des Gates allein: unterhalb der Schwelle um `range_db` tiefer
/// (dieselbe Rechnung wie das eingebaute Gate, `lm_dsp::gate`).
fn gate_transfer(g: &GateParams, input: f32) -> f32 {
    lm_dsp::gate::transfer(g, input)
}

/// Gate-Griff: auf der Kennlinie an der Schwelle (Oberkante der Stufe, dort
/// öffnet das Gate). Die Schwelle kann bis −70 dB reichen; gezeigt wird ab −60.
fn gate_handle(g: &GateParams, w: f32, h: f32) -> Point {
    let t = g.threshold_db.clamp(DB_MIN, 0.0);
    Point::new(x_for(t, w), y_for(t, h))
}

fn slope_point(c: &CompParams, w: f32, h: f32) -> Point {
    let sx = x_for(c.threshold_db.max(-58.0) + 2.0, w).min(w - 4.0);
    Point::new(sx, y_for(transfer(c, x_db(sx, w)).clamp(DB_MIN, 0.0), h))
}

impl canvas::Program<DynPanelMsg> for StageCanvas {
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

        // Pegelverlauf im Hintergrund: neuester Wert rechts, gleiche dB-Höhe
        // wie die Ausgangsachse der Kennlinie.
        let bw = w / HISTORY_LEN as f32;
        let n = self.history.len();
        for (i, &(input, output)) in self.history.iter().enumerate() {
            let x = w - (n - i) as f32 * bw;
            for (db, color) in [(input, HIST_IN), (output, HIST_OUT)] {
                if db > DB_MIN {
                    let y = y_for(db.min(0.0), h);
                    frame.fill(&Path::rectangle(Point::new(x, y), Size::new(bw + 0.3, h - y)), color);
                }
            }
        }

        // Grid alle 12 dB mit Beschriftung
        let grid = Stroke::default().with_color(palette::WHITE_FAINT).with_width(1.0);
        for db in [-48.0, -36.0, -24.0, -12.0, 0.0] {
            let x = x_for(db, w).round() + 0.5;
            frame.stroke(&Path::line(Point::new(x, 0.0), Point::new(x, h)), grid);
            let y = y_for(db, h).round() + 0.5;
            frame.stroke(&Path::line(Point::new(0.0, y), Point::new(w, y)), grid);
            if db < 0.0 {
                frame.fill_text(canvas::Text {
                    content: format!("{db:.0}"),
                    position: Point::new(3.0, y + 2.0),
                    color: palette::TEXT_3,
                    size: 9.0.into(),
                    ..canvas::Text::default()
                });
            }
        }

        // Unity-Diagonale gestrichelt
        let unity = Path::new(|p| {
            let steps = 10;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let (x, y) = (t * w, h - t * h);
                if i % 2 == 0 { p.move_to(Point::new(x, y)); } else { p.line_to(Point::new(x, y)); }
            }
        });
        frame.stroke(&unity, Stroke::default().with_color(palette::WHITE_GRID).with_width(1.0));

        let curve_color = |on: bool| if on { palette::ACCENT } else { palette::TEXT_2 };
        let curve = |f: &dyn Fn(f32) -> f32, from: f32, to: f32| {
            Path::new(|p| {
                let steps = 60;
                for i in 0..=steps {
                    let in_db = from + (to - from) * i as f32 / steps as f32;
                    let pt = Point::new(x_for(in_db, w), y_for(f(in_db).clamp(DB_MIN, 0.0), h));
                    if i == 0 { p.move_to(pt); } else { p.line_to(pt); }
                }
            })
        };

        match self.stage {
            Stage::Comp(c) => {
                frame.stroke(&curve(&|x| transfer(&c, x), DB_MIN, 0.0), Stroke::default().with_color(curve_color(c.enabled)).with_width(2.0));

                // Knee-Punkt
                let knee = Point::new(x_for(c.threshold_db, w), y_for(c.threshold_db + c.makeup_db, h));
                let hl = state.drag == Some(Drag::Knee) || state.hover == Some(Drag::Knee);
                let kp = Path::circle(knee, 7.0);
                frame.fill(&kp, if c.enabled { palette::ACCENT_GLOW } else { palette::BG_3 });
                frame.stroke(&kp, Stroke::default().with_color(if hl { palette::ACCENT } else { palette::TEXT_2 }).with_width(if hl { 2.5 } else { 1.5 }));

                // Slope-Marker am Kurvenende
                let sp = slope_point(&c, w, h);
                frame.fill(
                    &Path::circle(sp, 3.0),
                    if state.drag == Some(Drag::Slope) || state.hover == Some(Drag::Slope) { palette::ACCENT } else { palette::TEXT_2 },
                );
            }
            Stage::Gate(g) => {
                let t = g.threshold_db.clamp(DB_MIN, 0.0);
                let stroke = Stroke::default().with_color(curve_color(g.enabled)).with_width(2.0);
                frame.stroke(&curve(&|x| gate_transfer(&g, x), DB_MIN, t), stroke);
                frame.stroke(&curve(&|x| x, t, 0.0), stroke);
                // Senkrechte Stufe an der Schwelle.
                let top = gate_handle(&g, w, h);
                let bottom = Point::new(top.x, y_for(gate_transfer(&g, t - 1e-3).clamp(DB_MIN, 0.0), h));
                frame.stroke(&Path::line(bottom, top), Stroke::default().with_color(curve_color(g.enabled)).with_width(1.0));

                // Griff: Quadrat an der Oberkante der Stufe
                let hl = state.drag == Some(Drag::Gate) || state.hover == Some(Drag::Gate);
                let q = Path::rectangle(Point::new(top.x - 5.0, top.y - 5.0), Size::new(10.0, 10.0));
                frame.fill(&q, if g.enabled { palette::ACCENT_GLOW } else { palette::BG_3 });
                frame.stroke(&q, Stroke::default().with_color(if hl { palette::ACCENT } else { palette::TEXT_2 }).with_width(if hl { 2.0 } else { 1.2 }));
            }
        }

        // Live-Punkt: wo das Signal gerade arbeitet (Eingang → Ausgang).
        if let Some(&(input, output)) = self.history.last() {
            if input > DB_MIN {
                let p = Point::new(x_for(input.min(0.0), w), y_for(output.clamp(DB_MIN, 0.0), h));
                frame.fill(&Path::circle(p, 7.0), Color { a: 0.25, ..LIVE });
                frame.fill(&Path::circle(p, 3.5), LIVE);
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
    ) -> Option<canvas::Action<DynPanelMsg>> {
        let w = bounds.width;
        let h = bounds.height;

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pos = cursor.position_in(bounds)?;
                let hit = hit_test(&self.stage, pos, w, h);
                let now = Instant::now();
                if state.last_click.is_some_and(|last| now.duration_since(last) <= DOUBLE_CLICK_TIME) {
                    state.last_click = None;
                    state.drag = None;
                    let msg = match self.stage {
                        Stage::Comp(_) => DynPanelMsg::ResetCompCanvas,
                        Stage::Gate(_) => DynPanelMsg::ResetGate,
                    };
                    return Some(canvas::Action::publish(msg).and_capture());
                }
                state.last_click = Some(now);
                let grip = match (hit?, self.stage) {
                    (Drag::Knee, Stage::Comp(c)) => Point::new(x_for(c.threshold_db, w), y_for(c.threshold_db + c.makeup_db, h)),
                    (Drag::Slope, Stage::Comp(c)) => slope_point(&c, w, h),
                    (Drag::Gate, Stage::Gate(g)) => gate_handle(&g, w, h),
                    _ => return None,
                };
                state.grab = (grip.x - pos.x, grip.y - pos.y);
                state.drag = hit;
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
                state.hover = hit_test(&self.stage, pos, w, h);
                let Some(drag) = state.drag else { return Some(canvas::Action::capture()) };
                let (mx, my) = (pos.x + state.grab.0, pos.y + state.grab.1);
                let msg = match (drag, self.stage) {
                    (Drag::Knee, Stage::Comp(_)) => {
                        let threshold = x_db(mx, w).clamp(-60.0, 0.0);
                        let makeup = ((y_db(my, h) - threshold) * 0.5).clamp(-12.0, 24.0);
                        DynPanelMsg::CompDrag { threshold_db: threshold, makeup_db: makeup }
                    }
                    (Drag::Slope, Stage::Comp(c)) => {
                        let in_db = (c.threshold_db.max(-58.0) + 2.0).max(x_db(mx, w));
                        let delta_out = (y_db(my, h) - c.threshold_db - c.makeup_db).max(0.15);
                        DynPanelMsg::CompRatio(((in_db - c.threshold_db) / delta_out).clamp(1.0, 20.0))
                    }
                    (Drag::Gate, Stage::Gate(_)) => {
                        DynPanelMsg::GateKnob(KnobId::GateThreshold, x_db(mx, w).clamp(DB_MIN, 0.0))
                    }
                    _ => return Some(canvas::Action::capture()),
                };
                Some(canvas::Action::publish(msg).and_capture())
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
        } else if state.hover.is_some() && cursor.is_over(bounds) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }
}

/// Treffer-Test je Stufe: Kompressor – Knee-Punkt, dann Slope-Segment;
/// Gate – Griff an der Schwelle.
fn hit_test(stage: &Stage, pos: Point, w: f32, h: f32) -> Option<Drag> {
    let near = |p: Point| ((p.x - pos.x).powi(2) + (p.y - pos.y).powi(2)).sqrt() < KNEE_HIT;
    match stage {
        Stage::Comp(c) => {
            let kx = x_for(c.threshold_db, w);
            if near(Point::new(kx, y_for(c.threshold_db + c.makeup_db, h))) {
                return Some(Drag::Knee);
            }
            if pos.x > kx + 6.0 {
                let curve_y = y_for(transfer(c, x_db(pos.x, w)).clamp(DB_MIN, 0.0), h);
                if (curve_y - pos.y).abs() < KNEE_HIT {
                    return Some(Drag::Slope);
                }
            }
            None
        }
        Stage::Gate(g) => near(gate_handle(g, w, h)).then_some(Drag::Gate),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makeup_lifts_the_whole_curve_without_a_jump_at_the_knee() {
        let c = CompParams { threshold_db: -18.0, ratio: 4.0, makeup_db: 6.0, ..COMP_DEFAULTS };
        assert_eq!(transfer(&c, -50.0), -44.0);
        assert!((transfer(&c, -18.001) - transfer(&c, -17.999)).abs() < 0.01, "continuous at the knee");
        assert_eq!(transfer(&c, -10.0), -18.0 + 8.0 / 4.0 + 6.0);
    }

    #[test]
    fn gate_curve_drops_by_the_reduction_below_the_threshold() {
        let g = GateParams { threshold_db: -40.0, ..GATE_DEFAULTS };
        assert_eq!(gate_transfer(&g, -30.0), -30.0);
        assert_eq!(gate_transfer(&g, -50.0), -50.0 + g.range_db);
    }

    #[test]
    fn gate_handle_sits_on_the_diagonal_at_the_threshold() {
        let g = GateParams { threshold_db: -40.0, ..GATE_DEFAULTS };
        let p = gate_handle(&g, CW, CH);
        assert!((x_db(p.x, CW) - -40.0).abs() < 1e-3 && (y_db(p.y, CH) - -40.0).abs() < 1e-3);
        assert_eq!(hit_test(&Stage::Gate(g), p, CW, CH), Some(Drag::Gate));
        // Kein Gate-Griff in der Kompressor-Kennlinie.
        assert_ne!(hit_test(&Stage::Comp(COMP_DEFAULTS), p, CW, CH), Some(Drag::Gate));
    }

    #[test]
    fn gate_threshold_below_the_graph_is_shown_at_its_edge() {
        let g = GateParams { threshold_db: -70.0, ..GATE_DEFAULTS };
        assert_eq!(gate_handle(&g, CW, CH), Point::new(0.0, CH));
    }
}
