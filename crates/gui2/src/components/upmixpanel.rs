//! UPMIX-Fenster eines Busses (Rechtsklick auf UPMIX): Methode, Pegel,
//! Grenzfrequenzen, Verzögerung, LFE beim Heruntermischen, Format des Busses
//! und ein Lautsprecherbild mit dem Live-Pegel jedes Kanals.
//!
//! Was die Methoden tun, steht in `lm_dsp::upmix`; die Regler schicken
//! `SetBusUpmix` (gleitend in der Engine, kein Neuaufbau).

use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke, Text};
use iced::widget::{button, checkbox, column, container, pick_list, row, space, text};
use iced::{Alignment, Border, Color, Element, Length, Padding, Point, Rectangle, Renderer, Size, Theme};
use lm_protocol::{Channel, ChannelLayout, UpmixMethod, UpmixParams};

use crate::components::knob::{Knob, KnobColors, KnobId, Taper};
use crate::components::meter::MeterSnapshot;
use crate::components::strip_header::{format_text, FormatOption};
use crate::state::mixer::Format;

const PANEL_W: f32 = 430.0;
const KNOB_SPACING: f32 = 12.0;
const ROOM_W: f32 = 210.0;
const ROOM_H: f32 = 180.0;

/// Pegelbereich der Center-/Surround-/LFE-Regler (dB).
pub const LEVEL_MIN_DB: f32 = -24.0;
pub const LEVEL_MAX_DB: f32 = 6.0;

#[derive(Debug, Clone)]
pub enum UpmixPanelMsg {
    Method(UpmixMethod),
    Knob(KnobId, f32),
    DownmixLfe(bool),
    /// Format des Busses (`None` = Auto).
    Format(Option<ChannelLayout>),
    /// Alle Werte auf Standard, die Methode bleibt.
    Reset,
    Close,
}

/// Alles, was das Fenster zeigt.
pub struct UpmixView<'a> {
    pub bus_id: &'a str,
    pub bus_label: &'a str,
    pub upmix: &'a UpmixParams,
    pub format: &'a Format,
    pub meter: MeterSnapshot,
}

mod palette {
    use iced::Color;

    pub const BG_2: Color = Color { r: 0x17 as f32 / 255.0, g: 0x18 as f32 / 255.0, b: 0x1D as f32 / 255.0, a: 1.0 };
    pub const BG_3: Color = Color { r: 0x1E as f32 / 255.0, g: 0x20 as f32 / 255.0, b: 0x26 as f32 / 255.0, a: 1.0 };
    pub const BG_4: Color = Color { r: 0x26 as f32 / 255.0, g: 0x29 as f32 / 255.0, b: 0x32 as f32 / 255.0, a: 1.0 };
    pub const BORDER_1: Color = Color { r: 0x34 as f32 / 255.0, g: 0x37 as f32 / 255.0, b: 0x3F as f32 / 255.0, a: 1.0 };
    pub const TEXT_1: Color = Color { r: 0xE8 as f32 / 255.0, g: 0xEA as f32 / 255.0, b: 0xED as f32 / 255.0, a: 1.0 };
    pub const TEXT_2: Color = Color { r: 0x9B as f32 / 255.0, g: 0xA1 as f32 / 255.0, b: 0xAB as f32 / 255.0, a: 1.0 };
    pub const TEXT_3: Color = Color { r: 0x5C as f32 / 255.0, g: 0x61 as f32 / 255.0, b: 0x6B as f32 / 255.0, a: 1.0 };
    pub const ACCENT: Color = Color { r: 0xFF as f32 / 255.0, g: 0xB0 as f32 / 255.0, b: 0x20 as f32 / 255.0, a: 1.0 };
    pub const WHITE_FAINT: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.05 };
    pub const WHITE_GRID: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 };
    /// Pegelfarben wie im Meter.
    pub const GREEN: Color = Color::from_rgb(0.169, 0.851, 0.416);
    pub const AMBER: Color = Color::from_rgb(0.961, 0.722, 0.0);
    pub const RED: Color = Color::from_rgb(1.0, 0.271, 0.227);
}

/// Name einer Methode im Fenster.
pub fn method_label(m: UpmixMethod) -> &'static str {
    match m {
        UpmixMethod::Off => "Aus",
        UpmixMethod::Copy => "Kopie",
        UpmixMethod::Simple => "Einfach",
        UpmixMethod::Psd => "PSD",
    }
}

fn method_help(m: UpmixMethod) -> &'static str {
    match m {
        UpmixMethod::Off => "Stereo bleibt vorn (FL/FR), die übrigen Lautsprecher schweigen.",
        UpmixMethod::Copy => "Die Surround-Lautsprecher bekommen eine Kopie von links/rechts.",
        UpmixMethod::Simple => {
            "Center aus L+R, LFE aus den Tiefen, Surround als Kopie von links/rechts."
        }
        UpmixMethod::Psd => {
            "Gemeinsames (Stimmen) in den Center, Unterschiede (Raum, Hall) verzögert nach hinten."
        }
    }
}

/// Welche Regler eine Methode benutzt: Center, Center-Grenze, LFE (Pegel und
/// Grenze), Surround, Verzögerung.
fn used(m: UpmixMethod) -> [bool; 5] {
    match m {
        UpmixMethod::Off => [false; 5],
        UpmixMethod::Copy => [false, false, false, true, false],
        UpmixMethod::Simple => [true, false, true, true, false],
        UpmixMethod::Psd => [true, true, true, true, true],
    }
}

fn knob_colors(active: bool) -> KnobColors {
    let d = KnobColors::default();
    KnobColors { accent: if active { palette::ACCENT } else { d.bypassed }, ..d }
}

fn fmt_db(v: f32) -> String {
    format!("{v:+.1} dB")
}

fn fmt_hz(v: f32) -> String {
    if v >= 1000.0 { format!("{:.1} kHz", v / 1000.0) } else { format!("{v:.0} Hz") }
}

fn fmt_ms(v: f32) -> String {
    format!("{v:.0} ms")
}

pub fn view<'a>(v: UpmixView<'a>) -> Element<'a, UpmixPanelMsg> {
    let u = v.upmix;
    let header = row![
        text("UPMIX").size(12),
        text(format!("{} {}", v.bus_id, v.bus_label)).size(12).color(palette::TEXT_2),
        space().width(Length::Fill),
        button(text("×").size(12).color(palette::TEXT_2))
            .padding(Padding::from([2, 8]))
            .style(enbtn_button(false))
            .on_press(UpmixPanelMsg::Close),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // Format des Busses: dieselbe Auswahl wie der Knopf im Kopf.
    let mut options: Vec<FormatOption> = Vec::new();
    if v.format.can_auto {
        options.push(FormatOption(None));
    }
    options.extend(ChannelLayout::ALL.into_iter().map(|l| FormatOption(Some(l))));
    let selected = Some(FormatOption(if v.format.auto { None } else { Some(v.format.layout) }));
    let format_row = row![
        text("FORMAT").size(10).color(palette::TEXT_2),
        pick_list(options, selected, |o: FormatOption| UpmixPanelMsg::Format(o.0))
            .text_size(11)
            .padding([3, 8])
            .width(Length::Fixed(90.0)),
        text(if v.format.auto { format!("({})", format_text(v.format)) } else { String::new() })
            .size(10)
            .color(palette::TEXT_2),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let methods = [UpmixMethod::Off, UpmixMethod::Copy, UpmixMethod::Simple, UpmixMethod::Psd]
        .into_iter()
        .fold(row![text("METHODE").size(10).color(palette::TEXT_2)].spacing(6), |r, m| {
            r.push(
                button(text(method_label(m)).size(10))
                    .padding(Padding::from([4, 10]))
                    .style(enbtn_button(u.method == m))
                    .on_press(UpmixPanelMsg::Method(m)),
            )
        })
        .push(space().width(Length::Fill))
        .push(
            button(text("RESET").size(10))
                .padding(Padding::from([4, 10]))
                .style(enbtn_button(false))
                .on_press(UpmixPanelMsg::Reset),
        )
        .align_y(Alignment::Center);

    let [center_on, fc_on, lfe_on, surround_on, delay_on] = used(u.method);
    let knobs = row![
        Knob::new(KnobId::UpmixCenter, "CENTER", LEVEL_MIN_DB, LEVEL_MAX_DB, u.center_db, -3.0, |x| {
            UpmixPanelMsg::Knob(KnobId::UpmixCenter, x)
        })
        .format(fmt_db)
        .colors(knob_colors(center_on))
        .view(),
        Knob::new(KnobId::UpmixFcCutoff, "C-BAND", 1000.0, 20_000.0, u.fc_cutoff_hz, 12_000.0, |x| {
            UpmixPanelMsg::Knob(KnobId::UpmixFcCutoff, x)
        })
        .taper(Taper::Log)
        .format(fmt_hz)
        .colors(knob_colors(fc_on))
        .view(),
        Knob::new(KnobId::UpmixSurround, "SURR", LEVEL_MIN_DB, LEVEL_MAX_DB, u.surround_db, -3.0, |x| {
            UpmixPanelMsg::Knob(KnobId::UpmixSurround, x)
        })
        .format(fmt_db)
        .colors(knob_colors(surround_on))
        .view(),
        Knob::new(KnobId::UpmixDelay, "DELAY", 0.0, lm_protocol::UPMIX_MAX_REAR_DELAY_MS, u.rear_delay_ms, 12.0, |x| {
            UpmixPanelMsg::Knob(KnobId::UpmixDelay, x)
        })
        .format(fmt_ms)
        .colors(knob_colors(delay_on))
        .view(),
        Knob::new(KnobId::UpmixLfe, "LFE", LEVEL_MIN_DB, LEVEL_MAX_DB, u.lfe_db, 0.0, |x| {
            UpmixPanelMsg::Knob(KnobId::UpmixLfe, x)
        })
        .format(fmt_db)
        .colors(knob_colors(lfe_on))
        .view(),
        Knob::new(KnobId::UpmixLfeCutoff, "LFE-HZ", 40.0, 300.0, u.lfe_cutoff_hz, 150.0, |x| {
            UpmixPanelMsg::Knob(KnobId::UpmixLfeCutoff, x)
        })
        .taper(Taper::Log)
        .format(fmt_hz)
        .colors(knob_colors(lfe_on))
        .view(),
    ]
    .spacing(KNOB_SPACING);

    let surround = v.format.layout.channels() > 2;
    let mut notes = column![text(method_help(u.method)).size(10).color(palette::TEXT_2)].spacing(4);
    if !surround {
        notes = notes.push(
            text("Der Bus ist ".to_owned() + v.format.layout.label() + ": Upmix wirkt erst mit einem Surround-Format (z. B. 5.1).")
                .size(10)
                .color(palette::ACCENT),
        );
    }
    notes = notes.push(
        text("Hochgemischt werden Mono- und Stereo-Kanäle; Kanäle mit eigenem Surround-Format nicht.")
            .size(10)
            .color(palette::TEXT_3),
    );

    let downmix = checkbox(u.downmix_lfe)
        .label("LFE beim Heruntermischen einmischen (−10 dB)")
        .on_toggle(UpmixPanelMsg::DownmixLfe)
        .size(14)
        .text_size(10);
    let downmix = column![
        downmix,
        text("Gilt, wenn eine Quelle einen LFE hat und dieser Bus keinen (z. B. 5.1 auf 2.0).")
            .size(10)
            .color(palette::TEXT_3),
    ]
    .spacing(4);

    let room = Canvas::new(Room { layout: v.format.layout, meter: v.meter })
        .width(Length::Fixed(ROOM_W))
        .height(Length::Fixed(ROOM_H));

    let body = row![
        container(room).style(room_style),
        column![notes, downmix].spacing(12).width(Length::Fill),
    ]
    .spacing(14)
    // Feste Höhe: das Fenster springt beim Methodenwechsel nicht.
    .height(Length::Fixed(ROOM_H));

    container(
        column![
            header,
            format_row,
            methods,
            knobs,
            container(space()).height(Length::Fixed(1.0)).width(Length::Fill).style(divider_style),
            body,
        ]
        .spacing(12)
        .padding(12)
        .width(Length::Fixed(PANEL_W)),
    )
    .style(panel_style)
    .into()
}

/// Lage eines Lautsprechers im Raumbild (0..1, Hörer in der Mitte, vorn oben).
fn speaker_pos(c: Channel) -> (f32, f32) {
    match c {
        Channel::Mono | Channel::FC => (0.5, 0.12),
        Channel::FL => (0.2, 0.18),
        Channel::FR => (0.8, 0.18),
        Channel::LFE => (0.68, 0.34),
        Channel::LFE2 => (0.32, 0.34),
        Channel::SL => (0.1, 0.58),
        Channel::SR => (0.9, 0.58),
        Channel::RL => (0.24, 0.88),
        Channel::RR => (0.76, 0.88),
    }
}

fn level_color(db: f32) -> Color {
    if db >= -6.0 {
        palette::RED
    } else if db >= -18.0 {
        palette::AMBER
    } else {
        palette::GREEN
    }
}

/// Lautsprecherbild: jeder Kanal des Bus-Formats mit seinem RMS-Pegel.
struct Room {
    layout: ChannelLayout,
    meter: MeterSnapshot,
}

impl<M> canvas::Program<M> for Room {
    type State = ();

    fn draw(&self, _s: &(), renderer: &Renderer, _t: &Theme, bounds: Rectangle, _c: mouse::Cursor) -> Vec<Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        // Hörer
        let listener = Point::new(w * 0.5, h * 0.58);
        f.stroke(&Path::circle(listener, 9.0), Stroke::default().with_color(palette::WHITE_GRID).with_width(1.0));
        f.fill(&Path::circle(listener, 2.5), palette::TEXT_3);

        for (i, c) in self.layout.positions().iter().enumerate() {
            let (x, y) = speaker_pos(*c);
            let center = Point::new(x * w, y * h);
            // Mono und Stereo zeigt das Meter in zwei Balken: Kanal 0 genügt bei Mono.
            let db = if i < crate::components::meter::CH { self.meter.rms[i] } else { -90.0 };
            let peak = if i < crate::components::meter::CH { self.meter.peak[i] } else { -90.0 };
            let lit = ((db.max(-60.0) + 60.0) / 60.0).clamp(0.0, 1.0);
            let size = Size::new(30.0, 20.0);
            let top_left = Point::new(center.x - size.width / 2.0, center.y - size.height / 2.0);
            let body = Path::rounded_rectangle(top_left, size, 3.0.into());
            f.fill(&body, palette::BG_4);
            if lit > 0.0 {
                f.fill(&body, Color { a: 0.15 + 0.65 * lit, ..level_color(peak) });
            }
            f.stroke(
                &body,
                Stroke::default()
                    .with_color(if lit > 0.0 { level_color(peak) } else { palette::BORDER_1 })
                    .with_width(1.0),
            );
            f.fill_text(Text {
                content: c.spa_name().to_owned(),
                position: center,
                color: palette::TEXT_1,
                size: 9.0.into(),
                align_x: iced::widget::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        }
        // Rahmen des Raums
        f.stroke(
            &Path::rectangle(Point::new(0.5, 0.5), Size::new(w - 1.0, h - 1.0)),
            Stroke::default().with_color(palette::WHITE_FAINT).with_width(1.0),
        );
        vec![f.into_geometry()]
    }
}

fn room_style(_t: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(palette::BG_3)),
        border: Border { color: palette::BORDER_1, width: 1.0, radius: 3.0.into() },
        ..container::Style::default()
    }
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

/// Neue Upmix-Werte nach einem Regler (Wertebereiche wie die Regler).
pub fn apply_knob(u: &mut UpmixParams, id: KnobId, value: f32) {
    match id {
        KnobId::UpmixCenter => u.center_db = value.clamp(LEVEL_MIN_DB, LEVEL_MAX_DB),
        KnobId::UpmixSurround => u.surround_db = value.clamp(LEVEL_MIN_DB, LEVEL_MAX_DB),
        KnobId::UpmixLfe => u.lfe_db = value.clamp(LEVEL_MIN_DB, LEVEL_MAX_DB),
        KnobId::UpmixLfeCutoff => u.lfe_cutoff_hz = value.clamp(40.0, 300.0),
        KnobId::UpmixFcCutoff => u.fc_cutoff_hz = value.clamp(1000.0, 20_000.0),
        KnobId::UpmixDelay => u.rear_delay_ms = value.clamp(0.0, lm_protocol::UPMIX_MAX_REAR_DELAY_MS),
        _ => {}
    }
}

/// Werte auf Standard, Methode und LFE-Option bleiben.
pub fn reset(u: &UpmixParams) -> UpmixParams {
    UpmixParams { method: u.method, downmix_lfe: u.downmix_lfe, ..UpmixParams::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knobs_stay_inside_the_engine_ranges() {
        let mut u = UpmixParams::default();
        apply_knob(&mut u, KnobId::UpmixDelay, 500.0);
        assert_eq!(u.rear_delay_ms, lm_protocol::UPMIX_MAX_REAR_DELAY_MS);
        apply_knob(&mut u, KnobId::UpmixCenter, -100.0);
        assert_eq!(u.center_db, LEVEL_MIN_DB);
        apply_knob(&mut u, KnobId::UpmixLfeCutoff, 10.0);
        assert_eq!(u.lfe_cutoff_hz, 40.0);
        apply_knob(&mut u, KnobId::Limiter, 3.0); // fremder Regler: nichts
        let r = reset(&UpmixParams { method: UpmixMethod::Psd, downmix_lfe: true, ..u });
        assert_eq!(r.method, UpmixMethod::Psd);
        assert!(r.downmix_lfe);
        assert_eq!(r.rear_delay_ms, UpmixParams::default().rear_delay_ms);
    }

    /// Jede Position hat ihren Platz im Raumbild, keine zwei liegen aufeinander
    /// (außer Mono/FC, die nie im selben Format vorkommen).
    #[test]
    fn every_speaker_has_its_own_place() {
        for l in ChannelLayout::ALL {
            let pos: Vec<(f32, f32)> = l.positions().iter().map(|c| speaker_pos(*c)).collect();
            for (i, a) in pos.iter().enumerate() {
                for b in &pos[i + 1..] {
                    assert!((a.0 - b.0).abs() > 0.1 || (a.1 - b.1).abs() > 0.1, "{l:?}");
                }
            }
        }
    }
}
