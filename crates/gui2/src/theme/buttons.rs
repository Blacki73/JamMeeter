//! Knopfgruppen eines eigenen Themes (BUG-030, BUG-037): `[buttons_target]`
//! (A1 … B2 neben dem Fader), `[buttons_control]` (M, S, SYNC neben dem Fader;
//! UPMIX, NET, M unter den Bus-Reglern), `[buttons_function]` (EQ, DYN, FX).
//!
//! Je Gruppe, alles freiwillig (fehlt es, bleibt der Knopf wie im Basis-Theme):
//! - `align` = "left" | "center" | "right", `font_size` = 6–20 px;
//! - `text_active`, `text_inactive`, `text_hover`: Schriftfarben;
//! - `image_active`, `image_inactive`, `image_hover`: SVGs relativ zur
//!   Theme-Datei, auf die Knopfgröße gestreckt; der Text liegt darüber.
//!   Fehlt eine Variante, gilt `image_inactive` (Hover) bzw. die andere.
//!   Hat die SVG ein Element mit `id="label"` (ein `<text>`), kommt die
//!   Beschriftung dort hinein; Schrift, Größe, Farbe und Lage bestimmt dann
//!   die SVG, `align`/`font_size`/`text_*` gelten für diese Grafik nicht.
//! - `height` = "auto" (Höhe aus dem Seitenverhältnis der Grafik bei der
//!   Breite des Knopfs) oder px 10–80;
//! - `text_area` = [x, y, Breite, Höhe] in den Koordinaten der Grafik
//!   (viewBox): dort liegt die Beschriftung, mit der Grafik skaliert;
//! - `[buttons_….replace]`: Beschriftung ersetzen, `M = "mute"`; `""` blendet
//!   sie aus.
//!
//! Eingebaute Themes setzen nichts davon.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self as core_renderer, Renderer as _};
use iced::advanced::svg::{Renderer as _, Svg};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::widget::svg::Handle;
use iced::widget::{button, container, space};
use iced::{mouse, Color, Element, Event, Length, Padding, Point, Rectangle, Renderer, Size, Theme};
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

/// Höhe der Knöpfe einer Gruppe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Height {
    /// Aus dem Seitenverhältnis der Grafik bei der Breite des Knopfs.
    Auto,
    Px(f32),
}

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
    ("image_active", "Grafik eingeschaltet (SVG, auf Knopfgröße gestreckt; Text darüber oder im Element id=\"label\")"),
    ("image_inactive", "Grafik ausgeschaltet"),
    ("image_hover", "Grafik ausgeschaltet unter der Maus (fehlt sie: image_inactive)"),
    ("height", "Knopfhöhe: \"auto\" (aus dem Seitenverhältnis der Grafik bei der Knopfbreite) oder px 10–80"),
    ("text_area", "Textbereich [x, y, Breite, Höhe] in den Koordinaten der Grafik (viewBox)"),
    ("width", "Knopfbreite in px (10–200; schmaler, wenn der Platz fehlt); ohne: ganze Breite"),
    ("position", "Lage eines schmaleren Knopfs in seinem Platz: \"left\", \"center\", \"right\""),
    ("spacing", "Abstand zwischen benachbarten Knöpfen der Gruppe in px (0–20)"),
    ("replace", "Tabelle [buttons_….replace]: Beschriftung ersetzen, z. B. M = \"mute\"; \"\" blendet sie aus; Muster \"A{n}\" = \"Bus({n})\" für alle Nummern, {text} = ursprüngliche Beschriftung"),
];

/// Eine Gruppe, wie die Datei sie setzt.
#[derive(Debug, Clone, Default)]
pub struct Look {
    pub align: Option<Align>,
    pub font_size: Option<f32>,
    pub text: [Option<Color>; 3],
    pub image: [Option<Image>; 3],
    /// Grafik hat ein Element `id="label"`.
    pub label: [bool; 3],
    pub height: Option<Height>,
    pub text_area: Option<[f32; 4]>,
    pub width: Option<f32>,
    pub position: Option<Align>,
    pub spacing: Option<f32>,
    pub replace: Vec<(String, String)>,
}

impl Look {
    const EMPTY: Look = Look {
        align: None,
        font_size: None,
        text: [None; 3],
        image: [None, None, None],
        label: [false; 3],
        height: None,
        text_area: None,
        width: None,
        position: None,
        spacing: None,
        replace: Vec::new(),
    };

    fn has_images(&self) -> bool {
        self.image.iter().any(Option::is_some)
    }

    /// Variante (Index) für den Zustand, mit Ersatz durch eine andere.
    fn variant(&self, active: bool, hovered: bool) -> Option<usize> {
        let order: &[usize] = match (active, hovered) {
            (true, _) => &[ACTIVE, INACTIVE],
            (false, true) => &[HOVER, INACTIVE, ACTIVE],
            (false, false) => &[INACTIVE, ACTIVE],
        };
        order.iter().copied().find(|i| self.image[*i].is_some())
    }

    fn image_for(&self, active: bool, hovered: bool) -> Option<&Image> {
        self.variant(active, hovered).and_then(|i| self.image[i].as_ref())
    }

    /// Beschriftung nach `replace`: erst ein genauer Schlüssel (`A1`), dann
    /// ein Muster mit `{n}` (`A{n}` passt auf A1, A12 …, `{n}` = die Ziffern).
    /// Im Ersatz stehen `{n}` für die Nummer und `{text}` für die ursprüngliche
    /// Beschriftung.
    fn caption(&self, original: &str) -> String {
        if let Some((_, to)) = self.replace.iter().find(|(from, _)| from == original) {
            return to.replace("{text}", original);
        }
        for (from, to) in &self.replace {
            if let Some(n) = pattern_number(from, original) {
                return to.replace("{n}", n).replace("{text}", original);
            }
        }
        original.to_string()
    }

    /// Höhe bei `width` für `height = "auto"`: nach der ausgeschalteten Grafik.
    fn auto_height(&self, width: f32) -> Option<f32> {
        let img = self.image_for(false, false)?;
        width.is_finite().then(|| (width * img.aspect).clamp(8.0, 120.0).round())
    }

    /// Lage des Texts in einem Knopf der Größe `size` (`text_area`, sonst alles).
    fn text_rect(&self, size: Size) -> Rectangle {
        let full = Rectangle::new(Point::ORIGIN, size);
        let Some([x, y, w, h]) = self.text_area else { return full };
        let Some(img) = self.image_for(false, false) else { return full };
        let Some((vx, vy, vw, vh)) = super::images::svg_view_box(&img.svg) else { return full };
        let (sx, sy) = (size.width / vw, size.height / vh);
        Rectangle::new(Point::new((x - vx) * sx, (y - vy) * sy), Size::new((w * sx).max(0.0), (h * sy).max(0.0)))
    }
}

/// Keine Knopfgruppen (eingebaute Themes); als `static`, weil `Buttons`
/// einen `Vec` enthält und deshalb nicht zur Konstante befördert wird.
pub static NONE: Buttons = Buttons::NONE;

/// Die Nummer, wenn `caption` auf das Muster `pattern` (einmal `{n}`) passt:
/// gleicher Text davor und danach, dazwischen nur Ziffern (mindestens eine).
fn pattern_number<'c>(pattern: &str, caption: &'c str) -> Option<&'c str> {
    let (before, after) = pattern.split_once("{n}")?;
    let n = caption.strip_prefix(before)?.strip_suffix(after)?;
    (!n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).then_some(n)
}

/// Die drei Gruppen eines Themes.
#[derive(Debug, Clone, Default)]
pub struct Buttons {
    pub groups: [Look; 3],
    /// Schriftdateien (.ttf/.otf/.ttc) aus den Ordnern der Knopfgrafiken.
    pub fonts: Vec<std::path::PathBuf>,
}

impl Buttons {
    pub const NONE: Buttons = Buttons { groups: [Look::EMPTY, Look::EMPTY, Look::EMPTY], fonts: Vec::new() };

    pub fn get(&self, g: Group) -> &Look {
        &self.groups[g.index()]
    }
}

/// Ergebnis des Zerlegens (Grafiken noch nicht geladen).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parsed {
    pub align: [Option<Align>; 3],
    pub font_size: [Option<f32>; 3],
    pub text: [[Option<Color>; 3]; 3],
    /// (Gruppe, Zustand, Datei).
    pub images: Vec<(usize, usize, String)>,
    pub height: [Option<Height>; 3],
    pub text_area: [Option<[f32; 4]>; 3],
    pub replace: [Vec<(String, String)>; 3],
    pub width: [Option<f32>; 3],
    pub position: [Option<Align>; 3],
    pub spacing: [Option<f32>; 3],
}

fn number(value: &toml::Value) -> Option<f32> {
    value.as_float().or_else(|| value.as_integer().map(|i| i as f64)).map(|v| v as f32)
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
            "font_size" => match number(value) {
                Some(v) if (6.0..=20.0).contains(&v) => p.font_size[gi] = Some(v),
                _ => errors.push(err(format!("{field}: {}", tr!("number expected ({min}–{max})", min = 6, max = 20)))),
            },
            "height" => match (value.as_str(), number(value)) {
                (Some("auto"), _) => p.height[gi] = Some(Height::Auto),
                (_, Some(v)) if (10.0..=80.0).contains(&v) => p.height[gi] = Some(Height::Px(v)),
                _ => errors.push(err(format!("{field}: {}", tr!("\"auto\" or a number {min}–{max} expected", min = 10, max = 80)))),
            },
            "width" => match number(value) {
                Some(v) if (10.0..=200.0).contains(&v) => p.width[gi] = Some(v),
                _ => errors.push(err(format!("{field}: {}", tr!("number expected ({min}–{max})", min = 10, max = 200)))),
            },
            "spacing" => match number(value) {
                Some(v) if (0.0..=20.0).contains(&v) => p.spacing[gi] = Some(v),
                _ => errors.push(err(format!("{field}: {}", tr!("number expected ({min}–{max})", min = 0, max = 20)))),
            },
            "position" => match value.as_str().and_then(|v| ALIGNS.iter().find(|(n, _)| *n == v)) {
                Some((_, a)) => p.position[gi] = Some(*a),
                None => errors.push(err(format!("{field}: {}", tr!("allowed are {values}", values = "left, center, right")))),
            },
            "text_area" => {
                let n: Option<Vec<f32>> = value.as_array().map(|a| a.iter().filter_map(number).collect());
                match n {
                    Some(n) if n.len() == 4 && n[2] > 0.0 && n[3] > 0.0 => p.text_area[gi] = Some([n[0], n[1], n[2], n[3]]),
                    _ => errors.push(err(format!("{field}: {}", tr!("four numbers expected: [x, y, width, height]")))),
                }
            }
            "replace" => match value.as_table() {
                Some(t) => {
                    p.replace[gi].clear();
                    for (from, to) in t {
                        match to.as_str() {
                            Some(to) => p.replace[gi].push((from.clone(), to.to_string())),
                            None => errors.push(err(tr!("replacement for \"{key}\" must be a text", key = from))),
                        }
                    }
                }
                None => {
                    let key = format!("{}.replace", g.section());
                    errors.push(err(tr!("{key} must be a table ([{key}])", key = key)))
                }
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
        look.height = p.height[gi];
        look.text_area = p.text_area[gi];
        look.width = p.width[gi];
        look.position = p.position[gi];
        look.spacing = p.spacing[gi];
        look.replace = p.replace[gi].clone();
    }
    for (gi, si, file) in &p.images {
        match super::images::load(dir, file) {
            Ok(img) => {
                b.groups[*gi].label[*si] = label_span(&img.svg).is_some();
                b.groups[*gi].image[*si] = Some(img);
            }
            Err(e) => errors.push((Group::ALL[*gi].section(), format!("image_{}", STATES[*si]), e)),
        }
    }
    // Schriften liegen neben den Grafiken (nicht rekursiv).
    let mut folders: Vec<std::path::PathBuf> = Vec::new();
    for (_, _, file) in &p.images {
        if let Some(folder) = dir.join(file).parent() {
            if !folders.iter().any(|f| f == folder) {
                folders.push(folder.to_path_buf());
            }
        }
    }
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        let mut found: Vec<_> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc")))
            .collect();
        found.sort();
        b.fonts.extend(found);
    }
    (b, errors)
}

// ------------------------------------------------------------ Text in der SVG

/// Inhalt (Byte-Bereich) des Elements mit `id="label"`; `None` ohne ein
/// solches Element oder wenn es leer geschlossen ist (`<text id="label"/>`).
fn label_span(svg: &str) -> Option<(usize, usize)> {
    let at = svg.find("id=\"label\"").or_else(|| svg.find("id='label'"))?;
    let open = svg[..at].rfind('<')?;
    let name: String = svg[open + 1..].chars().take_while(|c| c.is_alphanumeric() || matches!(c, ':' | '-' | '_')).collect();
    let gt = at + svg[at..].find('>')?;
    if name.is_empty() || svg[..gt].ends_with('/') {
        return None;
    }
    let start = gt + 1;
    let end = start + svg[start..].find(&format!("</{name}>"))?;
    Some((start, end))
}

/// Die SVG mit `text` im Element `id="label"`.
fn with_label(svg: &str, text: &str) -> Option<String> {
    let (start, end) = label_span(svg)?;
    let escaped = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    Some(format!("{}{escaped}{}", &svg[..start], &svg[end..]))
}

/// Schriften des Systems, wie iceds SVG-Zeichnung sie lädt.
/// Systemschriften plus die eingebettete Theme-Schrift (Antonio), einmal.
fn base_fonts() -> &'static resvg::usvg::fontdb::Database {
    static DB: std::sync::OnceLock<resvg::usvg::fontdb::Database> = std::sync::OnceLock::new();
    DB.get_or_init(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_system_fonts();
        db.load_font_data(super::FONT_BYTES.to_vec());
        set_generic_families(&mut db);
        db
    })
}

/// Allgemeine Namen (sans-serif …) auf installierte Familien setzen: fontdb
/// nimmt unter Linux die letzte fontconfig-Vorgabe, ob installiert oder nicht
/// („FreeSans“, ohne Angabe „Times New Roman“), und der Text bliebe leer.
/// usvg hängt an jede Liste `serif` an; so findet auch eine Liste ohne
/// installierte Schrift eine.
fn set_generic_families(db: &mut resvg::usvg::fontdb::Database) {
    if let Some(f) = generic_family(db, "sans-serif") {
        db.set_sans_serif_family(f.clone());
        db.set_cursive_family(f.clone());
        db.set_fantasy_family(f);
    }
    if let Some(f) = generic_family(db, "serif") {
        db.set_serif_family(f);
    }
    if let Some(f) = generic_family(db, "monospace") {
        db.set_monospace_family(f);
    }
}

/// Schriftliste für die beschrifteten Grafiken eines Themes: `base_fonts`
/// plus die Schriftdateien neben seinen Grafiken.
fn theme_fonts(files: &[std::path::PathBuf]) -> resvg::usvg::fontdb::Database {
    let mut db = base_fonts().clone();
    for f in files {
        if let Err(e) = db.load_font_file(f) {
            tracing::warn!("theme font {}: {e}", f.display());
        }
    }
    set_generic_families(&mut db);
    db
}

/// Beschriftete SVG für iced: den Text mit unserer Schriftliste in Pfade
/// wandeln (usvg) – iceds SVG-Zeichnung kennt nur Systemschriften,
/// Theme-Schriften und Antonio fänden sie nicht. Liest usvg die SVG nicht,
/// bleibt sie, wie sie ist.
fn text_to_paths(svg: &str, db: &std::sync::Arc<resvg::usvg::fontdb::Database>) -> String {
    use resvg::usvg;
    let mut opt = usvg::Options { fontdb: db.clone(), ..Default::default() };
    if let Some(sans) = generic_family(db, "sans-serif") {
        opt.font_family = sans; // ohne font-family
    }
    match usvg::Tree::from_str(svg, &opt) {
        Ok(tree) => tree.to_string(&usvg::WriteOptions::default()),
        Err(e) => {
            tracing::warn!("button picture with label: {e}");
            svg.to_string()
        }
    }
}

fn installed(db: &resvg::usvg::fontdb::Database, family: &str) -> bool {
    db.faces().any(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(family)))
}

/// Eine installierte Familie für einen allgemeinen Namen (sans-serif …).
/// usvg löst diese Namen nach fontdb auf, das unter Linux die letzte
/// fontconfig-Vorgabe nimmt, ob installiert oder nicht („Arial“, „FreeSans“):
/// Text bliebe leer.
fn generic_family(db: &resvg::usvg::fontdb::Database, generic: &str) -> Option<String> {
    const SANS: &[&str] = &["DejaVu Sans", "Noto Sans", "Liberation Sans", "Cantarell", "Ubuntu", "FreeSans", "Arial", "Helvetica"];
    let candidates: &[&str] = match generic.to_ascii_lowercase().as_str() {
        "serif" => &["DejaVu Serif", "Noto Serif", "Liberation Serif", "FreeSerif", "Times New Roman"],
        "monospace" => &["DejaVu Sans Mono", "Noto Sans Mono", "Liberation Mono", "Ubuntu Mono", "FreeMono", "Courier New"],
        "sans-serif" | "system-ui" | "cursive" | "fantasy" | "" => SANS,
        _ => return None,
    };
    candidates
        .iter()
        .chain(SANS)
        .find(|c| installed(db, c))
        .map(|c| c.to_string())
        .or_else(|| db.faces().next().and_then(|f| f.families.first()).map(|(n, _)| n.clone()))
}

/// Griff der Grafik mit Beschriftung, je Theme-Stand, Datei und Text einmal.
fn labeled(img: &Image, text: &str) -> Handle {
    type Fonts = std::sync::Arc<resvg::usvg::fontdb::Database>;
    struct Cache {
        generation: u64,
        fonts: Option<Fonts>,
        handles: HashMap<(String, String), Handle>,
    }
    static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
    let generation = super::generation();
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let cache = guard.get_or_insert_with(|| Cache { generation, fonts: None, handles: HashMap::new() });
    if cache.generation != generation {
        *cache = Cache { generation, fonts: None, handles: HashMap::new() };
    }
    if cache.handles.len() > 500 {
        cache.handles.clear();
    }
    let key = (img.file.clone(), text.to_string());
    if let Some(h) = cache.handles.get(&key) {
        return h.clone();
    }
    let handle = match with_label(&img.svg, text) {
        Some(svg) => {
            let fonts = cache.fonts.get_or_insert_with(|| std::sync::Arc::new(theme_fonts(&super::buttons().fonts))).clone();
            Handle::from_memory(text_to_paths(&svg, &fonts).into_bytes())
        }
        None => img.handle.clone(),
    };
    cache.handles.insert(key, handle.clone());
    handle
}

// ---------------------------------------------------------------- EXPORT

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
        for (field, doc) in FIELDS.iter().filter(|(f, _)| *f != "replace") {
            let pad = " ".repeat(width - field.len());
            let num = |v: f32| if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") };
            let value: Option<String> = match *field {
                "align" => look.align.map(|a| format!("\"{}\"", ALIGNS.iter().find(|(_, x)| *x == a).map(|(n, _)| *n).unwrap_or("center"))),
                "font_size" => look.font_size.map(num),
                "height" => look.height.map(|h| match h {
                    Height::Auto => "\"auto\"".to_string(),
                    Height::Px(v) => num(v),
                }),
                "width" => look.width.map(num),
                "spacing" => look.spacing.map(num),
                "position" => look.position.map(|a| format!("\"{}\"", ALIGNS.iter().find(|(_, x)| *x == a).map(|(n, _)| *n).unwrap_or("center"))),
                "text_area" => look.text_area.map(|a| format!("[{}]", a.iter().map(|v| num(*v)).collect::<Vec<_>>().join(", "))),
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
                        "height" => "\"auto\"".to_string(),
                        "text_area" => "[4, 2, 32, 16]".to_string(),
                        "width" => "40".to_string(),
                        "spacing" => "4".to_string(),
                        "position" => "\"center\"".to_string(),
                        f if f.starts_with("text_") => "\"#RRGGBB\"".to_string(),
                        f => format!("\"{}-{}.svg\"", g.section().trim_start_matches("buttons_"), &f[6..]),
                    };
                    out.push_str(&format!("# {field}{pad} = {example}  # {doc}\n"))
                }
            }
        }
        let doc = FIELDS.iter().find(|(f, _)| *f == "replace").map(|(_, d)| *d).unwrap_or("");
        if look.replace.is_empty() {
            let example = match g {
                Group::Target => "\"A{n}\" = \"> Out{n}\"",
                Group::Control => "M = \"mute\"",
                Group::Function => "FX = \"\"",
            };
            out.push_str(&format!("# [{}.replace]  # {doc}\n# {example}\n", g.section()));
        } else {
            out.push_str(&format!("[{}.replace]  # {doc}\n", g.section()));
            for (from, to) in &look.replace {
                out.push_str(&format!("{} = {}\n", toml_key(from), toml::Value::from(to.as_str())));
            }
        }
    }
    out
}

/// Schlüssel als TOML: blank, wenn er nur aus Buchstaben, Ziffern, `-`, `_` besteht.
fn toml_key(k: &str) -> String {
    if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        k.to_string()
    } else {
        toml::Value::from(k).to_string()
    }
}

// ---------------------------------------------------------------- Anwendung

fn look(g: Group) -> &'static Look {
    super::buttons().get(g)
}

/// Schriftgröße der Gruppe (`font_size`), sonst `default`.
pub fn font_size(g: Group, default: f32) -> f32 {
    look(g).font_size.unwrap_or(default)
}

/// Höhe eines Knopfs der Gruppe als Länge für `button(..).height(..)`:
/// `height` in px, sonst `default`; "auto" mit Grafik: `Shrink` (die Fläche
/// in [`face`] bestimmt sie aus der Breite).
pub fn length(g: Group, default: f32) -> Length {
    let l = look(g);
    match l.height {
        Some(Height::Px(px)) => Length::Fixed(px),
        Some(Height::Auto) if l.has_images() => Length::Shrink,
        _ => Length::Fixed(default),
    }
}

/// Abstand zwischen benachbarten Knöpfen der Gruppe (`spacing`), sonst `default`.
pub fn spacing(g: Group, default: f32) -> f32 {
    look(g).spacing.unwrap_or(default)
}

/// Höhe eines Knopfs der Gruppe bei der Breite `width` (Knopfspalte).
pub fn height_at(g: Group, default: f32, width: f32) -> f32 {
    let l = look(g);
    let width = l.width.map_or(width, |w| w.min(width));
    match l.height {
        Some(Height::Px(px)) => px,
        Some(Height::Auto) => l.auto_height(width).unwrap_or(default),
        None => default,
    }
}

/// Ein Knopf der Gruppe in seinem Platz: mit `width` höchstens so breit
/// (schmaler, wenn der Platz fehlt), nach `position` gelegt (Standard: Mitte);
/// ohne `width` unverändert.
pub fn place<'a, M: 'a>(g: Group, element: Element<'a, M>) -> Element<'a, M> {
    let l = look(g);
    let Some(width) = l.width else { return element };
    let x = match l.position.unwrap_or(Align::Center) {
        Align::Left => iced::alignment::Horizontal::Left,
        Align::Center => iced::alignment::Horizontal::Center,
        Align::Right => iced::alignment::Horizontal::Right,
    };
    container(container(element).width(Length::Fill).max_width(width)).width(Length::Fill).align_x(x).into()
}

/// Inhalt eines Knopfs: Beschriftung `original` (nach `replace`, gebaut von
/// `make`) nach `align`; mit Grafiken darunter die Grafik des Zustands
/// (Hover nach der Mausposition), der Text im `text_area` oder im Element
/// `id="label"` der Grafik.
pub fn face<'a, M: 'a>(g: Group, active: bool, original: &str, make: impl FnOnce(&str) -> Element<'a, M>) -> Element<'a, M> {
    let l = look(g);
    let text = l.caption(original);
    let caption: Element<'a, M> = if text.is_empty() { space().into() } else { make(&text) };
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
    Element::new(Face { group: g, active, text, child: caption.into(), auto: l.height == Some(Height::Auto) })
}

/// Beschriftung wie `theme::label` (Großbuchstaben bei `uppercase`), für
/// Texte, die nicht `'static` sind (nach `replace`).
pub fn caption<'a>(content: &str) -> iced::widget::Text<'a> {
    let t = if super::s().uppercase { super::text(content.to_uppercase()) } else { super::text(content.to_string()) };
    t.wrapping(iced::widget::text::Wrapping::None)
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

/// Fläche eines Knopfs mit Grafik: zeichnet die Grafik des Zustands und legt
/// die Beschriftung in den Textbereich; mit `height = "auto"` bestimmt sie
/// ihre Höhe aus der Breite.
struct Face<'a, M> {
    group: Group,
    active: bool,
    text: String,
    child: Element<'a, M>,
    auto: bool,
}

impl<M> Widget<M, Theme, Renderer> for Face<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, if self.auto { Length::Shrink } else { Length::Fill })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let l = look(self.group);
        let max = limits.max();
        let fallback = if max.height.is_finite() { max.height } else { 22.0 };
        let height = if self.auto { l.auto_height(max.width).unwrap_or(fallback) } else { fallback };
        let size = Size::new(max.width, height);
        let rect = l.text_rect(size);
        let child = self.child.as_widget_mut().layout(&mut tree.children[0], renderer, &layout::Limits::new(Size::ZERO, rect.size()));
        layout::Node::with_children(size, vec![child.move_to(rect.position())])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        if let Some(child) = layout.children().next() {
            self.child.as_widget_mut().operate(&mut tree.children[0], child, renderer, operation);
        }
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
        if let Some(child) = layout.children().next() {
            self.child.as_widget_mut().update(&mut tree.children[0], event, child, cursor, renderer, clipboard, shell, viewport);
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
        let l = look(self.group);
        let bounds = layout.bounds();
        let mut caption = true;
        if let Some(i) = l.variant(self.active, cursor.is_over(bounds)) {
            let img = l.image[i].as_ref().expect("variant has an image");
            let handle = if l.label[i] {
                // Die Grafik trägt die Beschriftung selbst.
                caption = false;
                labeled(img, &self.text)
            } else {
                img.handle.clone()
            };
            renderer.draw_svg(Svg::new(handle), bounds, bounds);
        }
        if caption {
            if let Some(child) = layout.children().next() {
                // Zu lange Texte nicht über den Knopf hinaus.
                renderer.with_layer(bounds, |r| {
                    self.child.as_widget().draw(&tree.children[0], r, theme, style, child, cursor, viewport)
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str, g: Group) -> (Parsed, Vec<(String, String)>) {
        let t: toml::Table = text.parse().unwrap();
        let mut p = Parsed::default();
        let section = t.get(g.section()).and_then(|v| v.as_table()).cloned().unwrap_or(t);
        let e = parse_section(&mut p, g, &section);
        (p, e)
    }

    fn img(file: &str, svg: &str, aspect: f32) -> Image {
        Image { handle: Handle::from_memory(Vec::new()), aspect, file: file.into(), svg: svg.into() }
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

    /// `height`, `text_area` und die Ersetzungstabelle (BUG-037).
    #[test]
    fn height_text_area_and_replace_parse() {
        let (p, e) = parse(
            "[buttons_target]\nheight = \"auto\"\ntext_area = [4, 2.5, 32, 16]\n[buttons_target.replace]\nA1 = \"> Out1\"\nB2 = \"\"\n",
            Group::Target,
        );
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(p.height[0], Some(Height::Auto));
        assert_eq!(p.text_area[0], Some([4.0, 2.5, 32.0, 16.0]));
        assert_eq!(p.replace[0], vec![("A1".to_string(), "> Out1".to_string()), ("B2".to_string(), String::new())]);
        let (p, _) = parse("height = 30\n", Group::Function);
        assert_eq!(p.height[2], Some(Height::Px(30.0)));
        let (_, e) = parse("height = 5\ntext_area = [1, 2, 3]\nreplace = 1\n", Group::Control);
        let fields: Vec<_> = e.iter().map(|(f, _)| f.as_str()).collect();
        assert_eq!(fields, vec!["height", "replace", "text_area"]);
        let (_, e) = parse("[buttons_control]\n[buttons_control.replace]\nM = 3\n", Group::Control);
        assert_eq!(e.len(), 1);
    }

    /// `width` und `position`; die Auto-Höhe rechnet mit der kleineren Breite.
    #[test]
    fn width_and_position_parse_and_export() {
        let (p, e) = parse("width = 40\nposition = \"right\"\nspacing = 0\n", Group::Target);
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(p.spacing[0], Some(0.0));
        assert_eq!(parse("spacing = 21\n", Group::Target).1.len(), 1);
        assert_eq!((p.width[0], p.position[0]), (Some(40.0), Some(Align::Right)));
        let (_, e) = parse("width = 5\nposition = \"top\"\n", Group::Target);
        assert_eq!(e.len(), 2);
        let mut b = Buttons::default();
        b.groups[2].width = Some(36.0);
        b.groups[2].position = Some(Align::Left);
        let t: toml::Table = export(&b).parse().unwrap();
        let mut p = Parsed::default();
        assert!(parse_section(&mut p, Group::Function, t["buttons_function"].as_table().unwrap()).is_empty());
        assert_eq!((p.width[2], p.position[2]), (Some(36.0), Some(Align::Left)));
    }

    #[test]
    fn replace_maps_captions_and_empty_hides() {
        let l = Look { replace: vec![("M".into(), "mute".into()), ("FX".into(), String::new())], ..Look::default() };
        assert_eq!(l.caption("M"), "mute");
        assert_eq!(l.caption("FX"), "");
        assert_eq!(l.caption("S"), "S");
    }

    /// Muster mit `{n}` für beliebig viele Busse; ein genauer Eintrag gewinnt.
    #[test]
    fn replace_patterns_carry_the_number() {
        let l = Look {
            replace: vec![
                ("A{n}".into(), "Bus({n})".into()),
                ("B{n}".into(), "▶ {text}".into()),
                ("A2".into(), "Phones".into()),
                ("FX".into(), "[{text}]".into()),
            ],
            ..Look::default()
        };
        assert_eq!(l.caption("A1"), "Bus(1)");
        assert_eq!(l.caption("A12"), "Bus(12)");
        assert_eq!(l.caption("A2"), "Phones");
        assert_eq!(l.caption("B3"), "▶ B3");
        assert_eq!(l.caption("FX"), "[FX]");
        assert_eq!(l.caption("A"), "A");
        assert_eq!(l.caption("AX"), "AX");
        assert_eq!(pattern_number("Out {n}!", "Out 7!"), Some("7"));
        assert_eq!(pattern_number("A1", "A1"), None);
    }

    #[test]
    fn missing_image_variants_fall_back() {
        let mut l = Look::default();
        assert!(l.image_for(false, false).is_none());
        l.image[INACTIVE] = Some(img("off", "", 1.0));
        assert_eq!(l.image_for(false, true).unwrap().file, "off");
        assert_eq!(l.image_for(true, false).unwrap().file, "off");
        l.image[ACTIVE] = Some(img("on", "", 1.0));
        l.image[HOVER] = Some(img("hover", "", 1.0));
        assert_eq!(l.image_for(true, true).unwrap().file, "on");
        assert_eq!(l.image_for(false, true).unwrap().file, "hover");
        assert_eq!(l.image_for(false, false).unwrap().file, "off");
    }

    /// Der Text kommt in das Element `id="label"`, maskiert; ohne ein solches
    /// Element (oder leer geschlossen) gibt es keine Stelle.
    #[test]
    fn label_text_goes_into_the_svg() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><rect width="40" height="20"/><text id="label" x="20" y="14" text-anchor="middle">X</text></svg>"#;
        let out = with_label(svg, "A<1>").unwrap();
        assert!(out.contains(r#"text-anchor="middle">A&lt;1&gt;</text>"#), "{out}");
        assert!(resvg::usvg::Tree::from_str(&out, &resvg::usvg::Options::default()).is_ok());
        assert_eq!(with_label(&svg.replace(">X<", "><"), "M").unwrap().matches(">M</text>").count(), 1);
        assert!(label_span(r#"<svg><text id="label"/></svg>"#).is_none());
        assert!(label_span(r#"<svg><text id="name">x</text></svg>"#).is_none());
        assert!(label_span(r#"<svg><text x="1" id='label'><tspan>a</tspan></text></svg>"#).is_some());
    }

    /// Auto-Höhe nach dem Seitenverhältnis, Textbereich in viewBox-Koordinaten.
    #[test]
    fn auto_height_and_text_area_scale_with_the_picture() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 25"></svg>"#;
        let mut l = Look::default();
        l.image[INACTIVE] = Some(img("b", svg, 0.25));
        assert_eq!(l.auto_height(80.0), Some(20.0));
        assert_eq!(l.text_rect(Size::new(80.0, 20.0)), Rectangle::new(Point::ORIGIN, Size::new(80.0, 20.0)));
        l.text_area = Some([10.0, 5.0, 50.0, 15.0]);
        let r = l.text_rect(Size::new(80.0, 20.0));
        assert_eq!((r.x, r.y, r.width, r.height), (8.0, 4.0, 40.0, 12.0));
    }

    #[test]
    fn export_lists_every_field_per_group() {
        let out = export(&Buttons::default());
        for g in Group::ALL {
            assert!(out.contains(&format!("[{}]", g.section())));
            assert!(out.contains(&format!("# [{}.replace]", g.section())));
        }
        assert_eq!(out.matches("# align").count(), 3);
        assert_eq!(out.matches("# height").count(), 3);
        let mut b = Buttons::default();
        b.groups[0].align = Some(Align::Right);
        b.groups[0].font_size = Some(11.0);
        b.groups[0].height = Some(Height::Auto);
        b.groups[0].text_area = Some([1.0, 2.0, 3.5, 4.0]);
        b.groups[1].replace = vec![("M".into(), "mute".into()), ("A B".into(), String::new())];
        let out = export(&b);
        assert!(out.contains("align ") && out.contains("= \"right\""), "{out}");
        assert!(out.contains("= 11  #"));
        // Die Vorlage ist gültiges TOML und wird wieder gelesen.
        let t: toml::Table = out.parse().unwrap();
        let mut p = Parsed::default();
        assert!(parse_section(&mut p, Group::Target, t["buttons_target"].as_table().unwrap()).is_empty());
        assert!(parse_section(&mut p, Group::Control, t["buttons_control"].as_table().unwrap()).is_empty());
        assert_eq!(p.align[0], Some(Align::Right));
        assert_eq!(p.height[0], Some(Height::Auto));
        assert_eq!(p.text_area[0], Some([1.0, 2.0, 3.5, 4.0]));
        assert_eq!(p.replace[1], vec![("A B".to_string(), String::new()), ("M".to_string(), "mute".to_string())]);
    }

    /// Der Text wird mit der Schriftliste zu Pfaden: auch bei allgemeinen
    /// Namen (fontdb setzte „sans-serif“ auf eine fehlende Schrift), bei
    /// unbekannten, ohne Angabe und mit Schriftnamen in einer CSS-Klasse mit
    /// `&apos;` (Illustrator-Export, `<tspan>` im Label).
    #[test]
    fn label_text_becomes_paths_with_any_font_spec() {
        let db = std::sync::Arc::new(base_fonts().clone());
        if db.is_empty() {
            return; // keine Schriften auf dem Rechner
        }
        let paths = |svg: &str, text: &str| {
            let out = text_to_paths(&with_label(svg, text).unwrap(), &db);
            assert!(!out.contains("<text"), "text left: {out}");
            assert!(resvg::usvg::Tree::from_str(&out, &resvg::usvg::Options::default()).is_ok(), "{out}");
            out.matches("<path").count()
        };
        for svg in [
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 30"><text id="label" x="20" y="20" font-family="sans-serif" font-size="11">X</text></svg>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 30"><text id="label" x="20" y="20" style="font-size:11px;font-family:'No Such Font', serif">X</text></svg>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 30"><text id="label" x="20" y="20" font-size="11">X</text></svg>"#,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 55 27.749"><defs><style>
  .cls-2{fill:#00b0f4}
  .cls-6{font-family:&apos;Source Sans 3&apos;, sans-serif;font-size:12px;font-weight:bold;fill:#666666;text-anchor:middle}
</style></defs><title>target-active</title>
<path d="M0.643 2 L54.357 2 L54.357 25 L0.643 25 Z" class="cls-2"/>
<text id="label" transform="matrix(0.945 0 0 0.949 15.747 6.289)" x="12.337" y="12" xml:space="preserve" class="cls-6"><tspan x="12.337" y="12">&gt; A1</tspan></text></svg>"#,
        ] {
            // Mit Text mehr Pfade als ohne: die Buchstaben.
            assert!(paths(svg, "mute") > paths(svg, ""), "no glyphs: {svg}");
        }
    }

    /// Schriften neben den Grafiken werden gefunden; der Text der Grafik wird
    /// mit ihnen zu Pfaden (iced braucht dann keine Schrift).
    #[test]
    fn fonts_next_to_the_pictures_turn_the_label_into_paths() {
        let dir = std::env::temp_dir().join(format!("lm-button-fonts-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("pics")).unwrap();
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 30"><text id="label" x="20" y="20" font-family="Antonio" font-size="11">X</text></svg>"#;
        std::fs::write(dir.join("pics/on.svg"), svg).unwrap();
        std::fs::write(dir.join("pics/MyFont.TTF"), crate::theme::FONT_BYTES).unwrap();
        std::fs::write(dir.join("pics/readme.txt"), "x").unwrap();
        std::fs::write(dir.join("other.ttf"), "x").unwrap();
        let p = Parsed { images: vec![(0, ACTIVE, "pics/on.svg".into())], ..Parsed::default() };
        let (b, errors) = load(&dir, &p);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(b.fonts, vec![dir.join("pics/MyFont.TTF")]);
        assert!(b.groups[0].label[ACTIVE]);
        // Nur mit der Datei aus dem Ordner (ohne System, ohne Antonio eingebettet).
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_font_file(&b.fonts[0]).unwrap();
        let out = text_to_paths(&with_label(svg, "mute").unwrap(), &std::sync::Arc::new(db));
        assert!(!out.contains("<text") && out.contains("<path"), "{out}");
        // Ohne passende Schrift bleibt kein Text übrig, aber auch kein Fehler.
        let empty = text_to_paths(&with_label(svg, "mute").unwrap(), &std::sync::Arc::new(resvg::usvg::fontdb::Database::new()));
        assert!(!empty.contains("<text"), "{empty}");
        std::fs::remove_dir_all(&dir).ok();
    }
}
