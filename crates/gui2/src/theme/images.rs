//! Grafiken eines eigenen Themes (`[images]`, Weg 2 der plastischen
//! Bedienelemente): SVG-Dateien relativ zur Theme-Datei, die einzelne Teile
//! der Bedienelemente ersetzen. Sie gelten unabhängig von `[shape]`:
//!
//! - `knob`: der Regler; wird nach dem Wert gedreht. Gezeichnet mit dem
//!   Zeiger nach oben (Mitte des Bereichs), im Quadrat, Drehpunkt = Mitte.
//! - `knob_back`: steht still unter `knob` (Skala, Schatten, Ring).
//! - `knob_back_lit`: die leuchtende Fassung von `knob_back` (gleiche Größe
//!   und Lage); gezeigt nur im Kreisausschnitt vom Anfang des Reglerwegs
//!   (bipolare Regler: von oben) bis zum Wert – ein LED-Kranz. Dazu wird
//!   die SVG mit einem `clipPath` umhüllt (`sector`), je Grad zwischengespeichert.
//! - `fader_cap`: die Fader-Kappe; so breit wie der Fader, Höhe nach dem
//!   Seitenverhältnis des SVG, ihre Mitte steht auf dem Wert.
//!
//! Die Dateien werden beim Einlesen des Themes geprüft (usvg); was nicht
//! lesbar ist, wird gemeldet und durch die gezeichnete Form ersetzt.

use std::path::Path;

use iced::widget::svg::Handle;
use lm_i18n::tr;

/// Die Felder von `[images]`: Name, Beschreibung (EXPORT, Fehlermeldungen).
pub const IMAGE_FIELDS: &[(&str, &str)] = &[
    ("knob", "Regler, nach dem Wert gedreht (SVG, Zeiger nach oben, quadratisch)"),
    ("knob_back", "steht still unter dem Regler (SVG, quadratisch: Skala, Schatten)"),
    ("knob_back_lit", "leuchtende Fassung von knob_back, gezeigt vom Anfang des Reglerwegs bis zum Wert (SVG, deckungsgleich)"),
    ("fader_cap", "Fader-Kappe, so breit wie der Fader, Mitte = Wert (SVG)"),
];

/// Eine geladene Grafik.
#[derive(Debug, Clone)]
pub struct Image {
    pub handle: Handle,
    /// Höhe / Breite des SVG.
    pub aspect: f32,
    /// Der Dateiname wie in der Theme-Datei (für EXPORT).
    pub file: String,
    /// Der SVG-Text (für `sector`).
    pub svg: std::sync::Arc<str>,
}

/// Die Grafiken eines Themes; eingebaute Themes haben keine.
#[derive(Debug, Clone, Default)]
pub struct ThemeImages {
    pub knob: Option<Image>,
    pub knob_back: Option<Image>,
    pub knob_back_lit: Option<Image>,
    pub fader_cap: Option<Image>,
}

impl ThemeImages {
    pub const NONE: ThemeImages = ThemeImages { knob: None, knob_back: None, knob_back_lit: None, fader_cap: None };

    fn slot_mut(&mut self, field: &str) -> Option<&mut Option<Image>> {
        match field {
            "knob" => Some(&mut self.knob),
            "knob_back" => Some(&mut self.knob_back),
            "knob_back_lit" => Some(&mut self.knob_back_lit),
            "fader_cap" => Some(&mut self.fader_cap),
            _ => None,
        }
    }

    pub fn get(&self, field: &str) -> Option<&Image> {
        match field {
            "knob" => self.knob.as_ref(),
            "knob_back" => self.knob_back.as_ref(),
            "knob_back_lit" => self.knob_back_lit.as_ref(),
            "fader_cap" => self.fader_cap.as_ref(),
            _ => None,
        }
    }
}

/// Prüft den Namen eines Feldes (beim Zerlegen der Datei, noch ohne Ordner).
pub fn check_field(field: &str) -> Result<(), String> {
    if IMAGE_FIELDS.iter().any(|(n, _)| *n == field) {
        Ok(())
    } else {
        let known: Vec<_> = IMAGE_FIELDS.iter().map(|(n, _)| *n).collect();
        Err(tr!("unknown image \"{key}\" (allowed: {known})", key = field, known = known.join(", ")))
    }
}

/// Lädt `file` (relativ zu `dir` oder absolut) als SVG.
pub fn load(dir: &Path, file: &str) -> Result<Image, String> {
    let path = dir.join(file);
    let data = std::fs::read(&path).map_err(|_| tr!("image \"{file}\" not found", file = file))?;
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default())
        .map_err(|e| tr!("image \"{file}\" is not a readable SVG: {error}", file = file, error = e))?;
    let size = tree.size();
    let aspect = if size.width() > 0.0 { size.height() / size.width() } else { 1.0 };
    let svg: std::sync::Arc<str> = String::from_utf8_lossy(&data).into();
    Ok(Image { handle: Handle::from_memory(data), aspect, file: file.to_string(), svg })
}

impl Image {
    /// Die Grafik nur im Kreisausschnitt von `from` bis `to` Grad (0 = oben,
    /// im Uhrzeigersinn, Mitte = Mitte der Grafik); `None` bei leerem
    /// Ausschnitt oder einer SVG ohne Maße. Je Theme und Gradpaar einmal
    /// erzeugt (gleicher Griff: iced rastert sie nur einmal).
    pub fn sector(&self, from: i32, to: i32) -> Option<Handle> {
        use std::collections::HashMap;
        use std::sync::Mutex;
        type Cache = (u64, HashMap<(String, i32, i32), Option<Handle>>);
        static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
        let (from, to) = if from <= to { (from, to) } else { (to, from) };
        if from == to {
            return None;
        }
        let generation = super::generation();
        let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        let (cached_gen, map) = guard.get_or_insert_with(|| (generation, HashMap::new()));
        if *cached_gen != generation || map.len() > 2000 {
            *cached_gen = generation;
            map.clear();
        }
        map.entry((self.file.clone(), from, to))
            .or_insert_with(|| clip_sector(&self.svg, from as f32, to as f32).map(|s| Handle::from_memory(s.into_bytes())))
            .clone()
    }
}

/// `svg` mit einem Kreisausschnitt (`from` → `to` Grad, 0 = oben, im
/// Uhrzeigersinn) als `clipPath` um den ganzen Inhalt.
pub fn clip_sector(svg: &str, from: f32, to: f32) -> Option<String> {
    let open = svg.find("<svg")?;
    let tag_end = open + svg[open..].find('>')?;
    if svg[..tag_end].ends_with('/') {
        return None; // leere SVG
    }
    let close = svg.rfind("</svg>")?;
    let (x, y, w, h) = view_box(&svg[open..=tag_end])?;
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    // Groß genug für die Ecken.
    let r = (w * w + h * h).sqrt();
    let at = |deg: f32| {
        let a = deg.to_radians();
        (cx + r * a.sin(), cy - r * a.cos())
    };
    let ((x0, y0), (x1, y1)) = (at(from), at(to));
    let large = if to - from > 180.0 { 1 } else { 0 };
    let d = format!("M{cx} {cy} L{x0} {y0} A{r} {r} 0 {large} 1 {x1} {y1} Z");
    Some(format!(
        "{}<defs><clipPath id=\"jam-lit-sector\"><path d=\"{d}\"/></clipPath></defs><g clip-path=\"url(#jam-lit-sector)\">{}</g></svg>",
        &svg[..=tag_end],
        &svg[tag_end + 1..close]
    ))
}

/// `viewBox` (x, y, Breite, Höhe) einer ganzen SVG, sonst `width`/`height`.
pub fn svg_view_box(svg: &str) -> Option<(f32, f32, f32, f32)> {
    let open = svg.find("<svg")?;
    let tag_end = open + svg[open..].find('>')?;
    view_box(&svg[open..=tag_end])
}

/// `viewBox` des `<svg>`-Tags, sonst `width`/`height` (ab 0, 0).
fn view_box(tag: &str) -> Option<(f32, f32, f32, f32)> {
    // `name="…"` oder `name='…'`, nicht als Teil eines längeren Namens.
    let attr = |name: &str| -> Option<&str> {
        ['"', '\''].into_iter().find_map(|q| {
            let pat = format!("{name}={q}");
            let at = tag.match_indices(&pat).map(|(i, _)| i).find(|&i| i == 0 || tag[..i].ends_with(char::is_whitespace))?;
            let i = at + pat.len();
            let j = i + tag[i..].find(q)?;
            Some(&tag[i..j])
        })
    };
    if let Some(v) = attr("viewBox") {
        let n: Vec<f32> = v.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).collect();
        if n.len() == 4 && n[2] > 0.0 && n[3] > 0.0 {
            return Some((n[0], n[1], n[2], n[3]));
        }
    }
    let num = |s: &str| s.trim().trim_end_matches("px").parse::<f32>().ok().filter(|v| *v > 0.0);
    Some((0.0, 0.0, num(attr("width")?)?, num(attr("height")?)?))
}

/// Lädt alle Einträge `(feld, datei)` aus `dir`; Fehler je Feld.
pub fn load_all(dir: &Path, entries: &[(String, String)]) -> (ThemeImages, Vec<(String, String)>) {
    let mut images = ThemeImages::default();
    let mut errors = Vec::new();
    for (field, file) in entries {
        let Some(slot) = images.slot_mut(field) else { continue };
        match load(dir, file) {
            Ok(img) if field == "knob_back_lit" && clip_sector(&img.svg, 0.0, 90.0).is_none() => {
                errors.push((field.clone(), tr!("image \"{file}\" needs a viewBox or width and height", file = file)))
            }
            Ok(img) => *slot = Some(img),
            Err(e) => errors.push((field.clone(), e)),
        }
    }
    (images, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><circle cx="50" cy="50" r="40"/></svg>"#;
    const TALL: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 80" width="60" height="80"><rect width="60" height="80"/></svg>"#;

    #[test]
    fn images_load_relative_to_the_theme_and_report_problems() {
        let dir = std::env::temp_dir().join(format!("lm-theme-images-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/knob.svg"), SQUARE).unwrap();
        std::fs::write(dir.join("cap.svg"), TALL).unwrap();
        std::fs::write(dir.join("broken.svg"), "<svg").unwrap();
        let entries: Vec<(String, String)> = [("knob", "sub/knob.svg"), ("fader_cap", "cap.svg"), ("knob_back", "broken.svg")]
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        let (images, errors) = load_all(&dir, &entries);
        assert!(images.knob.is_some());
        assert!((images.fader_cap.as_ref().unwrap().aspect - 80.0 / 60.0).abs() < 1e-4);
        assert!(images.knob_back.is_none());
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].0, "knob_back");
        assert!(errors[0].1.contains("broken.svg"), "{:?}", errors);
        assert!(load(&dir, "missing.svg").unwrap_err().contains("missing.svg"));
        assert!(check_field("fader_track").is_err() && check_field("knob").is_ok() && check_field("knob_back_lit").is_ok());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// viewBox in beiden Anführungszeichen; `width` nicht aus `stroke-width`.
    #[test]
    fn view_box_reads_both_quote_styles() {
        assert_eq!(svg_view_box("<svg viewBox='0 0 40 20'>"), Some((0.0, 0.0, 40.0, 20.0)));
        assert_eq!(svg_view_box(r#"<svg viewBox="1, 2, 3, 4">"#), Some((1.0, 2.0, 3.0, 4.0)));
        assert_eq!(svg_view_box("<svg stroke-width='9' width='30' height='10px'>"), Some((0.0, 0.0, 30.0, 10.0)));
        assert_eq!(svg_view_box("<svg stroke-width='9' height='10'>"), None);
    }

    /// Der Ausschnitt umhüllt den ganzen Inhalt; Mitte und Radius kommen aus
    /// der viewBox; über 180° wird der große Bogen gewählt.
    #[test]
    fn sector_clips_the_whole_content() {
        let out = clip_sector(SQUARE, -135.0, 0.0).unwrap();
        assert!(out.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100" height="100"><defs><clipPath"#), "{out}");
        assert!(out.contains(r#"<g clip-path="url(#jam-lit-sector)"><circle cx="50" cy="50" r="40"/></g></svg>"#), "{out}");
        assert!(out.contains("M50 50 L"), "{out}");
        assert!(out.contains(" 0 0 1 "), "135° is the small arc: {out}");
        assert!(clip_sector(SQUARE, -135.0, 135.0).unwrap().contains(" 0 1 1 "), "270° is the large arc");
        // Ohne viewBox: width/height.
        let plain = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40px" height="40"><rect width="40" height="40"/></svg>"#;
        assert!(clip_sector(plain, 0.0, 90.0).unwrap().contains("M20 20 L"));
        assert!(clip_sector(r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#, 0.0, 90.0).is_none());
        // Das Ergebnis ist eine lesbare SVG.
        assert!(resvg::usvg::Tree::from_str(&out, &resvg::usvg::Options::default()).is_ok());
    }
}
