//! Eigene Themes (docs/PlanThemes.md, Phase 4): TOML-Dateien in
//! `~/.config/jammeeter/themes/`.
//!
//! ```toml
//! name = "Mein Studio"
//! base = "dark-blue"        # fehlende Rollen von hier; Standard dark-amber
//! [colors]
//! accent    = "#FF6A00"
//! meter_low = "#3BE08A80"   # #RRGGBB oder #RRGGBBAA
//! ```
//!
//! Fehler (Syntax, unbekannte Rolle, falsche Farbe, unbekannte Basis) werden
//! mit Zeilennummer gesammelt; was lesbar ist, gilt trotzdem. Nur ein
//! TOML-Syntaxfehler macht die Datei unbrauchbar.

use std::path::{Path, PathBuf};

use iced::Color;

use super::presets::{self, BUILTIN};
use super::shapes::{
    ButtonStyle, CapStyle, FontStyle, FrameStyle, HeaderStyle, KnobStyle, MeterPeak, MeterStyle,
    Shapes, TabStyle, SHAPES_DEFAULT,
};
use super::tokens::Tokens;
use lm_i18n::tr;

/// Kennungen eigener Themes beginnen hiermit (`user:<Dateiname ohne .toml>`).
pub const ID_PREFIX: &str = "user:";

/// Eine gelesene Theme-Datei.
#[derive(Debug, Clone)]
pub struct UserTheme {
    pub id: String,
    pub name: String,
    pub file: PathBuf,
    /// `None`: nicht lesbar (TOML-Syntaxfehler).
    pub tokens: Option<&'static Tokens>,
    /// Formen (von `base`).
    pub shapes: &'static Shapes,
    /// Formen der kompakten und der ultrakompakten Ansicht (`[shape.compact]`,
    /// `[shape.ultra]`, BUG-040).
    pub layers: [&'static Shapes; 2],
    /// Grafiken aus `[images]` (geladen relativ zur Datei).
    pub images: &'static super::images::ThemeImages,
    /// Knopfgruppen (`[buttons_target]` …, BUG-030).
    pub buttons: &'static super::buttons::Buttons,
    /// „Zeile n: …“
    pub errors: Vec<String>,
}

/// Ergebnis von `parse`.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub name: Option<String>,
    pub tokens: Option<Tokens>,
    pub shapes: Shapes,
    /// Kompakt und ultrakompakt (Standard: wie `shapes`, ultrakompakt schmal).
    pub layers: [Shapes; 2],
    /// `[images]`: (Feld, Dateiname), noch nicht geladen (`scan` lädt sie).
    pub images: Vec<(String, String)>,
    /// `[buttons_…]`, Grafiken noch nicht geladen.
    pub buttons: super::buttons::Parsed,
    pub errors: Vec<String>,
}

/// Ordner der eigenen Themes.
pub fn dir() -> PathBuf {
    lm_engine::persist::config_dir().join("themes")
}

/// Mitgelieferte Beispiel-Themes (Manual/themes/), im Programm eingebettet.
/// [`install_bundled`] legt sie im Theme-Ordner ab.
pub const BUNDLED: &[(&str, &str)] = &[
    (
        "voicemeeter-style.toml",
        include_str!("../../../../Manual/themes/voicemeeter-style.toml"),
    ),
    (
        "starship-console.toml",
        include_str!("../../../../Manual/themes/starship-console.toml"),
    ),
    (
        "midnight-studio.toml",
        include_str!("../../../../Manual/themes/midnight-studio.toml"),
    ),
    (
        "tube-amp.toml",
        include_str!("../../../../Manual/themes/tube-amp.toml"),
    ),
    (
        "arctic-light.toml",
        include_str!("../../../../Manual/themes/arctic-light.toml"),
    ),
    (
        "neon-night.toml",
        include_str!("../../../../Manual/themes/neon-night.toml"),
    ),
    (
        "vintage-console.toml",
        include_str!("../../../../Manual/themes/vintage-console.toml"),
    ),
    (
        "vintage-console-full.toml",
        include_str!("../../../../Manual/themes/vintage-console-full.toml"),
    ),
    (
        "led.toml",
        include_str!("../../../../Manual/themes/led.toml"),
    ),
    (
        "led2.toml",
        include_str!("../../../../Manual/themes/led2.toml"),
    ),
    (
        "led3.toml",
        include_str!("../../../../Manual/themes/led3.toml"),
    ),
    (
        "led-light.toml",
        include_str!("../../../../Manual/themes/led-light.toml"),
    ),
];

/// Weitere Dateien der mitgelieferten Themes (Grafiken für `[images]` und
/// Knopfgruppen, Schriften neben den Grafiken mit ihrer Lizenz), abgelegt wie
/// [`BUNDLED`]; Bytes, weil Schriften keine Texte sind.
pub const BUNDLED_FILES: &[(&str, &[u8])] = &[
    (
        "vintage-console/knob-back.svg",
        include_bytes!("../../../../Manual/themes/vintage-console/knob-back.svg"),
    ),
    (
        "vintage-console/knob-back-lit.svg",
        include_bytes!("../../../../Manual/themes/vintage-console/knob-back-lit.svg"),
    ),
    (
        "vintage-console/knob-back-lit-blue.svg",
        include_bytes!("../../../../Manual/themes/vintage-console/knob-back-lit-blue.svg"),
    ),
    (
        "vintage-console/knob.svg",
        include_bytes!("../../../../Manual/themes/vintage-console/knob.svg"),
    ),
    (
        "vintage-console/fader-cap.svg",
        include_bytes!("../../../../Manual/themes/vintage-console/fader-cap.svg"),
    ),
    (
        "led/control-active.svg",
        include_bytes!("../../../../Manual/themes/led/control-active.svg"),
    ),
    (
        "led/control-inactive.svg",
        include_bytes!("../../../../Manual/themes/led/control-inactive.svg"),
    ),
    (
        "led/fader-blue.svg",
        include_bytes!("../../../../Manual/themes/led/fader-blue.svg"),
    ),
    (
        "led/functions-active.svg",
        include_bytes!("../../../../Manual/themes/led/functions-active.svg"),
    ),
    (
        "led/functions-inactive.svg",
        include_bytes!("../../../../Manual/themes/led/functions-inactive.svg"),
    ),
    (
        "led/green-active.svg",
        include_bytes!("../../../../Manual/themes/led/green-active.svg"),
    ),
    (
        "led/green-inactive.svg",
        include_bytes!("../../../../Manual/themes/led/green-inactive.svg"),
    ),
    (
        "led/knob-back-lit-blue.svg",
        include_bytes!("../../../../Manual/themes/led/knob-back-lit-blue.svg"),
    ),
    (
        "led/knob-back.svg",
        include_bytes!("../../../../Manual/themes/led/knob-back.svg"),
    ),
    (
        "led/knob-blue.svg",
        include_bytes!("../../../../Manual/themes/led/knob-blue.svg"),
    ),
    (
        "led/red-active.svg",
        include_bytes!("../../../../Manual/themes/led/red-active.svg"),
    ),
    (
        "led/red-inactive.svg",
        include_bytes!("../../../../Manual/themes/led/red-inactive.svg"),
    ),
    (
        "led/target-active.svg",
        include_bytes!("../../../../Manual/themes/led/target-active.svg"),
    ),
    (
        "led/target-inactive.svg",
        include_bytes!("../../../../Manual/themes/led/target-inactive.svg"),
    ),
    // Nur der Schnitt, den die LED-Grafiken nutzen (font-weight bold).
    (
        "led/UbuntuSans-Bold.ttf",
        include_bytes!("../../../../Manual/themes/led/UbuntuSans-Bold.ttf"),
    ),
    (
        "led/UFL-1.0.txt",
        include_bytes!("../../../../Manual/themes/led/UFL-1.0.txt"),
    ),
    (
        "led2/control-active.svg",
        include_bytes!("../../../../Manual/themes/led2/control-active.svg"),
    ),
    (
        "led2/control-inactive.svg",
        include_bytes!("../../../../Manual/themes/led2/control-inactive.svg"),
    ),
    (
        "led2/fader-blue.svg",
        include_bytes!("../../../../Manual/themes/led2/fader-blue.svg"),
    ),
    (
        "led2/functions-active.svg",
        include_bytes!("../../../../Manual/themes/led2/functions-active.svg"),
    ),
    (
        "led2/functions-inactive.svg",
        include_bytes!("../../../../Manual/themes/led2/functions-inactive.svg"),
    ),
    (
        "led2/green-active.svg",
        include_bytes!("../../../../Manual/themes/led2/green-active.svg"),
    ),
    (
        "led2/green-inactive.svg",
        include_bytes!("../../../../Manual/themes/led2/green-inactive.svg"),
    ),
    (
        "led2/knob-back-lit-blue.svg",
        include_bytes!("../../../../Manual/themes/led2/knob-back-lit-blue.svg"),
    ),
    (
        "led2/knob-back.svg",
        include_bytes!("../../../../Manual/themes/led2/knob-back.svg"),
    ),
    (
        "led2/knob-blue.svg",
        include_bytes!("../../../../Manual/themes/led2/knob-blue.svg"),
    ),
    (
        "led2/red-active.svg",
        include_bytes!("../../../../Manual/themes/led2/red-active.svg"),
    ),
    (
        "led2/red-inactive.svg",
        include_bytes!("../../../../Manual/themes/led2/red-inactive.svg"),
    ),
    (
        "led2/target-active.svg",
        include_bytes!("../../../../Manual/themes/led2/target-active.svg"),
    ),
    (
        "led2/target-inactive.svg",
        include_bytes!("../../../../Manual/themes/led2/target-inactive.svg"),
    ),
    // Nur der Schnitt, den die LED-Grafiken nutzen (font-weight bold).
    (
        "led2/UbuntuSans-Bold.ttf",
        include_bytes!("../../../../Manual/themes/led2/UbuntuSans-Bold.ttf"),
    ),
    (
        "led2/UFL-1.0.txt",
        include_bytes!("../../../../Manual/themes/led2/UFL-1.0.txt"),
    ),
    (
        "led3/control-active.svg",
        include_bytes!("../../../../Manual/themes/led3/control-active.svg"),
    ),
    (
        "led3/control-inactive.svg",
        include_bytes!("../../../../Manual/themes/led3/control-inactive.svg"),
    ),
    (
        "led3/fader-blue.svg",
        include_bytes!("../../../../Manual/themes/led3/fader-blue.svg"),
    ),
    (
        "led3/functions-active.svg",
        include_bytes!("../../../../Manual/themes/led3/functions-active.svg"),
    ),
    (
        "led3/functions-inactive.svg",
        include_bytes!("../../../../Manual/themes/led3/functions-inactive.svg"),
    ),
    (
        "led3/green-active.svg",
        include_bytes!("../../../../Manual/themes/led3/green-active.svg"),
    ),
    (
        "led3/green-inactive.svg",
        include_bytes!("../../../../Manual/themes/led3/green-inactive.svg"),
    ),
    (
        "led3/knob-back-lit-blue.svg",
        include_bytes!("../../../../Manual/themes/led3/knob-back-lit-blue.svg"),
    ),
    (
        "led3/knob-back.svg",
        include_bytes!("../../../../Manual/themes/led3/knob-back.svg"),
    ),
    (
        "led3/knob-blue.svg",
        include_bytes!("../../../../Manual/themes/led3/knob-blue.svg"),
    ),
    (
        "led3/red-active.svg",
        include_bytes!("../../../../Manual/themes/led3/red-active.svg"),
    ),
    (
        "led3/red-inactive.svg",
        include_bytes!("../../../../Manual/themes/led3/red-inactive.svg"),
    ),
    (
        "led3/target-active.svg",
        include_bytes!("../../../../Manual/themes/led3/target-active.svg"),
    ),
    (
        "led3/target-inactive.svg",
        include_bytes!("../../../../Manual/themes/led3/target-inactive.svg"),
    ),
    // Nur der Schnitt, den die LED-Grafiken nutzen (font-weight bold).
    (
        "led3/UbuntuSans-Bold.ttf",
        include_bytes!("../../../../Manual/themes/led3/UbuntuSans-Bold.ttf"),
    ),
    (
        "led3/UFL-1.0.txt",
        include_bytes!("../../../../Manual/themes/led3/UFL-1.0.txt"),
    ),
    (
        "led-light/control-active.svg",
        include_bytes!("../../../../Manual/themes/led-light/control-active.svg"),
    ),
    (
        "led-light/control-inactive.svg",
        include_bytes!("../../../../Manual/themes/led-light/control-inactive.svg"),
    ),
    (
        "led-light/fader-blue.svg",
        include_bytes!("../../../../Manual/themes/led-light/fader-blue.svg"),
    ),
    (
        "led-light/functions-active.svg",
        include_bytes!("../../../../Manual/themes/led-light/functions-active.svg"),
    ),
    (
        "led-light/functions-inactive.svg",
        include_bytes!("../../../../Manual/themes/led-light/functions-inactive.svg"),
    ),
    (
        "led-light/green-active.svg",
        include_bytes!("../../../../Manual/themes/led-light/green-active.svg"),
    ),
    (
        "led-light/green-inactive.svg",
        include_bytes!("../../../../Manual/themes/led-light/green-inactive.svg"),
    ),
    (
        "led-light/knob-back-lit-blue.svg",
        include_bytes!("../../../../Manual/themes/led-light/knob-back-lit-blue.svg"),
    ),
    (
        "led-light/knob-back.svg",
        include_bytes!("../../../../Manual/themes/led-light/knob-back.svg"),
    ),
    (
        "led-light/knob-blue.svg",
        include_bytes!("../../../../Manual/themes/led-light/knob-blue.svg"),
    ),
    (
        "led-light/red-active.svg",
        include_bytes!("../../../../Manual/themes/led-light/red-active.svg"),
    ),
    (
        "led-light/red-inactive.svg",
        include_bytes!("../../../../Manual/themes/led-light/red-inactive.svg"),
    ),
    (
        "led-light/target-active.svg",
        include_bytes!("../../../../Manual/themes/led-light/target-active.svg"),
    ),
    (
        "led-light/target-inactive.svg",
        include_bytes!("../../../../Manual/themes/led-light/target-inactive.svg"),
    ),
    // Nur der Schnitt, den die LED-Grafiken nutzen (font-weight bold).
    (
        "led-light/UbuntuSans-Bold.ttf",
        include_bytes!("../../../../Manual/themes/led-light/UbuntuSans-Bold.ttf"),
    ),
    (
        "led-light/UFL-1.0.txt",
        include_bytes!("../../../../Manual/themes/led-light/UFL-1.0.txt"),
    ),
];

/// Merkliste im Theme-Ordner: welche mitgelieferten Dateien schon einmal
/// abgelegt wurden, eine pro Zeile: `datei<TAB>fnv` (Prüfsumme der
/// abgelegten Fassung; ältere Merklisten: nur der Name).
const BUNDLED_RECORD: &str = ".bundled";

/// Frühere Fassungen der mitgelieferten Dateien (FNV-1a 64, aus der
/// Git-Geschichte), aus der Zeit, als die Merkliste noch keine Prüfsummen
/// trug: eine Datei mit einer davon ist unverändert und darf ersetzt werden.
/// Neue Fassungen brauchen hier keinen Eintrag mehr (die Merkliste kennt sie).
const FORMER: &[(&str, u64)] = &[
    ("voicemeeter-style.toml", 0x524313e012499a0d),
    ("voicemeeter-style.toml", 0x773b17264d88457d),
    ("voicemeeter-style.toml", 0xc657140df4fdda2a),
    ("voicemeeter-style.toml", 0xe01a514b7ff06f63),
    ("voicemeeter-style.toml", 0x58ca62c707d5813e),
    ("voicemeeter-style.toml", 0x44ddf80856564845),
    ("voicemeeter-style.toml", 0x5c487ebdc9910094),
    ("starship-console.toml", 0x2173491ff3bf2656),
    ("starship-console.toml", 0x764f0b99994a1ccf),
    ("starship-console.toml", 0x01f9f0682b26d063),
    ("starship-console.toml", 0xf0defa0660ead679),
    ("starship-console.toml", 0xd90280d8106df673),
    ("starship-console.toml", 0x3f8cbf9fa9f2e3c6),
    ("vintage-console.toml", 0x36eb3ec087162d8e),
    ("vintage-console.toml", 0x970968f369e70dba),
    ("vintage-console/knob-back.svg", 0x3b57dfff9fc5ad29),
    ("vintage-console/knob.svg", 0x75b84a47c327b310),
];

/// FNV-1a 64: stabil über Rust-Versionen (anders als `DefaultHasher`).
fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Legt die mitgelieferten Themes beim Start in `dir` ab: beim ersten Start
/// alle, später neu hinzugekommene. Unveränderte ältere Fassungen werden durch
/// die neue ersetzt; eine bearbeitete Datei wird nie überschrieben, eine
/// gelöschte kommt nicht wieder (dafür [`restore_bundled`]). Gibt die
/// abgelegten Dateinamen zurück.
pub fn install_bundled(dir: &Path) -> std::io::Result<Vec<&'static str>> {
    sync_bundled(dir, false)
}

/// Wie [`install_bundled`], legt aber auch gelöschte Beispiele wieder an
/// (Knopf auf der Themes-Seite). Bearbeitete bleiben, wie sie sind.
pub fn restore_bundled(dir: &Path) -> std::io::Result<Vec<&'static str>> {
    sync_bundled(dir, true)
}

fn sync_bundled(dir: &Path, restore_deleted: bool) -> std::io::Result<Vec<&'static str>> {
    let record = dir.join(BUNDLED_RECORD);
    let old = std::fs::read_to_string(&record).unwrap_or_default();
    // Datei → Prüfsumme der abgelegten Fassung (None: alte Merkliste).
    let mut known: Vec<(String, Option<u64>)> = old
        .lines()
        .filter_map(|l| {
            let mut parts = l.trim().splitn(2, '\t');
            let file = parts.next().filter(|f| !f.is_empty())?;
            let hash = parts
                .next()
                .and_then(|h| u64::from_str_radix(h.trim(), 16).ok());
            Some((file.to_string(), hash))
        })
        .collect();
    let mut installed = Vec::new();
    let all = BUNDLED
        .iter()
        .map(|(f, c)| (*f, c.as_bytes()))
        .chain(BUNDLED_FILES.iter().copied());
    for (file, content) in all {
        let want = fnv(content);
        let path = dir.join(file);
        let entry = known.iter().position(|(f, _)| f == file);
        let recorded = entry.and_then(|i| known[i].1);
        let write = match std::fs::read(&path) {
            // Fehlt: neu, oder gelöscht (nur beim Wiederherstellen).
            Err(_) => entry.is_none() || restore_deleted,
            Ok(have) => {
                let have = fnv(&have);
                // Unverändert (abgelegte oder frühere Fassung), aber veraltet.
                have != want && (recorded == Some(have) || FORMER.contains(&(file, have)))
            }
        };
        if write {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&path, content)?;
            installed.push(file);
        }
        // Merken: die Fassung auf der Platte, wenn es unsere aktuelle ist.
        let now = std::fs::read(&path)
            .ok()
            .map(|d| fnv(&d))
            .filter(|h| *h == want)
            .or(recorded);
        match entry {
            Some(i) => known[i].1 = now,
            None => known.push((file.to_string(), now)),
        }
    }
    let text: String = known
        .iter()
        .map(|(f, h)| match h {
            Some(h) => format!("{f}\t{h:016x}\n"),
            None => format!("{f}\n"),
        })
        .collect();
    if text != old {
        std::fs::create_dir_all(dir)?;
        std::fs::write(&record, text)?;
    }
    Ok(installed)
}

/// Liest alle `*.toml` aus `dir`, nach Dateiname sortiert. Ein fehlender
/// Ordner ist keine Fehlermeldung (noch keine eigenen Themes).
pub fn scan(dir: &Path) -> Vec<UserTheme> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml") && p.is_file())
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|file| {
            let stem = file
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let text = std::fs::read_to_string(&file);
            let mut parsed = match &text {
                Ok(text) => parse(text),
                Err(e) => Parsed {
                    name: None,
                    tokens: None,
                    shapes: SHAPES_DEFAULT,
                    layers: [SHAPES_DEFAULT, super::shapes::ultra_layer(&SHAPES_DEFAULT)],
                    images: Vec::new(),
                    buttons: Default::default(),
                    errors: vec![e.to_string()],
                },
            };
            let dir = file.parent().unwrap_or(Path::new("."));
            let (images, image_errors) = super::images::load_all(dir, &parsed.images);
            for (field, e) in image_errors {
                let line = text
                    .as_deref()
                    .ok()
                    .and_then(|t| find_key_line(t, Some("images"), &field));
                parsed.errors.push(format!(
                    "{}{e}",
                    line.map(|l| tr!("Line {line}: ", line = l))
                        .unwrap_or_default()
                ));
            }
            let (buttons, button_errors) = super::buttons::load(dir, &parsed.buttons);
            for (section, field, e) in button_errors {
                let line = text
                    .as_deref()
                    .ok()
                    .and_then(|t| find_key_line(t, Some(section), &field));
                parsed.errors.push(format!(
                    "{}{e}",
                    line.map(|l| tr!("Line {line}: ", line = l))
                        .unwrap_or_default()
                ));
            }
            UserTheme {
                id: format!("{ID_PREFIX}{stem}"),
                name: parsed.name.unwrap_or_else(|| stem.clone()),
                file,
                // Bleibt bis zum Programmende: ein paar KiB pro Neuladen, dafür
                // braucht `t()` keine Lebensdauer-Verwaltung.
                tokens: parsed.tokens.map(|t| &*Box::leak(Box::new(t))),
                shapes: Box::leak(Box::new(parsed.shapes)),
                layers: parsed.layers.map(|l| &*Box::leak(Box::new(l))),
                images: Box::leak(Box::new(images)),
                buttons: Box::leak(Box::new(buttons)),
                errors: parsed.errors,
            }
        })
        .collect()
}

/// Zerlegt eine Theme-Datei.
pub fn parse(text: &str) -> Parsed {
    let table: toml::Table = match text.parse() {
        Ok(t) => t,
        Err(e) => {
            let at = e
                .span()
                .map(|s| tr!("Line {line}: ", line = line_of(text, s.start)))
                .unwrap_or_default();
            return Parsed {
                name: None,
                tokens: None,
                shapes: SHAPES_DEFAULT,
                layers: [SHAPES_DEFAULT, super::shapes::ultra_layer(&SHAPES_DEFAULT)],
                images: Vec::new(),
                buttons: Default::default(),
                errors: vec![format!("{at}{}", e.message())],
            };
        }
    };
    let mut errors = Vec::new();
    let key_line = |section: Option<&str>, key: &str| find_key_line(text, section, key);
    let at = |line: Option<usize>| {
        line.map(|l| tr!("Line {line}: ", line = l))
            .unwrap_or_default()
    };

    let name = match table.get("name") {
        Some(toml::Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Some(_) => {
            errors.push(format!(
                "{}{}",
                at(key_line(None, "name")),
                tr!("name must be a text")
            ));
            None
        }
        None => None,
    };

    let mut tokens = presets::BUILTIN[0].tokens.to_owned();
    let mut shapes = *presets::BUILTIN[0].shapes;
    match table.get("base") {
        None => {}
        Some(toml::Value::String(id)) => match presets::by_id(id) {
            Some(b) => {
                tokens = *b.tokens;
                shapes = *b.shapes;
            }
            None => {
                let known: Vec<_> = BUILTIN.iter().map(|b| b.id).collect();
                errors.push(format!(
                    "{}{}",
                    at(key_line(None, "base")),
                    tr!(
                        "base \"{id}\" unknown (known: {known}); using dark-amber",
                        id = id,
                        known = known.join(", ")
                    )
                ));
            }
        },
        Some(_) => errors.push(format!(
            "{}{}",
            at(key_line(None, "base")),
            tr!("base must be a text")
        )),
    }

    for (key, _) in table.iter().filter(|(k, _)| {
        !matches!(
            k.as_str(),
            "name"
                | "base"
                | "colors"
                | "shape"
                | "images"
                | "buttons_target"
                | "buttons_control"
                | "buttons_function"
        )
    }) {
        errors.push(format!(
            "{}{}",
            at(key_line(None, key)),
            tr!("unknown entry \"{key}\" (allowed: name, base, [colors], [shape], [images], [buttons_target], [buttons_control], [buttons_function])", key = key)
        ));
    }

    let mut images = Vec::new();
    match table.get("images") {
        None => {}
        Some(toml::Value::Table(fields)) => {
            for (field, value) in fields {
                let line = at(key_line(Some("images"), field));
                if let Err(e) = super::images::check_field(field) {
                    errors.push(format!("{line}{e}"));
                    continue;
                }
                match value.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    Some(file) => images.push((field.clone(), file.to_string())),
                    None => errors.push(format!(
                        "{line}{}",
                        tr!("{key} must be a file name", key = field)
                    )),
                }
            }
        }
        Some(_) => errors.push(format!(
            "{}{}",
            at(key_line(None, "images")),
            tr!("images must be a table ([images])")
        )),
    }

    let mut buttons = super::buttons::Parsed::default();
    for g in super::buttons::Group::ALL {
        let section = g.section();
        match table.get(section) {
            None => {}
            Some(toml::Value::Table(fields)) => {
                for (field, e) in super::buttons::parse_section(&mut buttons, g, fields) {
                    errors.push(format!("{}{e}", at(key_line(Some(section), &field))));
                }
            }
            Some(_) => errors.push(format!(
                "{}{}",
                at(key_line(None, section)),
                tr!("{key} must be a table ([{key}])", key = section)
            )),
        }
    }

    // `[shape.compact]`/`[shape.ultra]` gelten über `[shape]` (BUG-040).
    let mut layer_tables: Vec<(usize, &toml::Table)> = Vec::new();
    match table.get("shape") {
        None => {}
        Some(toml::Value::Table(fields)) => {
            for (field, value) in fields {
                if let (Some(i), Some(t)) = (LAYERS.iter().position(|l| l == field), value.as_table()) {
                    layer_tables.push((i, t));
                    continue;
                }
                if let Err(e) = set_shape(&mut shapes, field, value) {
                    errors.push(format!("{}{e}", at(key_line(Some("shape"), field))));
                }
            }
        }
        Some(_) => errors.push(format!(
            "{}{}",
            at(key_line(None, "shape")),
            tr!("shape must be a table ([shape])")
        )),
    }

    match table.get("colors") {
        None => {}
        Some(toml::Value::Table(colors)) => {
            for (role, value) in colors {
                let line = at(key_line(Some("colors"), role));
                let Some(slot) = tokens.get_mut(role) else {
                    errors.push(format!(
                        "{line}{}{}",
                        tr!("unknown role \"{role}\"", role = role),
                        suggest(role)
                    ));
                    continue;
                };
                match value.as_str().map(parse_color) {
                    Some(Some(c)) => *slot = c,
                    _ => errors.push(format!(
                        "{line}{role}: {}",
                        tr!("color expected as \"#RRGGBB\" or \"#RRGGBBAA\"")
                    )),
                }
            }
            derive_roles(&mut tokens, |role| colors.contains_key(role));
        }
        Some(_) => errors.push(format!(
            "{}{}",
            at(key_line(None, "colors")),
            tr!("colors must be a table ([colors])")
        )),
    }

    let mut layers = [shapes, super::shapes::ultra_layer(&shapes)];
    for (i, fields) in layer_tables {
        let section = format!("shape.{}", LAYERS[i]);
        for (field, value) in fields {
            if let Err(e) = set_shape(&mut layers[i], field, value) {
                errors.push(format!("{}{e}", at(key_line(Some(&section), field))));
            }
        }
    }

    Parsed {
        name,
        tokens: Some(tokens),
        shapes,
        layers,
        images,
        buttons,
        errors,
    }
}

/// Rollen, die ein eigenes Theme nicht setzt, aber aus gesetzten ableiten
/// soll (statt sie von `base` zu erben): die Schrift aktiver Knöpfe aus
/// `control`/`accent`/`text_on_color`, `meter_bg` = `panel_deep`, die
/// Peak-Farben = Zonenfarbe zu 35 % auf `meter_bg` (wie `meter_peak = "opacity"`
/// mit dem Standardwert), wenn die Datei Zonenfarbe oder Grund ändert.
fn derive_roles(t: &mut Tokens, set: impl Fn(&str) -> bool) {
    // Schrift aktiver Knöpfe: folgt der Farbe, aus der sie in allen
    // eingebauten Themes besteht.
    for (role, from) in [
        ("control_text", "control"),
        ("accent_text", "accent"),
        ("mute_text", "text_on_color"),
        ("solo_text", "text_on_color"),
        // Gruppenrahmen (BUG-045) folgen den Kanalrahmen.
        ("frame_hardware", "frame_input"),
        ("frame_virtual", "frame_input"),
        ("frame_bus_a", "frame_bus"),
        ("frame_bus_b", "frame_bus"),
        ("strip_frame_hardware", "frame_input"),
        ("strip_frame_virtual", "frame_input"),
        ("strip_frame_bus_a", "frame_bus"),
        ("strip_frame_bus_b", "frame_bus"),
    ] {
        if !set(role) && set(from) {
            let c = t.get(from).unwrap_or(Color::BLACK);
            if let Some(slot) = t.get_mut(role) {
                *slot = c;
            }
        }
    }
    // Haltelinie wie bisher: `ink` zu 85 % auf dem Meter-Grund, wenn die
    // Datei einen davon ändert.
    if !set("meter_hold") && (set("ink") || set("meter_bg") || set("panel_deep")) {
        let bg = if !set("meter_bg") && set("panel_deep") { t.panel_deep } else { t.meter_bg };
        t.meter_hold = super::mix(bg, t.ink, 0.85);
    }
    if !set("meter_bg") && set("panel_deep") {
        t.meter_bg = t.panel_deep;
    }
    let zones = [
        ("meter_low", "meter_peak_low"),
        ("meter_mid", "meter_peak_mid"),
        ("meter_high", "meter_peak_high"),
        ("meter_clip", "meter_peak_clip"),
    ];
    let bg_changed = set("meter_bg") || set("panel_deep");
    for (zone, peak) in zones {
        if !set(peak) && (set(zone) || bg_changed) {
            let c = super::mix(
                t.meter_bg,
                t.get(zone).unwrap_or(t.meter_bg),
                SHAPES_DEFAULT.meter_peak_opacity,
            );
            if let Some(slot) = t.get_mut(peak) {
                *slot = Color { a: 1.0, ..c };
            }
        }
    }
}

/// Die Felder von `[shape]`: Name, Beschreibung (für EXPORT und
/// Fehlermeldungen). Reihenfolge = Reihenfolge im Export.
pub const SHAPE_FIELDS: &[(&str, &str)] = &[
    ("radius_small", "Knöpfe, Felder, Routing (px, 0–40)"),
    ("radius_mid", "Felder im Kanalkopf, Tooltips, Reiter (px, 0–40)"),
    ("radius_large", "Kanal- und Buskasten, Profilmenü (px, 0–40)"),
    ("radius_dialog", "Dialoge (px, 0–40)"),
    ("border", "Randstärke (px, 0–4)"),
    ("button", "\"outline\" (Rand), \"filled\" (Farbfläche, Randfarbe wird Füllung) oder \"glow\" (plastisch, eingeschaltet farbig leuchtend)"),
    ("pill", "Knöpfe voll gerundet (true/false)"),
    ("knob", "Regler: \"arc\" (Bogen), \"bar\" (Balken), \"ring\" (voller Ring mit Punkt) oder \"dome\" (plastische Kuppel mit Zeigerkerbe)"),
    ("fader_cap", "Fader: \"classic\", \"pill\", \"round\" (breite Bahn, runder Knopf mit dB-Wert) \"track\" (breite Bahn bis zum Wert gefüllt, Knopf = obere Rundung) oder \"grip\" (vertiefte Rinne, plastische Kappe mit Griffrillen)"),
    ("meter_style", "Pegelanzeige: \"bar\" (Balken), \"led\" (LED-Kette), \"led_framed\" (LEDs im Rahmen), \"led_round\" (runde LEDs), \"gradient\" (Farbverlauf), \"line\" (nur Linie), \"blocks\" (große Blöcke, Enden rund)"),
    ("meter_mode", "was die Pegelanzeige hell zeigt: \"rms\" (RMS als Balken, bis zur Spitze gedimmt) oder \"peak\" (Spitzenpegel als Balken, RMS als Linie in meter_rms_line); Haltelinie in meter_hold"),
    ("meter_peak", "Pegelbereich zwischen RMS und Spitze: \"opacity\" (Zonenfarbe mit meter_peak_opacity) oder \"colors\" (Farben meter_peak_low/mid/high/clip)"),
    ("meter_peak_opacity", "Deckkraft dieses Bereichs bei meter_peak = \"opacity\" (0.05–1)"),
    ("meter_unlit_opacity", "Deckkraft nicht leuchtender LEDs (0–1)"),
    ("meter_width", "Breite einer Stereo-Pegelanzeige (px, 6–30)"),
    ("header", "Dialogtitel: \"line\" (Text) oder \"bar\" (Farbbalken)"),
    ("frame", "Rahmen: \"box\" (Kasten) oder \"elbow\" (Farbbalken, Name im Balken)"),
    ("font", "Schrift: \"system\" oder \"condensed\" (schmal, mitgeliefert)"),
    ("uppercase", "feste Beschriftungen in Großbuchstaben (true/false)"),
    ("route_arrow", "Dreieck ▶ vor den Routing-Knöpfen A1 … B2 (true/false)"),
    ("fader_scale", "dB-Skala neben dem Fader (true/false; false: breiterer Fader statt Skala)"),
    ("fader_well", "versunkener Rahmen um den Fader (true/false)"),
    ("fader_well_width", "Breite des versunkenen Rahmens (px, 0 = wie der Eingangs-Fader, sonst 12–60)"),
    ("fader_cap_width", "Breite der Fader-Kappe bei classic, pill, grip und Kappen-Grafik (px, 0 = Standard, sonst 6–60; darf breiter sein als fader_well_width)"),
    ("fader_travel_inset", "Abstand der äußersten Wertmarke (Kappenmitte bei Minimum/Maximum) zum Ende von Bahn bzw. Mulde: \"auto\" (Kappe bleibt in der Bahn) oder px 0–60; gesetzt steht die Kappenmitte immer auf dem Wert und ragt über das Ende der Bahn"),
    ("knob_size", "Durchmesser der Drehregler GATE, COMP, LIM, DELAY (px, 20–48, Standard 28; Grafiken wachsen mit)"),
    ("fader_readout", "dB-Wert unter dem Fader (true/false; false passt zu fader_cap = \"round\")"),
    ("tabs", "Reiter der Einstellungen: \"list\" (Liste) oder \"blocks\" (Farbblöcke, Farben tab_block/tab_block_active)"),
    ("strip_width", "Breite eines Eingangskanals (px, 60–200; ultrakompakt Standard 84)"),
    ("bus_width", "Breite eines Busses (px, 60–200; ultrakompakt Standard 94)"),
    ("hardware_spacing", "Abstand nach den Hardware-Kanälen (px, 0–60; 0 = direkt anschließend)"),
    ("hardware_channel_spacing", "Abstand zwischen Hardware-Kanälen (px, 0–60)"),
    ("virtual_spacing", "Abstand nach den virtuellen Kanälen (px, 0–60)"),
    ("virtual_channel_spacing", "Abstand zwischen virtuellen Kanälen (px, 0–60)"),
    ("bus_spacing", "Abstand nach den Bussen, rechter Rand (px, 0–60)"),
    ("bus_a_spacing", "Abstand zwischen A-Bussen (px, 0–60)"),
    ("bus_b_spacing", "Abstand zwischen B-Bussen (px, 0–60)"),
    ("bus_ab_spacing", "Abstand zwischen dem letzten A- und dem ersten B-Bus (px, 0–60)"),
    ("strip_sections", "Reihenfolge der Sektionen eines Eingangskanals: Liste aus \"header\", \"fader\", \"functions\", \"knobs\", \"color\", \"apps\"; nicht genannte folgen in dieser Reihenfolge"),
    ("bus_sections", "Reihenfolge der Sektionen eines Busses: Liste aus \"header\", \"fader\", \"knobs\", \"buttons\"; nicht genannte folgen in dieser Reihenfolge"),
    ("group_frame", "Rahmen um die Kanalgruppen: \"none\" oder \"elbow\" (Farbbalken, Gruppenname im oberen Balken; Farben frame_hardware, frame_virtual, frame_bus_a, frame_bus_b)"),
    ("bus_frame_split", "A- und B-Busse in getrennten Gruppenrahmen (true/false; Abstand dazwischen bus_ab_spacing)"),
    ("hardware_frame_left", "Gruppenrahmen der Hardware-Kanäle mit linkem Balken (true/false; false: nur oben und unten)"),
    ("virtual_frame_left", "Gruppenrahmen der virtuellen Kanäle mit linkem Balken (true/false)"),
    ("bus_frame_left", "Gruppenrahmen der Busse (getrennt: der A-Busse) mit linkem Balken (true/false)"),
    ("bus_b_frame_left", "getrennter Gruppenrahmen der B-Busse mit linkem Balken (true/false; false und bus_ab_spacing = 0: schließt nahtlos an A an)"),
];

/// Liste von Sektionsnamen → Reihenfolge (BUG-044): jeder Name höchstens
/// einmal, nicht genannte hinten in der üblichen Reihenfolge.
fn sections<const N: usize>(field: &str, value: &toml::Value, names: &[&str; N]) -> Result<[u8; N], String> {
    let allowed = names.join(", ");
    let bad = || format!("{field}: {}", tr!("list of section names expected ({values})", values = allowed));
    let list = value.as_array().ok_or_else(bad)?;
    let mut order: Vec<u8> = Vec::with_capacity(N);
    for v in list {
        let name = v.as_str().ok_or_else(bad)?;
        let i = names.iter().position(|n| *n == name).ok_or_else(bad)? as u8;
        if order.contains(&i) {
            return Err(format!("{field}: {}", tr!("\"{name}\" appears twice", name = name)));
        }
        order.push(i);
    }
    for i in 0..N as u8 {
        if !order.contains(&i) {
            order.push(i);
        }
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&order);
    Ok(out)
}

/// Reihenfolge als TOML-Liste der Namen.
fn section_list<const N: usize>(order: &[u8; N], names: &[&str; N]) -> String {
    let items: Vec<String> = order.iter().map(|i| format!("\"{}\"", names[usize::from(*i).min(N - 1)])).collect();
    format!("[{}]", items.join(", "))
}

/// Unterabschnitte von `[shape]` für die Ansichten (Index in `Parsed::layers`).
pub const LAYERS: [&str; 2] = ["compact", "ultra"];

/// Setzt ein Feld von `[shape]`; Fehlermeldung ohne Zeilennummer.
fn set_shape(sh: &mut Shapes, field: &str, value: &toml::Value) -> Result<(), String> {
    fn number(field: &str, v: &toml::Value, max: f32) -> Result<f32, String> {
        let n = match v {
            toml::Value::Integer(i) => *i as f32,
            toml::Value::Float(f) => *f as f32,
            _ => {
                return Err(format!(
                    "{field}: {}",
                    tr!("number expected ({min}–{max})", min = 0, max = max)
                ))
            }
        };
        if (0.0..=max).contains(&n) {
            Ok(n)
        } else {
            Err(format!(
                "{field}: {}",
                tr!(
                    "{value} is not within {min}–{max}",
                    value = n,
                    min = 0,
                    max = max
                )
            ))
        }
    }
    fn range(field: &str, v: &toml::Value, min: f32, max: f32) -> Result<f32, String> {
        let n = match v {
            toml::Value::Integer(i) => *i as f32,
            toml::Value::Float(f) => *f as f32,
            _ => {
                return Err(format!(
                    "{field}: {}",
                    tr!("number expected ({min}–{max})", min = min, max = max)
                ))
            }
        };
        if (min..=max).contains(&n) {
            Ok(n)
        } else {
            Err(format!(
                "{field}: {}",
                tr!(
                    "{value} is not within {min}–{max}",
                    value = n,
                    min = min,
                    max = max
                )
            ))
        }
    }
    /// 0 (automatisch) oder eine Zahl in `min..=max`.
    fn auto_or(field: &str, v: &toml::Value, min: f32, max: f32) -> Result<f32, String> {
        match number(field, v, max)? {
            0.0 => Ok(0.0),
            _ => range(field, v, min, max),
        }
    }
    fn flag(field: &str, v: &toml::Value) -> Result<bool, String> {
        v.as_bool()
            .ok_or_else(|| format!("{field}: {}", tr!("true or false expected")))
    }
    fn choice<T: Copy>(field: &str, v: &toml::Value, options: &[(&str, T)]) -> Result<T, String> {
        let names: Vec<_> = options.iter().map(|(n, _)| format!("\"{n}\"")).collect();
        v.as_str()
            .and_then(|s| {
                options
                    .iter()
                    .find(|(n, _)| n.eq_ignore_ascii_case(s.trim()))
                    .map(|(_, t)| *t)
            })
            .ok_or_else(|| {
                format!(
                    "{field}: {}",
                    tr!("allowed are {values}", values = names.join(", "))
                )
            })
    }
    match field {
        "radius_small" => sh.radius_small = number(field, value, 40.0)?,
        "radius_mid" => sh.radius_mid = number(field, value, 40.0)?,
        "radius_large" => sh.radius_large = number(field, value, 40.0)?,
        "radius_dialog" => sh.radius_dialog = number(field, value, 40.0)?,
        "border" => sh.border = number(field, value, 4.0)?,
        "button" => sh.button = choice(field, value, BUTTONS)?,
        "pill" => sh.pill = flag(field, value)?,
        "knob" => sh.knob = choice(field, value, KNOBS)?,
        "fader_cap" => sh.fader_cap = choice(field, value, CAPS)?,
        "meter_style" => sh.meter = choice(field, value, METERS)?,
        // Älteres Feld (bis 2026-12-05): true = LED-Kette, false = Balken.
        "meter_segmented" => {
            sh.meter = if flag(field, value)? {
                MeterStyle::Led
            } else {
                MeterStyle::Bar
            }
        }
        "meter_peak" => sh.meter_peak = choice(field, value, PEAKS)?,
        "meter_mode" => sh.meter_mode = choice(field, value, MODES)?,
        "meter_peak_opacity" => sh.meter_peak_opacity = range(field, value, 0.05, 1.0)?,
        "meter_unlit_opacity" => sh.meter_unlit_opacity = range(field, value, 0.0, 1.0)?,
        "meter_width" => sh.meter_width = range(field, value, 6.0, 30.0)?,
        "strip_width" => sh.strip_width = range(field, value, 60.0, 200.0)?,
        "bus_width" => sh.bus_width = range(field, value, 60.0, 200.0)?,
        "hardware_spacing" => sh.hardware_spacing = range(field, value, 0.0, 60.0)?,
        "hardware_channel_spacing" => sh.hardware_channel_spacing = range(field, value, 0.0, 60.0)?,
        "virtual_spacing" => sh.virtual_spacing = range(field, value, 0.0, 60.0)?,
        "virtual_channel_spacing" => sh.virtual_channel_spacing = range(field, value, 0.0, 60.0)?,
        "bus_spacing" => sh.bus_spacing = range(field, value, 0.0, 60.0)?,
        "bus_a_spacing" => sh.bus_a_spacing = range(field, value, 0.0, 60.0)?,
        "bus_b_spacing" => sh.bus_b_spacing = range(field, value, 0.0, 60.0)?,
        "bus_ab_spacing" => sh.bus_ab_spacing = range(field, value, 0.0, 60.0)?,
        "strip_sections" => sh.strip_sections = sections(field, value, &super::shapes::STRIP_SECTIONS)?,
        "bus_sections" => sh.bus_sections = sections(field, value, &super::shapes::BUS_SECTIONS)?,
        "header" => sh.header = choice(field, value, HEADERS)?,
        "frame" => sh.frame = choice(field, value, FRAMES)?,
        "group_frame" => sh.group_frame = choice(field, value, GROUP_FRAMES)?,
        "bus_frame_split" => sh.bus_frame_split = flag(field, value)?,
        "hardware_frame_left" => sh.hardware_frame_left = flag(field, value)?,
        "virtual_frame_left" => sh.virtual_frame_left = flag(field, value)?,
        "bus_frame_left" => sh.bus_frame_left = flag(field, value)?,
        "bus_b_frame_left" => sh.bus_b_frame_left = flag(field, value)?,
        "font" => sh.font = choice(field, value, FONTS)?,
        "uppercase" => sh.uppercase = flag(field, value)?,
        "route_arrow" => sh.route_arrow = flag(field, value)?,
        "fader_readout" => sh.fader_readout = flag(field, value)?,
        "fader_scale" => sh.fader_scale = flag(field, value)?,
        "fader_well" => sh.fader_well = flag(field, value)?,
        "fader_well_width" => sh.fader_well_width = auto_or(field, value, 12.0, 60.0)?,
        "fader_cap_width" => sh.fader_cap_width = auto_or(field, value, 6.0, 60.0)?,
        "knob_size" => sh.knob_size = range(field, value, 20.0, 48.0)?,
        "fader_travel_inset" => {
            sh.fader_travel_inset = match value.as_str() {
                Some("auto") => -1.0,
                _ => number(field, value, 60.0).map_err(|_| {
                    format!("{field}: {}", tr!("\"auto\" or a number 0–60 expected"))
                })?,
            }
        }
        "tabs" => sh.tabs = choice(field, value, TABS)?,
        _ => {
            let best = SHAPE_FIELDS
                .iter()
                .map(|(n, _)| (edit_distance(field, n), *n))
                .min();
            let hint = match best {
                Some((d, n)) if d <= 2 => {
                    format!(" – {}", tr!("did you mean \"{name}\"?", name = n))
                }
                _ => String::new(),
            };
            return Err(format!(
                "{}{hint}",
                tr!("unknown shape field \"{field}\"", field = field)
            ));
        }
    }
    Ok(())
}

const BUTTONS: &[(&str, ButtonStyle)] = &[
    ("outline", ButtonStyle::Outline),
    ("filled", ButtonStyle::Filled),
    ("glow", ButtonStyle::Glow),
];
const KNOBS: &[(&str, KnobStyle)] = &[
    ("arc", KnobStyle::Arc),
    ("bar", KnobStyle::Bar),
    ("ring", KnobStyle::Ring),
    ("dome", KnobStyle::Dome),
];
const CAPS: &[(&str, CapStyle)] = &[
    ("classic", CapStyle::Classic),
    ("pill", CapStyle::Pill),
    ("round", CapStyle::Round),
    ("track", CapStyle::Track),
    ("grip", CapStyle::Grip),
];
const HEADERS: &[(&str, HeaderStyle)] = &[("line", HeaderStyle::Line), ("bar", HeaderStyle::Bar)];
const FRAMES: &[(&str, FrameStyle)] = &[("box", FrameStyle::Box), ("elbow", FrameStyle::Elbow)];
const GROUP_FRAMES: &[(&str, super::shapes::GroupFrame)] =
    &[("none", super::shapes::GroupFrame::None), ("elbow", super::shapes::GroupFrame::Elbow)];
const METERS: &[(&str, MeterStyle)] = &[
    ("bar", MeterStyle::Bar),
    ("led", MeterStyle::Led),
    ("led_framed", MeterStyle::LedFramed),
    ("led_round", MeterStyle::LedRound),
    ("gradient", MeterStyle::Gradient),
    ("line", MeterStyle::Line),
    ("blocks", MeterStyle::Blocks),
];
const MODES: &[(&str, super::shapes::MeterMode)] = &[("rms", super::shapes::MeterMode::Rms), ("peak", super::shapes::MeterMode::Peak)];
const PEAKS: &[(&str, MeterPeak)] = &[
    ("opacity", MeterPeak::Opacity),
    ("colors", MeterPeak::Colors),
];
const TABS: &[(&str, TabStyle)] = &[("list", TabStyle::List), ("blocks", TabStyle::Blocks)];
const FONTS: &[(&str, FontStyle)] = &[
    ("system", FontStyle::System),
    ("condensed", FontStyle::Condensed),
];

/// Wert eines Formfelds als TOML-Text (für EXPORT).
fn shape_value(sh: &Shapes, field: &str) -> String {
    fn name<T: PartialEq + Copy>(options: &[(&str, T)], v: T) -> String {
        format!(
            "\"{}\"",
            options
                .iter()
                .find(|(_, t)| *t == v)
                .map(|(n, _)| *n)
                .unwrap_or("")
        )
    }
    let num = |n: f32| {
        if n.fract() == 0.0 {
            format!("{n:.0}")
        } else {
            format!("{n}")
        }
    };
    match field {
        "radius_small" => num(sh.radius_small),
        "radius_mid" => num(sh.radius_mid),
        "radius_large" => num(sh.radius_large),
        "radius_dialog" => num(sh.radius_dialog),
        "border" => num(sh.border),
        "button" => name(BUTTONS, sh.button),
        "pill" => sh.pill.to_string(),
        "knob" => name(KNOBS, sh.knob),
        "fader_cap" => name(CAPS, sh.fader_cap),
        "meter_style" => name(METERS, sh.meter),
        "meter_peak" => name(PEAKS, sh.meter_peak),
        "meter_mode" => name(MODES, sh.meter_mode),
        "meter_peak_opacity" => num(sh.meter_peak_opacity),
        "meter_unlit_opacity" => num(sh.meter_unlit_opacity),
        "meter_width" => num(sh.meter_width),
        "strip_width" => num(sh.strip_width),
        "bus_width" => num(sh.bus_width),
        "hardware_spacing" => num(sh.hardware_spacing),
        "hardware_channel_spacing" => num(sh.hardware_channel_spacing),
        "virtual_spacing" => num(sh.virtual_spacing),
        "virtual_channel_spacing" => num(sh.virtual_channel_spacing),
        "bus_spacing" => num(sh.bus_spacing),
        "bus_a_spacing" => num(sh.bus_a_spacing),
        "bus_b_spacing" => num(sh.bus_b_spacing),
        "bus_ab_spacing" => num(sh.bus_ab_spacing),
        "strip_sections" => section_list(&sh.strip_sections, &super::shapes::STRIP_SECTIONS),
        "bus_sections" => section_list(&sh.bus_sections, &super::shapes::BUS_SECTIONS),
        "header" => name(HEADERS, sh.header),
        "frame" => name(FRAMES, sh.frame),
        "group_frame" => name(GROUP_FRAMES, sh.group_frame),
        "bus_frame_split" => sh.bus_frame_split.to_string(),
        "hardware_frame_left" => sh.hardware_frame_left.to_string(),
        "virtual_frame_left" => sh.virtual_frame_left.to_string(),
        "bus_frame_left" => sh.bus_frame_left.to_string(),
        "bus_b_frame_left" => sh.bus_b_frame_left.to_string(),
        "font" => name(FONTS, sh.font),
        "uppercase" => sh.uppercase.to_string(),
        "route_arrow" => sh.route_arrow.to_string(),
        "fader_readout" => sh.fader_readout.to_string(),
        "fader_scale" => sh.fader_scale.to_string(),
        "fader_well" => sh.fader_well.to_string(),
        "fader_well_width" => num(sh.fader_well_width),
        "fader_cap_width" => num(sh.fader_cap_width),
        "knob_size" => num(sh.knob_size),
        "fader_travel_inset" => {
            if sh.fader_travel_inset < 0.0 {
                "\"auto\"".into()
            } else {
                num(sh.fader_travel_inset)
            }
        }
        "tabs" => name(TABS, sh.tabs),
        _ => String::new(),
    }
}

/// `#RRGGBB` / `#RRGGBBAA` (Groß-/Kleinschreibung egal).
pub fn parse_color(s: &str) -> Option<Color> {
    let h = s.trim().strip_prefix('#')?;
    if !(h.len() == 6 || h.len() == 8) || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    let a = if h.len() == 8 {
        byte(6)? as f32 / 255.0
    } else {
        1.0
    };
    Some(Color::from_rgba8(byte(0)?, byte(2)?, byte(4)?, a))
}

/// Farbe als `#RRGGBB`, mit Deckkraft < 1 als `#RRGGBBAA`.
pub fn format_color(c: Color) -> String {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    if c.a >= 1.0 {
        format!("#{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b))
    } else {
        format!("#{:02X}{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b), b(c.a))
    }
}

/// Vollständige Theme-Datei: jede Rolle mit Beschreibung; Vorlage für
/// eigene Themes.
pub fn export(
    name: &str,
    base: &str,
    tokens: &Tokens,
    shapes: &Shapes,
    layers: [&Shapes; 2],
    images: &super::images::ThemeImages,
    buttons: &super::buttons::Buttons,
) -> String {
    let mut out = format!(
        "# JAMMeeter-Theme. Fehlende Rollen kommen aus `base`\n\
         # (dark-amber, dark-blue, graphite-green, light, high-contrast, starship-console, studio);\n\
         # Formen (Rahmen, Knöpfe, Schrift) unter [shape]; ohne ihn gelten die von `base`.\n\
         # Farben: \"#RRGGBB\" oder \"#RRGGBBAA\" (AA = Deckkraft).\n\n\
         name = {}\nbase = {}\n\n[colors]\n",
        toml::Value::from(name),
        toml::Value::from(base),
    );
    let width = Tokens::NAMES.iter().map(|n| n.len()).max().unwrap_or(0);
    for (role, doc) in Tokens::NAMES.iter().zip(Tokens::DOCS) {
        let value = format_color(tokens.get(role).unwrap_or(Color::BLACK));
        let pad = " ".repeat(width - role.len());
        if doc.is_empty() {
            out.push_str(&format!("{role}{pad} = \"{value}\"\n"));
        } else {
            out.push_str(&format!("{role}{pad} = \"{value}\"  # {}\n", doc.trim()));
        }
    }
    out.push_str("\n# Formen; ohne diesen Abschnitt gelten die von `base`. Größen und Anordnung\n# ändern sie nie.\n[shape]\n");
    let width = SHAPE_FIELDS.iter().map(|(n, _)| n.len()).max().unwrap_or(0);
    for (field, doc) in SHAPE_FIELDS {
        let value = shape_value(shapes, field);
        out.push_str(&format!(
            "{field}{} = {value}  # {doc}\n",
            " ".repeat(width - field.len())
        ));
    }
    // Ansichten: nur, was von [shape] abweicht (ultrakompakt: vom schmalen Standard).
    for (i, layer) in layers.iter().enumerate() {
        let reference = if i == 1 { super::shapes::ultra_layer(shapes) } else { *shapes };
        let what = if i == 0 { "kompakte Ansicht" } else { "ultrakompakte Ansicht (Standard: schmal)" };
        out.push_str(&format!("\n# {what}: Felder wie [shape], gelten nur dort.\n[shape.{}]\n", LAYERS[i]));
        for (field, _) in SHAPE_FIELDS {
            let (have, want) = (shape_value(layer, field), shape_value(&reference, field));
            if have != want {
                out.push_str(&format!("{field} = {have}\n"));
            }
        }
    }
    out.push_str(
        "\n# Grafiken (SVG, Pfad relativ zu dieser Datei); ersetzen die gezeichneten Teile.\n\
         # Ohne Eintrag gilt die Form aus [shape].\n[images]\n",
    );
    let width = super::images::IMAGE_FIELDS
        .iter()
        .map(|(n, _)| n.len())
        .max()
        .unwrap_or(0);
    for (field, doc) in super::images::IMAGE_FIELDS {
        let pad = " ".repeat(width - field.len());
        match images.get(field) {
            Some(img) => out.push_str(&format!(
                "{field}{pad} = {}  # {doc}\n",
                toml::Value::from(img.file.as_str())
            )),
            None => out.push_str(&format!("# {field}{pad} = \"{field}.svg\"  # {doc}\n")),
        }
    }
    out.push_str(&super::buttons::export(buttons));
    out
}

/// Freier Dateiname `<stem>.toml`, `<stem>-2.toml` … in `dir`.
pub fn free_path(dir: &Path, stem: &str) -> PathBuf {
    let mapped: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    // „Purple Night (eigen)“ → „purple-night-eigen“
    let stem = mapped
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let stem = if stem.is_empty() {
        "theme".to_string()
    } else {
        stem
    };
    (1..)
        .map(|n| {
            if n == 1 {
                dir.join(format!("{stem}.toml"))
            } else {
                dir.join(format!("{stem}-{n}.toml"))
            }
        })
        .find(|p| !p.exists())
        .expect("unendlich viele Namen")
}

fn line_of(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].matches('\n').count() + 1
}

/// Zeile von `key = …` (in `[section]`, oder vor der ersten Tabelle).
fn find_key_line(text: &str, section: Option<&str>, key: &str) -> Option<usize> {
    let mut current: Option<String> = None;
    for (i, line) in text.lines().enumerate() {
        let l = line.trim();
        if let Some(h) = l.strip_prefix('[') {
            current = Some(h.trim_end_matches(']').trim().to_string());
            continue;
        }
        let Some((k, _)) = l.split_once('=') else {
            continue;
        };
        let k = k.trim().trim_matches('"');
        if k == key && current.as_deref() == section {
            return Some(i + 1);
        }
    }
    None
}

/// „, meinten Sie …?“ für Tippfehler (Rolle mit kleinster Editierdistanz ≤ 2).
fn suggest(role: &str) -> String {
    let best = Tokens::NAMES
        .iter()
        .map(|n| (edit_distance(role, n), *n))
        .min();
    match best {
        Some((d, n)) if d <= 2 => format!(" – {}", tr!("did you mean \"{name}\"?", name = n)),
        _ => String::new(),
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::presets::{DARK_BLUE, LIGHT};
    use crate::theme::DARK_AMBER;
    use crate::theme::{FontStyle, FrameStyle};

    #[test]
    fn subset_on_top_of_base() {
        let p = parse("name = \"Studio\"\nbase = \"light\"\n[colors]\naccent = \"#FF6A00\"\nscrim = \"#00000080\"\n");
        assert_eq!(p.errors, Vec::<String>::new());
        assert_eq!(p.name.as_deref(), Some("Studio"));
        let t = p.tokens.unwrap();
        assert_eq!(t.accent, Color::from_rgb8(0xFF, 0x6A, 0x00));
        assert_eq!(t.scrim.a, 128.0 / 255.0);
        assert_eq!(t.strip_bg, LIGHT.strip_bg, "the rest comes from the base");
    }

    #[test]
    fn empty_file_is_dark_amber() {
        let p = parse("");
        assert!(p.errors.is_empty() && p.name.is_none());
        assert_eq!(p.tokens.unwrap(), DARK_AMBER);
    }

    #[test]
    fn typo_names_the_role_and_line_and_keeps_the_rest() {
        let p =
            parse("base = \"dark-blue\"\n\n[colors]\naccent = \"#112233\"\nacent = \"#445566\"\n");
        assert_eq!(p.errors.len(), 1, "{:?}", p.errors);
        assert!(
            p.errors[0].starts_with("Line 5: unknown role \"acent\""),
            "{}",
            p.errors[0]
        );
        assert!(
            p.errors[0].contains("did you mean \"accent\""),
            "{}",
            p.errors[0]
        );
        let t = p.tokens.unwrap();
        assert_eq!(t.accent, Color::from_rgb8(0x11, 0x22, 0x33));
        assert_eq!(t.rack_bg, DARK_BLUE.rack_bg);
    }

    #[test]
    fn bad_colors_bad_base_and_stray_keys() {
        let p = parse("base = \"purple\"\ncolour = 1\n[colors]\naccent = \"red\"\nok = \"#12345\"\nink = 7\nerror = \"#ABCDEFAA\"\n");
        let e = p.errors.join("\n");
        assert!(e.contains("Line 1: base \"purple\" unknown"), "{e}");
        assert!(e.contains("Line 2: unknown entry \"colour\""), "{e}");
        assert!(e.contains("Line 4: accent: color"), "{e}");
        assert!(e.contains("Line 5: ok: color"), "{e}");
        assert!(e.contains("Line 6: ink: color"), "{e}");
        assert_eq!(p.errors.len(), 5, "{e}");
        let t = p.tokens.unwrap();
        assert_eq!(t.accent, DARK_AMBER.accent, "invalid value keeps the base");
        assert_eq!(
            t.error,
            Color::from_rgba8(0xAB, 0xCD, 0xEF, 0xAA as f32 / 255.0)
        );
    }

    #[test]
    fn syntax_error_has_a_line_and_no_tokens() {
        let p = parse("name = \"x\"\n[colors]\naccent = \"#FFFFFF\n");
        assert!(p.tokens.is_none());
        assert!(p.errors[0].starts_with("Line 3: "), "{:?}", p.errors);
    }

    #[test]
    fn export_round_trips_every_builtin() {
        for b in BUILTIN {
            let text = export(
                b.name,
                "dark-amber",
                b.tokens,
                b.shapes,
                [b.shapes, &super::super::shapes::ultra_layer(b.shapes)],
                &crate::theme::images::ThemeImages::NONE,
                &crate::theme::buttons::Buttons::NONE,
            );
            let p = parse(&text);
            assert!(p.errors.is_empty(), "{}: {:?}", b.id, p.errors);
            assert_eq!(p.name.as_deref(), Some(b.name));
            assert_eq!(p.shapes, *b.shapes, "{}: shapes", b.id);
            assert_eq!(p.layers, [*b.shapes, super::super::shapes::ultra_layer(b.shapes)], "{}: layers", b.id);
            let t = p.tokens.unwrap();
            for role in Tokens::NAMES {
                let (x, y) = (t.get(role).unwrap(), b.tokens.get(role).unwrap());
                assert_eq!(format_color(x), format_color(y), "{}: {role}", b.id);
            }
        }
    }

    #[test]
    fn shapes_come_from_base_and_shape() {
        use crate::theme::presets::STARSHIP_SHAPES;
        let p = parse("base = \"starship-console\"\n[colors]\naccent = \"#00FF00\"\n");
        assert_eq!(p.shapes, STARSHIP_SHAPES, "base brings its shapes");
        let p = parse("base = \"light\"\n[shape]\nframe = \"Elbow\"\npill = true\nradius_small = 5\nborder = 1.5\nfont = \"condensed\"\n");
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(p.shapes.frame, FrameStyle::Elbow);
        assert!(p.shapes.pill);
        assert_eq!((p.shapes.radius_small, p.shapes.border), (5.0, 1.5));
        assert_eq!(p.shapes.font, FontStyle::Condensed);
        assert_eq!(p.shapes.knob, SHAPES_DEFAULT.knob, "the rest stays");
    }

    #[test]
    fn shape_errors_name_line_field_and_choices() {
        let p = parse("[shape]\nframe = \"round\"\nborder = 9\npil = true\nuppercase = \"yes\"\nradius_mid = \"3\"\n");
        let e = p.errors.join("\n");
        assert!(
            e.contains("Line 2: frame: allowed are \"box\", \"elbow\""),
            "{e}"
        );
        assert!(e.contains("Line 3: border: 9 is not within 0–4"), "{e}");
        assert!(
            e.contains("Line 4: unknown shape field \"pil\" – did you mean \"pill\"?"),
            "{e}"
        );
        assert!(e.contains("Line 5: uppercase: true or false"), "{e}");
        assert!(e.contains("Line 6: radius_mid: number expected"), "{e}");
        assert_eq!(p.errors.len(), 5, "{e}");
        assert_eq!(p.shapes, SHAPES_DEFAULT, "invalid values keep the base");
    }

    /// `[shape.compact]`/`[shape.ultra]` (BUG-040): Felder gelten nur in ihrer
    /// Ansicht; ultrakompakt ist ohne Angabe schmal; Fehler nennen den
    /// Unterabschnitt; EXPORT schreibt nur Abweichungen und liest sich zurück.
    #[test]
    fn density_layers_override_shape_fields() {
        let p = parse(
            "[shape]\nstrip_width = 150\nbus_ab_spacing = 0\n[shape.compact]\nstrip_width = 130\n[shape.ultra]\nbus_width = 70\nhardware_spacing = 2\nknob_size = 99\n",
        );
        assert_eq!(p.shapes.strip_width, 150.0);
        assert_eq!(p.shapes.bus_ab_spacing, 0.0);
        assert_eq!((p.layers[0].strip_width, p.layers[0].bus_ab_spacing), (130.0, 0.0));
        // Ultra: schmaler Standard für die Kanäle, eigener Wert für Busse.
        assert_eq!((p.layers[1].strip_width, p.layers[1].bus_width, p.layers[1].hardware_spacing), (84.0, 70.0, 2.0));
        assert_eq!(p.errors.len(), 1, "{:?}", p.errors);
        assert!(p.errors[0].contains("knob_size"), "{:?}", p.errors);
        assert!(p.errors[0].starts_with("Line 9"), "{:?}", p.errors);
        let text = export("x", "dark-amber", &DARK_AMBER, &p.shapes, [&p.layers[0], &p.layers[1]], &crate::theme::images::ThemeImages::NONE, &crate::theme::buttons::Buttons::NONE);
        let q = parse(&text);
        assert!(q.errors.is_empty(), "{:?}", q.errors);
        assert_eq!((q.shapes, q.layers), (p.shapes, p.layers));
        assert!(!text[text.find("[shape.ultra]").unwrap()..].lines().nth(1).unwrap().starts_with("strip_width"), "default ultra width is not written");
    }

    /// Reihenfolge der Sektionen (BUG-044): fehlende hinten, doppelte und
    /// unbekannte Namen sind Fehler, EXPORT schreibt die Liste zurück.
    #[test]
    fn section_order_parses_and_completes() {
        let p = parse("[shape]\nstrip_sections = [\"color\", \"header\"]\nbus_sections = [\"buttons\", \"fader\", \"header\", \"knobs\"]\n");
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(p.shapes.strip_sections, [4, 0, 1, 2, 3, 5]);
        assert_eq!(p.shapes.bus_sections, [3, 1, 0, 2]);
        assert_eq!(shape_value(&p.shapes, "strip_sections"), "[\"color\", \"header\", \"fader\", \"functions\", \"knobs\", \"apps\"]");
        let bad = parse("[shape]\nstrip_sections = [\"fader\", \"fader\"]\nbus_sections = [\"mixer\"]\n");
        assert_eq!(bad.errors.len(), 2, "{:?}", bad.errors);
        assert_eq!(bad.shapes.strip_sections, SHAPES_DEFAULT.strip_sections);
    }

    #[test]
    fn every_shape_field_is_exported() {
        let text = export(
            "x",
            "dark-amber",
            &DARK_AMBER,
            &SHAPES_DEFAULT,
            [&SHAPES_DEFAULT, &super::super::shapes::ultra_layer(&SHAPES_DEFAULT)],
            &crate::theme::images::ThemeImages::NONE,
            &crate::theme::buttons::Buttons::NONE,
        );
        for (field, _) in SHAPE_FIELDS {
            assert!(text.contains(&format!("\n{field} ")), "{field}");
            assert!(!shape_value(&SHAPES_DEFAULT, field).is_empty(), "{field}");
        }
    }

    /// Die mitgelieferten Grafiken laden, und ein mitgeliefertes Theme mit
    /// `[images]` findet sie nach dem Ablegen im Theme-Ordner.
    #[test]
    fn bundled_images_install_and_load() {
        let dir = std::env::temp_dir().join(format!("lm-bundled-images-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        install_bundled(&dir).unwrap();
        let themes = scan(&dir);
        let vintage = themes
            .iter()
            .find(|u| u.id == "user:vintage-console")
            .expect("installed");
        assert!(vintage.errors.is_empty(), "{:?}", vintage.errors);
        assert!(
            vintage.images.knob.is_some()
                && vintage.images.knob_back.is_some()
                && vintage.images.fader_cap.is_some()
        );
        assert!(vintage.images.knob_back_lit.is_some());
        let text = export(
            "x",
            "dark-amber",
            vintage.tokens.unwrap(),
            vintage.shapes,
            vintage.layers,
            vintage.images,
            vintage.buttons,
        );
        assert!(
            text.lines()
                .any(|l| l.starts_with("knob_back ")
                    && l.contains("\"vintage-console/knob-back.svg\"")),
            "{text}"
        );
        assert!(
            text.lines().any(|l| l.starts_with("knob_back_lit ")
                && l.contains("\"vintage-console/knob-back-lit.svg\"")),
            "{text}"
        );
        assert!(parse(&text).errors.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// `vintage-console-full.toml` nennt jede Option (Farbrolle, Formfeld,
    /// Grafik, Knopffeld), gesetzt oder auskommentiert, und hat dieselben
    /// Farben, Formen und Grafiken wie `vintage-console.toml`. Fehlt nach einer neuen Option hier
    /// eine Zeile, schlägt der Test fehl.
    #[test]
    fn full_vintage_example_lists_every_option_and_matches_the_short_one() {
        let full = BUNDLED
            .iter()
            .find(|(f, _)| *f == "vintage-console-full.toml")
            .unwrap()
            .1;
        let short = BUNDLED
            .iter()
            .find(|(f, _)| *f == "vintage-console.toml")
            .unwrap()
            .1;
        let (pf, ps) = (parse(full), parse(short));
        assert!(pf.errors.is_empty(), "{:?}", pf.errors);
        assert_eq!(pf.tokens, ps.tokens);
        assert_eq!(pf.shapes, ps.shapes);
        assert_eq!(pf.images, ps.images);
        // Die Knopfgruppen darf die lange Fassung zeigen (z. B. `align`).
        let mut section = String::new();
        let mut seen = std::collections::HashSet::new();
        for line in full.lines() {
            let l = line.trim_start_matches('#').trim();
            let l = l.split("  #").next().unwrap_or(l).trim();
            if let Some(name) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name.to_string();
                // `[buttons_….replace]` ist das Feld `replace` seiner Gruppe.
                seen.insert(section.clone());
            } else if let Some((key, _)) = l.split_once('=') {
                seen.insert(format!("{section}.{}", key.trim()));
            }
        }
        let mut wanted: Vec<String> = Tokens::NAMES
            .iter()
            .map(|r| format!("colors.{r}"))
            .collect();
        wanted.extend(SHAPE_FIELDS.iter().map(|(f, _)| format!("shape.{f}")));
        wanted.extend(
            super::super::images::IMAGE_FIELDS
                .iter()
                .map(|(f, _)| format!("images.{f}")),
        );
        for g in super::super::buttons::Group::ALL {
            wanted.extend(
                super::super::buttons::FIELDS
                    .iter()
                    .map(|(f, _)| format!("{}.{f}", g.section())),
            );
        }
        let missing: Vec<_> = wanted.iter().filter(|w| !seen.contains(*w)).collect();
        assert!(
            missing.is_empty(),
            "vintage-console-full.toml lacks {missing:?}"
        );
    }

    /// `fader_travel_inset`: "auto" oder 0–60 px, beim Export wieder so.
    #[test]
    fn fader_travel_inset_parses_auto_and_pixels() {
        let p = parse("[shape]\nfader_travel_inset = 6\n");
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(p.shapes.fader_travel_inset, 6.0);
        assert_eq!(shape_value(&p.shapes, "fader_travel_inset"), "6");
        let a = parse("[shape]\nfader_travel_inset = \"auto\"\n");
        assert!(a.errors.is_empty() && a.shapes.fader_travel_inset < 0.0);
        assert_eq!(shape_value(&a.shapes, "fader_travel_inset"), "\"auto\"");
        assert!(parse("").shapes.fader_travel_inset < 0.0);
        assert!(!parse("[shape]\nfader_travel_inset = 99\n")
            .errors
            .is_empty());
        assert!(!parse("[shape]\nfader_travel_inset = \"x\"\n")
            .errors
            .is_empty());
    }

    /// `knob_size` gilt zwischen 20 und 48 px und wird wieder exportiert.
    #[test]
    fn knob_size_parses_within_its_range() {
        let p = parse("[shape]\nknob_size = 40\n");
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(p.shapes.knob_size, 40.0);
        assert_eq!(shape_value(&p.shapes, "knob_size"), "40");
        assert_eq!(parse("").shapes.knob_size, 28.0);
        assert!(!parse("[shape]\nknob_size = 60\n").errors.is_empty());
    }

    /// Die plastischen Stile lassen sich in jedem Theme wählen und werden
    /// beim Export wieder so geschrieben.
    #[test]
    fn raised_styles_parse_and_export() {
        let p = parse("base = \"dark-amber\"\n[shape]\nbutton = \"glow\"\nknob = \"dome\"\nfader_cap = \"grip\"\nfader_well = true\n");
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(p.shapes.button, crate::theme::ButtonStyle::Glow);
        assert_eq!(p.shapes.knob, crate::theme::KnobStyle::Dome);
        assert_eq!(p.shapes.fader_cap, crate::theme::CapStyle::Grip);
        assert!(p.shapes.fader_well && shape_value(&p.shapes, "fader_well") == "true");
        let w = parse("[shape]\nfader_well_width = 30\nfader_cap_width = 0\n");
        assert!(w.errors.is_empty(), "{:?}", w.errors);
        assert_eq!(
            (w.shapes.fader_well_width, w.shapes.fader_cap_width),
            (30.0, 0.0)
        );
        assert_eq!(shape_value(&w.shapes, "fader_well_width"), "30");
        let bad = parse("[shape]\nfader_well_width = 5\nfader_cap_width = 61\n");
        assert_eq!(bad.errors.len(), 2, "{:?}", bad.errors);
        for (field, want) in [("button", "glow"), ("knob", "dome"), ("fader_cap", "grip")] {
            assert_eq!(
                shape_value(&p.shapes, field).trim_matches('"'),
                want,
                "{field}"
            );
        }
    }

    /// Das Beispiel im Handbuch muss fehlerfrei bleiben, wenn sich Rollen
    /// oder Formfelder ändern.
    #[test]
    fn manual_example_theme_parses_cleanly() {
        let p = parse(include_str!(
            "../../../../Manual/themes/voicemeeter-style.toml"
        ));
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(p.name.as_deref(), Some("Voicemeeter Style"));
        assert_eq!(p.shapes.button, crate::theme::ButtonStyle::Outline);
        assert_eq!(p.shapes.meter, MeterStyle::LedFramed);
        assert_eq!(p.shapes.fader_cap, crate::theme::CapStyle::Round);
        assert_eq!(p.shapes.knob, crate::theme::KnobStyle::Ring);
        assert!(p.shapes.route_arrow);
        assert!(!p.shapes.fader_readout);
        assert!(!p.shapes.fader_scale);
        assert_eq!(
            p.tokens.unwrap().control,
            Color::from_rgb8(0x72, 0xC7, 0x9B)
        );
    }

    /// Die Starship-Kopie im Handbuch gibt das eingebaute Theme exakt wieder.
    #[test]
    fn manual_starship_copy_matches_the_builtin() {
        let p = parse(include_str!(
            "../../../../Manual/themes/starship-console.toml"
        ));
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        let b = crate::theme::presets::BUILTIN
            .iter()
            .find(|b| b.id == "starship-console")
            .unwrap();
        assert_eq!(p.shapes, *b.shapes);
        let t = p.tokens.unwrap();
        for role in Tokens::NAMES {
            let (x, y) = (t.get(role).unwrap(), b.tokens.get(role).unwrap());
            assert_eq!(format_color(x), format_color(y), "{role}");
        }
    }

    #[test]
    fn meter_peak_mode_and_opacities() {
        let p = parse("[shape]\nmeter_peak = \"colors\"\nmeter_peak_opacity = 0.7\nmeter_unlit_opacity = 0\n[colors]\nmeter_bg = \"#FFFFFF\"\nmeter_peak_low = \"#80C080\"\n");
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(p.shapes.meter_peak, MeterPeak::Colors);
        assert_eq!(
            (p.shapes.meter_peak_opacity, p.shapes.meter_unlit_opacity),
            (0.7, 0.0)
        );
        let t = p.tokens.unwrap();
        assert_eq!(t.meter_bg, Color::WHITE);
        assert_eq!(format_color(t.meter_peak_low), "#80C080");
        assert!(!parse("[shape]\nmeter_peak = \"pastel\"\n")
            .errors
            .is_empty());
        assert!(!parse("[shape]\nmeter_peak_opacity = 0\n").errors.is_empty());
    }

    /// Schrift aktiver Knöpfe folgt einer geänderten Grundfarbe, eigene
    /// Werte gelten.
    #[test]
    fn active_text_roles_follow_their_colors() {
        let t = parse("base = \"dark-amber\"\n[colors]\ncontrol = \"#FF0000\"\ntext_on_color = \"#000000\"\naccent_text = \"#00FF00\"\n").tokens.unwrap();
        assert_eq!(format_color(t.control_text), "#FF0000");
        assert_eq!(format_color(t.mute_text), "#000000");
        assert_eq!(format_color(t.solo_text), "#000000");
        assert_eq!(format_color(t.accent_text), "#00FF00");
        let t = parse("base = \"dark-amber\"\n[colors]\ntext_1 = \"#FFFFFF\"\n")
            .tokens
            .unwrap();
        assert_eq!(t.control_text, crate::theme::DARK_AMBER.control_text);
    }

    /// Ein Theme, das Grund oder Zonenfarben ändert, aber die neuen Rollen
    /// nicht setzt, leitet sie davon ab statt sie von `base` zu erben.
    #[test]
    fn meter_roles_follow_panel_deep_and_zone_colors() {
        let t = parse(
            "base = \"dark-amber\"\n[colors]\npanel_deep = \"#202020\"\nmeter_low = \"#00FF00\"\n",
        )
        .tokens
        .unwrap();
        assert_eq!(format_color(t.meter_bg), "#202020");
        assert_eq!(format_color(t.meter_peak_low), "#156E15"); // 35 % von #00FF00 auf #202020
                                                               // Ohne Änderung an Grund oder Zonen: wie base.
        let t = parse("base = \"dark-amber\"\n[colors]\ntext_1 = \"#FFFFFF\"\n")
            .tokens
            .unwrap();
        assert_eq!(t.meter_bg, crate::theme::DARK_AMBER.meter_bg);
        assert_eq!(t.meter_peak_low, crate::theme::DARK_AMBER.meter_peak_low);
        // Gesetzt gilt der eigene Wert.
        let t = parse("[colors]\npanel_deep = \"#202020\"\nmeter_bg = \"#FFFFFF\"\n")
            .tokens
            .unwrap();
        assert_eq!(t.meter_bg, Color::WHITE);
    }

    #[test]
    fn meter_style_widths_and_the_old_segmented_field() {
        let p = parse("[shape]\nmeter_style = \"gradient\"\nmeter_width = 14\nstrip_width = 150\nbus_width = 100\n");
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        assert_eq!(p.shapes.meter, MeterStyle::Gradient);
        assert_eq!(
            (
                p.shapes.meter_width,
                p.shapes.strip_width,
                p.shapes.bus_width
            ),
            (14.0, 150.0, 100.0)
        );
        // Altes Feld bleibt lesbar: false = Balken, true = LED-Kette.
        assert_eq!(
            parse("[shape]\nmeter_segmented = false\n").shapes.meter,
            MeterStyle::Bar
        );
        assert_eq!(
            parse("[shape]\nmeter_segmented = true\n").shapes.meter,
            MeterStyle::Led
        );
        // Grenzen: Wert bleibt der von base, Meldung nennt den Bereich.
        let p = parse("[shape]\nstrip_width = 50\nmeter_width = 40\n");
        let e = p.errors.join("\n");
        assert!(e.contains("strip_width: 50 is not within 60–200"), "{e}");
        assert!(e.contains("meter_width: 40 is not within 6–30"), "{e}");
        assert_eq!((p.shapes.strip_width, p.shapes.meter_width), (120.0, 10.0));
    }

    #[test]
    fn colors_parse_and_format() {
        assert_eq!(
            parse_color("#ff6a00"),
            Some(Color::from_rgb8(0xFF, 0x6A, 0x00))
        );
        assert_eq!(parse_color(" #FF6A0080 ").unwrap().a, 128.0 / 255.0);
        for bad in ["FF6A00", "#FF6A0", "#GG6A00", "#FF6A00808", ""] {
            assert_eq!(parse_color(bad), None, "{bad}");
        }
        assert_eq!(format_color(Color::from_rgb8(1, 2, 255)), "#0102FF");
        assert_eq!(format_color(Color::from_rgba8(1, 2, 3, 0.5)), "#01020380");
    }

    #[test]
    fn bundled_themes_are_installed_once_and_never_overwrite() {
        let dir = std::env::temp_dir().join(format!("lm-theme-bundled-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let themes = dir.join("themes");
        // Erster Start: Ordner fehlt, alle werden abgelegt und sind lesbar.
        let all: Vec<&str> = BUNDLED
            .iter()
            .map(|(f, _)| *f)
            .chain(BUNDLED_FILES.iter().map(|(f, _)| *f))
            .collect();
        assert_eq!(install_bundled(&themes).unwrap(), all);
        let found = scan(&themes);
        assert_eq!(
            found.iter().map(|u| u.id.as_str()).collect::<Vec<_>>(),
            [
                "user:arctic-light",
                "user:led-light",
                "user:led",
                "user:led2",
                "user:led3",
                "user:midnight-studio",
                "user:neon-night",
                "user:starship-console",
                "user:tube-amp",
                "user:vintage-console-full",
                "user:vintage-console",
                "user:voicemeeter-style"
            ]
        );
        assert!(
            found
                .iter()
                .all(|u| u.tokens.is_some() && u.errors.is_empty()),
            "bundled themes parse cleanly"
        );
        // Binärdateien kommen Byte für Byte an; alle LED-Themes finden ihre Schrift.
        for (id, folder) in [
            ("user:led", "led"),
            ("user:led2", "led2"),
            ("user:led3", "led3"),
            ("user:led-light", "led-light"),
        ] {
            let font_path = themes.join(folder).join("UbuntuSans-Bold.ttf");

            assert_eq!(
                std::fs::read(&font_path).unwrap(),
                BUNDLED_FILES
                    .iter()
                    .find(|(f, _)| *f == format!("{folder}/UbuntuSans-Bold.ttf"))
                    .unwrap()
                    .1,
                "{id}: font binary matches bundled file"
            );

            let theme = found.iter().find(|u| u.id == id).unwrap();

            assert_eq!(theme.buttons.fonts, vec![font_path], "{id}: font path");

            assert!(
                theme.images.knob.is_some() && theme.images.fader_cap.is_some(),
                "{id}: knob and fader images are available"
            );
        }
        // Zweiter Start: nichts zu tun.
        assert!(install_bundled(&themes).unwrap().is_empty());
        // Gelöscht bleibt gelöscht, bearbeitet bleibt bearbeitet.
        std::fs::remove_file(themes.join("starship-console.toml")).unwrap();
        std::fs::write(themes.join("voicemeeter-style.toml"), "name = \"Mine\"").unwrap();
        assert!(install_bundled(&themes).unwrap().is_empty());
        assert!(!themes.join("starship-console.toml").exists());
        assert_eq!(
            std::fs::read_to_string(themes.join("voicemeeter-style.toml")).unwrap(),
            "name = \"Mine\""
        );
        // Update: Merkliste mit den ersten beiden, später dazugekommene werden abgelegt.
        std::fs::remove_file(themes.join("tube-amp.toml")).unwrap();
        std::fs::write(themes.join(BUNDLED_RECORD), "voicemeeter-style.toml\nstarship-console.toml\nmidnight-studio.toml\narctic-light.toml\nneon-night.toml\nvintage-console.toml\nvintage-console/knob-back.svg\nvintage-console/knob.svg\nvintage-console/fader-cap.svg\n").unwrap();
        assert_eq!(install_bundled(&themes).unwrap(), ["tube-amp.toml"]);
        assert!(install_bundled(&themes).unwrap().is_empty());
        // Ältere Installation ohne Merkliste, eigene Datei gleichen Namens: bleibt.
        std::fs::remove_file(themes.join(BUNDLED_RECORD)).unwrap();
        assert_eq!(install_bundled(&themes).unwrap(), ["starship-console.toml"]);
        assert_eq!(
            std::fs::read_to_string(themes.join("voicemeeter-style.toml")).unwrap(),
            "name = \"Mine\""
        );
        // Unverändert abgelegte, inzwischen veraltete Fassung: wird ersetzt;
        // bearbeitete nicht.
        let old = "name = \"Old Tube\"";
        std::fs::write(themes.join("tube-amp.toml"), old).unwrap();
        let rec = std::fs::read_to_string(themes.join(BUNDLED_RECORD)).unwrap();
        let rec: String = rec
            .lines()
            .map(|l| {
                if l.starts_with("tube-amp.toml") {
                    format!("tube-amp.toml\t{:016x}\n", fnv(old.as_bytes()))
                } else {
                    format!("{l}\n")
                }
            })
            .collect();
        std::fs::write(themes.join(BUNDLED_RECORD), rec).unwrap();
        assert_eq!(install_bundled(&themes).unwrap(), ["tube-amp.toml"]);
        assert_ne!(
            std::fs::read_to_string(themes.join("tube-amp.toml")).unwrap(),
            old
        );
        // Wiederherstellen: gelöschte kommen zurück, bearbeitete bleiben.
        std::fs::remove_file(themes.join("neon-night.toml")).unwrap();
        std::fs::remove_dir_all(themes.join("vintage-console")).unwrap();
        assert!(install_bundled(&themes).unwrap().is_empty());
        let back = restore_bundled(&themes).unwrap();
        assert!(
            back.contains(&"neon-night.toml") && back.contains(&"vintage-console/knob.svg"),
            "{back:?}"
        );
        assert_eq!(
            std::fs::read_to_string(themes.join("voicemeeter-style.toml")).unwrap(),
            "name = \"Mine\""
        );
        assert!(restore_bundled(&themes).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn scan_reads_sorted_files_and_free_path_counts_up() {
        let dir = std::env::temp_dir().join(format!("lm-theme-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("b.toml"), "name = \"Bee\"").unwrap();
        std::fs::write(dir.join("a.toml"), "[colors").unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let found = scan(&dir);
        assert_eq!(
            found.iter().map(|u| u.id.as_str()).collect::<Vec<_>>(),
            ["user:a", "user:b"]
        );
        assert!(found[0].tokens.is_none() && !found[0].errors.is_empty());
        assert_eq!(found[1].name, "Bee");
        assert_eq!(free_path(&dir, "B"), dir.join("b-2.toml"));
        assert_eq!(free_path(&dir, "Mein Studio"), dir.join("mein-studio.toml"));
        assert_eq!(
            free_path(&dir, "Purple Night (eigen)"),
            dir.join("purple-night-eigen.toml")
        );
        assert_eq!(free_path(&dir, "(—)"), dir.join("theme.toml"));
        assert!(scan(&dir.join("missing")).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
