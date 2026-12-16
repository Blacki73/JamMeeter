//! Knopfgruppen eines eigenen Themes (BUG-030): `[buttons_target]` (A1 … B2
//! neben dem Fader), `[buttons_control]` (M, S, SYNC neben dem Fader; UPMIX,
//! NET, M unter den Bus-Reglern), `[buttons_function]` (EQ, DYN, FX).
//!
//! Je Gruppe, alles freiwillig (fehlt es, bleibt der Knopf wie im Basis-Theme):
//! - `align` = "left" | "center" | "right", `font_size` = 6–20 px;
//! - `text_active`, `text_inactive`, `text_hover`: Schriftfarben;
//! - `image_active`, `image_inactive`, `image_hover`: SVGs relativ zur
//!   Theme-Datei, auf die Knopfgröße gestreckt; der Text liegt darüber.
//!   Fehlt eine Variante, gilt `image_inactive` (Hover) bzw. die andere.
//!
//! Eingebaute Themes setzen nichts davon.

use std::path::Path;

use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry};
use iced::widget::{button, container, stack, Canvas};
use iced::{Color, Element, Length, Padding, Rectangle, Renderer, Theme};
use lm_i18n::tr;

use super::images::Image;

/// Die drei Gruppen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Target,
    Control,
    Function,
}

impl Group {
    pub const ALL: [Group; 3] = [Group::Target, Group::Control, Group::Function];

    /// Abschnitt in der Theme-Datei.
    pub fn section(self) -> &'static str {
        match self {
            Group::Target => "buttons_target",
            Group::Control => "buttons_control",
            Group::Function => "buttons_function",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Ausrichtung des Knopftexts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

const ALIGNS: &[(&str, Align)] = &[("left", Align::Left), ("center", Align::Center), ("right", Align::Right)];

/// Zustände (Index in `text`/`image`).
const ACTIVE: usize = 0;
const INACTIVE: usize = 1;
const HOVER: usize = 2;
const STATES: [&str; 3] = ["active", "inactive", "hover"];

/// Die Felder eines Abschnitts: Name, Beschreibung (EXPORT).
pub const FIELDS: &[(&str, &str)] = &[
    ("align", "Textausrichtung: \"left\", \"center\", \"right\""),
    ("font_size", "Schriftgröße in px (6–20)"),
    ("text_active", "Schriftfarbe eingeschaltet"),
    ("text_inactive", "Schriftfarbe ausgeschaltet"),
    ("text_hover", "Schriftfarbe ausgeschaltet unter der Maus"),
    ("image_active", "Grafik eingeschaltet (SVG, auf Knopfgröße gestreckt, Text darüber)"),
    ("image_inactive", "Grafik ausgeschaltet"),
    ("image_hover", "Grafik ausgeschaltet unter der Maus (fehlt sie: image_inactive)"),
];

/// Eine Gruppe, wie die Datei sie setzt.
#[derive(Debug, Clone, Default)]
pub struct Look {
    pub align: Option<Align>,
    pub font_size: Option<f32>,
    pub text: [Option<Color>; 3],
    pub image: [Option<Image>; 3],
}

impl Look {
    fn has_images(&self) -> bool {
        self.image.iter().any(Option::is_some)
    }

    /// Grafik für den Zustand, mit Ersatz durch eine andere Variante.
    fn image_for(&self, active: bool, hovered: bool) -> Option<&Image> {
        let order: &[usize] = match (active, hovered) {
            (true, _) => &[ACTIVE, INACTIVE],
            (false, true) => &[HOVER, INACTIVE, ACTIVE],
            (false, false) => &[INACTIVE, ACTIVE],
        };
        order.iter().find_map(|i| self.image[*i].as_ref())
    }
}

/// Die drei Gruppen eines Themes.
#[derive(Debug, Clone, Default)]
pub struct Buttons {
    pub groups: [Look; 3],
}

impl Buttons {
    pub const NONE: Buttons = Buttons {
        groups: [
            Look { align: None, font_size: None, text: [None; 3], image: [None, None, None] },
            Look { align: None, font_size: None, text: [None; 3], image: [None, None, None] },
            Look { align: None, font_size: None, text: [None; 3], image: [None, None, None] },
        ],
    };

    pub fn get(&self, g: Group) -> &Look {
        &self.groups[g.index()]
    }
}

/// Ergebnis des Zerlegens (Grafiken noch nicht geladen).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parsed {
    /// Je Gruppe: align, font_size, Farben.
    pub align: [Option<Align>; 3],
    pub font_size: [Option<f32>; 3],
    pub text: [[Option<Color>; 3]; 3],
    /// (Gruppe, Zustand, Datei).
    pub images: Vec<(usize, usize, String)>,
}

/// Zerlegt einen Abschnitt `[buttons_…]`; Fehler je Feld als (Feld, Meldung).
pub fn parse_section(p: &mut Parsed, g: Group, fields: &toml::Table) -> Vec<(String, String)> {
    let gi = g.index();
    let mut errors = Vec::new();
    for (field, value) in fields {
        let err = |e: String| (field.clone(), e);
        match field.as_str() {
            "align" => match value.as_str().and_then(|v| ALIGNS.iter().find(|(n, _)| *n == v)) {
                Some((_, a)) => p.align[gi] = Some(*a),
                None => errors.push(err(format!("{field}: {}", tr!("allowed are {values}", values = "left, center, right")))),
            },
            "font_size" => match value.as_float().or_else(|| value.as_integer().map(|i| i as f64)) {
                Some(v) if (6.0..=20.0).contains(&v) => p.font_size[gi] = Some(v as f32),
                _ => errors.push(err(format!("{field}: {}", tr!("number expected ({min}–{max})", min = 6, max = 20)))),
            },
            f if f.starts_with("text_") => match STATES.iter().position(|s| f[5..] == **s) {
                Some(si) => match value.as_str().and_then(super::user::parse_color) {
                    Some(c) => p.text[gi][si] = Some(c),
                    None => errors.push(err(format!("{field}: {}", tr!("color expected as \"#RRGGBB\" or \"#RRGGBBAA\"")))),
                },
                None => errors.push(err(unknown(field))),
            },
            f if f.starts_with("image_") => match STATES.iter().position(|s| f[6..] == **s) {
                Some(si) => match value.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    Some(file) => p.images.push((gi, si, file.to_string())),
                    None => errors.push(err(tr!("{key} must be a file name", key = field))),
                },
                None => errors.push(err(unknown(field))),
            },
            _ => errors.push(err(unknown(field))),
        }
    }
    errors
}

fn unknown(field: &str) -> String {
    let known: Vec<_> = FIELDS.iter().map(|(n, _)| *n).collect();
    tr!("unknown button field \"{key}\" (allowed: {known})", key = field, known = known.join(", "))
}

/// Lädt die Grafiken relativ zu `dir`; Fehler als (Abschnitt, Feld, Meldung).
pub fn load(dir: &Path, p: &Parsed) -> (Buttons, Vec<(&'static str, String, String)>) {
    let mut b = Buttons::default();
    let mut errors = Vec::new();
    for g in Group::ALL {
        let gi = g.index();
        let look = &mut b.groups[gi];
        look.align = p.align[gi];
        look.font_size = p.font_size[gi];
        look.text = p.text[gi];
    }
    for (gi, si, file) in &p.images {
        match super::images::load(dir, file) {
            Ok(img) => b.groups[*gi].image[*si] = Some(img),
            Err(e) => errors.push((Group::ALL[*gi].section(), format!("image_{}", STATES[*si]), e)),
        }
    }
    (b, errors)
}

/// Kommentierte Vorlage für EXPORT (die Werte des aktiven Themes, sonst
/// auskommentiert).
pub fn export(b: &Buttons) -> String {
    let mut out = String::from(
        "\n# Knopfgruppen: target = A1 … B2 neben dem Fader, control = M/S/SYNC neben dem\n\
         # Fader und UPMIX/NET/M unter den Bus-Reglern, function = EQ/DYN/FX.\n\
         # Alles freiwillig; ohne Eintrag bleibt der Knopf wie in `base`.\n",
    );
    let width = FIELDS.iter().map(|(n, _)| n.len()).max().unwrap_or(0);
    for g in Group::ALL {
        let look = b.get(g);
        out.push_str(&format!("[{}]\n", g.section()));
        for (field, doc) in FIELDS {
            let pad = " ".repeat(width - field.len());
            let value: Option<String> = match *field {
                "align" => look.align.map(|a| format!("\"{}\"", ALIGNS.iter().find(|(_, x)| *x == a).map(|(n, _)| *n).unwrap_or("center"))),
                "font_size" => look.font_size.map(|v| if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") }),
                f if f.starts_with("text_") => {
                    let si = STATES.iter().position(|s| f[5..] == **s).unwrap_or(0);
                    look.text[si].map(|c| format!("\"{}\"", super::user::format_color(c)))
                }
                f => {
                    let si = STATES.iter().position(|s| f[6..] == **s).unwrap_or(0);
                    look.image[si].as_ref().map(|i| toml::Value::from(i.file.as_str()).to_string())
                }
            };
            match value {
                Some(v) => out.push_str(&format!("{field}{pad} = {v}  # {doc}\n")),
                None => {
                    let example = match *field {
                        "align" => "\"center\"".to_string(),
                        "font_size" => "10".to_string(),
                        f if f.starts_with("text_") => "\"#RRGGBB\"".to_string(),
                        f => format!("\"{}-{}.svg\"", g.section().trim_start_matches("buttons_"), &f[6..]),
                    };
                    out.push_str(&format!("# {field}{pad} = {example}  # {doc}\n"))
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------- Anwendung

fn look(g: Group) -> &'static Look {
    super::buttons().get(g)
}

/// Schriftgröße der Gruppe (`font_size`), sonst `default`.
pub fn font_size(g: Group, default: f32) -> f32 {
    look(g).font_size.unwrap_or(default)
}

/// Legt die Beschriftung nach `align` in den Knopf (volle Fläche); mit
/// Grafiken liegt sie über einer Zeichenfläche, die die Grafik des
/// Zustands zeichnet (Hover über die Mausposition).
pub fn face<'a, M: 'a>(g: Group, active: bool, caption: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let l = look(g);
    let (x, pad) = match l.align.unwrap_or(Align::Center) {
        Align::Left => (iced::alignment::Horizontal::Left, Padding { left: 4.0, ..Padding::ZERO }),
        Align::Center => (iced::alignment::Horizontal::Center, Padding::ZERO),
        Align::Right => (iced::alignment::Horizontal::Right, Padding { right: 4.0, ..Padding::ZERO }),
    };
    let caption = container(caption)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(pad)
        .align_x(x)
        .align_y(iced::alignment::Vertical::Center);
    if !l.has_images() {
        return caption.into();
    }
    stack![Canvas::new(Face { group: g, active }).width(Length::Fill).height(Length::Fill), caption]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Hülle um den Knopfstil (außen um `style::filled`): Schriftfarben der
/// Gruppe; mit Grafiken kein eigener Grund, Rand und Schatten.
pub fn style<F>(g: Group, active: bool, inner: F) -> impl Fn(&Theme, button::Status) -> button::Style
where
    F: Fn(&Theme, button::Status) -> button::Style,
{
    move |theme, status| {
        let mut st = inner(theme, status);
        let l = look(g);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let color = match (active, hovered) {
            (true, _) => l.text[ACTIVE],
            (false, true) => l.text[HOVER].or(l.text[INACTIVE]),
            (false, false) => l.text[INACTIVE],
        };
        if let Some(c) = color {
            st.text_color = c;
        }
        if l.has_images() {
            st.background = None;
            st.border = iced::Border::default();
            st.shadow = iced::Shadow::default();
        }
        st
    }
}

/// Zeichenfläche unter der Beschriftung: die Grafik des Zustands.
struct Face {
    group: Group,
    active: bool,
}

impl<M> canvas::Program<M> for Face {
    type State = ();

    fn draw(&self, _state: &(), renderer: &Renderer, _theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        let hovered = cursor.is_over(bounds);
        let Some(img) = look(self.group).image_for(self.active, hovered) else { return Vec::new() };
        let mut frame = Frame::new(renderer, bounds.size());
        frame.draw_svg(Rectangle::with_size(bounds.size()), iced::advanced::svg::Svg::new(img.handle.clone()));
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str, g: Group) -> (Parsed, Vec<(String, String)>) {
        let t: toml::Table = text.parse().unwrap();
        let mut p = Parsed::default();
        let e = parse_section(&mut p, g, &t);
        (p, e)
    }

    #[test]
    fn sections_parse_and_report_errors() {
        let (p, e) = parse(
            "align = \"left\"\nfont_size = 12\ntext_active = \"#ff0000\"\ntext_hover = \"#00ff00\"\nimage_active = \"on.svg\"\n",
            Group::Control,
        );
        assert!(e.is_empty(), "{e:?}");
        let gi = Group::Control.index();
        assert_eq!(p.align[gi], Some(Align::Left));
        assert_eq!(p.font_size[gi], Some(12.0));
        assert_eq!(p.text[gi][ACTIVE], Some(Color::from_rgb8(255, 0, 0)));
        assert_eq!(p.text[gi][INACTIVE], None);
        assert_eq!(p.images, vec![(gi, ACTIVE, "on.svg".to_string())]);
        let (_, e) = parse("align = \"middle\"\nfont_size = 40\ntext_on = \"#fff\"\nimage_hover = \"\"\ncolor = 1\n", Group::Target);
        let fields: Vec<_> = e.iter().map(|(f, _)| f.as_str()).collect();
        assert_eq!(fields, vec!["align", "color", "font_size", "image_hover", "text_on"]);
    }

    #[test]
    fn missing_image_variants_fall_back() {
        let img = |f: &str| Image {
            handle: iced::widget::svg::Handle::from_memory(Vec::new()),
            aspect: 1.0,
            file: f.into(),
            svg: "".into(),
        };
        let mut l = Look::default();
        assert!(l.image_for(false, false).is_none());
        l.image[INACTIVE] = Some(img("off"));
        assert_eq!(l.image_for(false, true).unwrap().file, "off");
        assert_eq!(l.image_for(true, false).unwrap().file, "off");
        l.image[ACTIVE] = Some(img("on"));
        l.image[HOVER] = Some(img("hover"));
        assert_eq!(l.image_for(true, true).unwrap().file, "on");
        assert_eq!(l.image_for(false, true).unwrap().file, "hover");
        assert_eq!(l.image_for(false, false).unwrap().file, "off");
    }

    #[test]
    fn export_lists_every_field_per_group() {
        let out = export(&Buttons::default());
        for g in Group::ALL {
            assert!(out.contains(&format!("[{}]", g.section())));
        }
        assert_eq!(out.matches("# align").count(), 3);
        let mut b = Buttons::default();
        b.groups[0].align = Some(Align::Right);
        b.groups[0].font_size = Some(11.0);
        let out = export(&b);
        assert!(out.contains("align ") && out.contains("= \"right\""), "{out}");
        assert!(out.contains("= 11  #"));
        // Die Vorlage ist gültiges TOML und wird wieder gelesen.
        let t: toml::Table = out.parse().unwrap();
        let mut p = Parsed::default();
        assert!(parse_section(&mut p, Group::Target, t["buttons_target"].as_table().unwrap()).is_empty());
        assert_eq!(p.align[0], Some(Align::Right));
    }
}
