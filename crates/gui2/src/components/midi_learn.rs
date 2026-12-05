//! Lernmodus der MIDI-Steuerung (docs/PlanMidiLearn.md, Phase 3).
//!
//! [`wrap`] legt sich um ein Bedienelement (Fader, Knopf, Regler). Ohne
//! Lernmodus gibt es das Element unverändert zurück und kostet nichts. Im
//! Lernmodus fängt die Hülle die Maus ab (Klicks verändern keine Werte),
//! zeichnet um jede Zone einen Rahmen und auf belegten Zonen eine Marke
//! („CC 7“). Linksklick wählt die Zone zum Lernen, Rechtsklick entfernt ihre
//! Verknüpfungen. Ein Regler mit An/Aus (GATE, COMP, LIM) hat zwei Zonen:
//! oben den Wert, unten die Beschriftung (An/Aus).

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self as core_renderer, Quad, Renderer as _};
use iced::advanced::text::{self as core_text, Renderer as _};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{overlay, Clipboard, Shell};
use iced::widget::container;
use iced::{alignment, mouse, Border, Element, Event, Font, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector};
use lm_i18n::tr;
use lm_protocol::{MidiBinding, MidiMode, MidiTarget};

use crate::theme::{alpha, s, t};

/// Was die Strips im Lernmodus wissen müssen.
#[derive(Debug, Clone, Copy, Default)]
pub struct Learn<'a> {
    /// Verknüpfungen des Profils.
    pub bindings: &'a [MidiBinding],
    /// Ziel, das auf eine Nachricht vom Gerät wartet.
    pub waiting: Option<MidiTarget>,
    /// Blinkphase des wartenden Rahmens.
    pub blink: bool,
}

impl Learn<'_> {
    fn bound<'s>(&'s self, target: &MidiTarget) -> impl Iterator<Item = &'s MidiBinding> + 's {
        let target = *target;
        self.bindings.iter().filter(move |b| b.target == target)
    }

    /// Marke einer Zone: erste Quelle, bei mehreren „+n“.
    pub fn badge(&self, target: &MidiTarget) -> Option<String> {
        let mut bound = self.bound(target);
        let first = bound.next()?;
        let more = bound.count();
        Some(if more == 0 { first.source.short_label() } else { format!("{} +{more}", first.source.short_label()) })
    }
}

/// Text der Marke für `width` px: ganz, sonst ohne Leerzeichen, sonst ohne
/// Kanal und Zusatz („CC 7/2 +1“ → „CC7/2+1“ → „CC7“).
fn fit_badge(badge: &str, width: f32) -> String {
    let fits = |s: &str| s.chars().count() as f32 * CHAR_WIDTH + 2.0 <= width;
    if fits(badge) {
        return badge.to_owned();
    }
    let tight: String = badge.chars().filter(|c| *c != ' ').collect();
    if fits(&tight) {
        return tight;
    }
    tight.split(['/', '+']).next().unwrap_or_default().to_owned()
}

/// Lernaktion einer Zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LearnMsg {
    /// Linksklick: auf die nächste Nachricht vom Gerät warten (nochmal: abbrechen).
    Select(MidiTarget),
    /// Rechtsklick: Verknüpfungen dieses Ziels entfernen.
    Clear(MidiTarget),
}

/// Ein waagrechter Streifen des Elements, von `top` bis `bottom` (px ab der
/// Oberkante; `None` = bis unten).
#[derive(Debug, Clone, Copy)]
pub struct Zone {
    pub top: f32,
    pub bottom: Option<f32>,
    pub target: MidiTarget,
}

impl Zone {
    /// Das ganze Element.
    pub fn whole(target: MidiTarget) -> Self {
        Self { top: 0.0, bottom: None, target }
    }

    /// Streifen `top..bottom`.
    pub fn band(top: f32, bottom: f32, target: MidiTarget) -> Self {
        Self { top, bottom: Some(bottom), target }
    }

    /// Ab `top` bis unten.
    pub fn below(top: f32, target: MidiTarget) -> Self {
        Self { top, bottom: None, target }
    }
}

/// Name der Art, für Tooltip und Einstellungen.
pub fn mode_name(mode: MidiMode) -> &'static str {
    match mode {
        MidiMode::Absolute => tr!("Absolute"),
        MidiMode::Toggle => tr!("Toggle"),
        MidiMode::Momentary => tr!("Momentary"),
    }
}

/// Hülle um `child`; ohne Lernmodus (`learn` = `None`) ist es `child` selbst.
pub fn wrap<'a, M: Clone + 'a>(
    child: impl Into<Element<'a, M>>,
    learn: Option<Learn<'_>>,
    zones: Vec<Zone>,
    on: impl Fn(LearnMsg) -> M,
) -> Element<'a, M> {
    let child = child.into();
    let Some(learn) = learn else { return child };
    let mut tip: Vec<String> = Vec::new();
    let zones: Vec<ZoneView<M>> = zones
        .into_iter()
        .map(|z| {
            for b in learn.bound(&z.target) {
                let device = b.device.as_deref().unwrap_or(tr!("any device"));
                tip.push(format!("{} · {} · {}", b.source.short_label(), device, mode_name(b.mode)));
            }
            let badge = learn.badge(&z.target);
            ZoneView {
                top: z.top,
                bottom: z.bottom,
                waiting: learn.waiting == Some(z.target),
                clear: badge.is_some().then(|| on(LearnMsg::Clear(z.target))),
                select: on(LearnMsg::Select(z.target)),
                badge,
            }
        })
        .collect();
    let frame: Element<'a, M> = Element::new(LearnFrame { content: child, zones, blink: learn.blink });
    if tip.is_empty() {
        return frame;
    }
    tip.push(tr!("Right click: remove").to_owned());
    iced::widget::tooltip(
        frame,
        container(crate::theme::text(tip.join("\n")).size(10).color(t().text_1)).padding(6).style(|_t: &Theme| container::Style {
            background: Some(iced::Background::Color(t().surface)),
            border: Border { color: t().border, width: s().border, radius: s().radius_mid.into() },
            ..container::Style::default()
        }),
        iced::widget::tooltip::Position::Top,
    )
    .into()
}

struct ZoneView<M> {
    top: f32,
    bottom: Option<f32>,
    waiting: bool,
    badge: Option<String>,
    select: M,
    clear: Option<M>,
}

impl<M> ZoneView<M> {
    fn rect(&self, b: Rectangle) -> Rectangle {
        let top = self.top.min(b.height);
        let bottom = self.bottom.map_or(b.height, |v| v.min(b.height)).max(top);
        Rectangle { x: b.x, y: b.y + top, width: b.width, height: bottom - top }
    }
}

struct LearnFrame<'a, M> {
    content: Element<'a, M>,
    zones: Vec<ZoneView<M>>,
    blink: bool,
}

impl<M> LearnFrame<'_, M> {
    fn zone_at(&self, bounds: Rectangle, p: Point) -> Option<&ZoneView<M>> {
        self.zones.iter().find(|z| z.rect(bounds).contains(p))
    }
}

/// Höhe der Marke und Schriftgröße darin.
const BADGE_HEIGHT: f32 = 10.0;
const BADGE_TEXT: f32 = 8.0;
/// Breite eines Zeichens der Marke (Monospace, 8 px).
const CHAR_WIDTH: f32 = BADGE_TEXT * 0.6;
/// Bis zu dieser Höhe (Knöpfe, Reglerbeschriftung) füllt die Marke die Zone.
const SMALL_ZONE: f32 = 24.0;

impl<M: Clone> Widget<M, Theme, Renderer> for LearnFrame<'_, M> {
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        self.content.as_widget_mut().operate(tree, layout, renderer, operation);
    }

    #[allow(clippy::too_many_arguments)]
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let Event::Mouse(mouse_event) = event else {
            self.content.as_widget_mut().update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
            return;
        };
        // Loslassen immer durchreichen: ein Ziehen, das vor dem Lernmodus
        // begann, endet sauber.
        if matches!(mouse_event, mouse::Event::ButtonReleased(_)) {
            self.content.as_widget_mut().update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
        }
        let bounds = layout.bounds();
        let Some(p) = cursor.position_over(bounds) else { return };
        match mouse_event {
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                if let Some(z) = self.zone_at(bounds, p) {
                    shell.publish(z.select.clone());
                }
                shell.capture_event();
            }
            mouse::Event::ButtonPressed(mouse::Button::Right) => {
                if let Some(msg) = self.zone_at(bounds, p).and_then(|z| z.clear.clone()) {
                    shell.publish(msg);
                }
                shell.capture_event();
            }
            mouse::Event::WheelScrolled { .. } => shell.capture_event(),
            mouse::Event::CursorMoved { .. } => shell.request_redraw(),
            _ => {}
        }
    }

    fn mouse_interaction(&self, _tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, _viewport: &Rectangle, _renderer: &Renderer) -> mouse::Interaction {
        match cursor.position_over(layout.bounds()) {
            Some(p) if self.zone_at(layout.bounds(), p).is_some() => mouse::Interaction::Pointer,
            _ => mouse::Interaction::None,
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &core_renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        // Das Element ohne Maus: kein Hover, der Lernrahmen zeigt es.
        self.content.as_widget().draw(tree, renderer, theme, style, layout, mouse::Cursor::Unavailable, viewport);
        let bounds = layout.bounds();
        let hover = cursor.position_over(bounds);
        // Eigene Ebene: sonst lägen die Canvas-Bilder (Fader, Regler) darüber.
        renderer.with_layer(bounds.expand(1.0), |renderer| {
            for z in &self.zones {
                let r = z.rect(bounds);
                if r.height <= 0.0 {
                    continue;
                }
                let hovered = hover.is_some_and(|p| r.contains(p));
                let (color, width) = if z.waiting {
                    (alpha(t().accent, if self.blink { 1.0 } else { 0.35 }), 2.0)
                } else if z.badge.is_some() {
                    (t().control, 1.0)
                } else {
                    (alpha(t().control, 0.5), 1.0)
                };
                let fill = if hovered || z.waiting { alpha(if z.waiting { t().accent } else { t().control }, 0.15) } else { iced::Color::TRANSPARENT };
                renderer.fill_quad(
                    Quad { bounds: r, border: Border { color, width, radius: s().radius_small.into() }, ..Quad::default() },
                    fill,
                );
                let Some(badge) = &z.badge else { continue };
                // Kleine Zone: die Marke füllt sie (der Knopf ist an seinem
                // Platz erkennbar, der Tooltip nennt alles). Große Zone (Fader,
                // Drehknopf): Marke oben rechts.
                let (rect, badge) = if r.height <= SMALL_ZONE {
                    (r, fit_badge(badge, r.width))
                } else {
                    let w = (badge.chars().count() as f32 * CHAR_WIDTH + 4.0).min(r.width);
                    (Rectangle { x: r.x + r.width - w, y: r.y, width: w, height: BADGE_HEIGHT }, fit_badge(badge, r.width))
                };
                renderer.fill_quad(
                    Quad { bounds: rect, border: Border { radius: s().radius_small.into(), ..Border::default() }, ..Quad::default() },
                    t().control,
                );
                renderer.fill_text(
                    core_text::Text {
                        content: badge,
                        bounds: rect.size(),
                        size: Pixels(BADGE_TEXT),
                        line_height: core_text::LineHeight::Absolute(Pixels(BADGE_HEIGHT)),
                        font: Font::MONOSPACE,
                        align_x: core_text::Alignment::Center,
                        align_y: alignment::Vertical::Center,
                        shaping: core_text::Shaping::Basic,
                        wrapping: core_text::Wrapping::None,
                    },
                    rect.center(),
                    t().text_on_color,
                    rect,
                );
            }
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(tree, layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lm_protocol::{MidiControl, MidiKind, MidiSource};

    fn binding(number: u8, target: MidiTarget) -> MidiBinding {
        MidiBinding { device: None, source: MidiSource { kind: MidiKind::Cc, channel: 0, number }, target, mode: MidiMode::Absolute }
    }

    #[test]
    fn badge_shows_the_first_source_and_how_many_more() {
        let gain = MidiTarget::strip(MidiControl::Gain, 1);
        let mute = MidiTarget::strip(MidiControl::Mute, 1);
        let bindings = [binding(7, gain), binding(8, gain), binding(9, gain)];
        let learn = Learn { bindings: &bindings, ..Learn::default() };
        assert_eq!(learn.badge(&gain).as_deref(), Some("CC 7 +2"));
        assert_eq!(learn.badge(&mute), None);
    }

    #[test]
    fn badges_shrink_to_fit_narrow_buttons() {
        assert_eq!(fit_badge("CC 7", 60.0), "CC 7");
        assert_eq!(fit_badge("N 36/10", 32.0), "N36/10");
        assert_eq!(fit_badge("N 36/10 +1", 32.0), "N36");
        assert_eq!(fit_badge("CC 7 +2", 60.0), "CC 7 +2");
    }

    #[test]
    fn zones_split_a_knob_into_value_and_switch() {
        let b = Rectangle { x: 10.0, y: 100.0, width: 46.0, height: 44.0 };
        let top: ZoneView<()> = ZoneView { top: 0.0, bottom: Some(28.0), waiting: false, badge: None, select: (), clear: None };
        let low: ZoneView<()> = ZoneView { top: 28.0, bottom: None, waiting: false, badge: None, select: (), clear: None };
        assert_eq!(top.rect(b), Rectangle { x: 10.0, y: 100.0, width: 46.0, height: 28.0 });
        assert_eq!(low.rect(b), Rectangle { x: 10.0, y: 128.0, width: 46.0, height: 16.0 });
        // Größer als das Element: abgeschnitten, nie negativ.
        let past: ZoneView<()> = ZoneView { top: 60.0, bottom: Some(80.0), waiting: false, badge: None, select: (), clear: None };
        assert_eq!(past.rect(b).height, 0.0);
    }
}
