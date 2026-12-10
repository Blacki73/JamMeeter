//! Grafiken eines eigenen Themes (`[images]`, Weg 2 der plastischen
//! Bedienelemente): SVG-Dateien relativ zur Theme-Datei, die einzelne Teile
//! der Bedienelemente ersetzen. Sie gelten unabhängig von `[shape]`:
//!
//! - `knob`: der Regler; wird nach dem Wert gedreht. Gezeichnet mit dem
//!   Zeiger nach oben (Mitte des Bereichs), im Quadrat, Drehpunkt = Mitte.
//! - `knob_back`: steht still unter `knob` (Skala, Schatten, Ring).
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
}

/// Die Grafiken eines Themes; eingebaute Themes haben keine.
#[derive(Debug, Clone, Default)]
pub struct ThemeImages {
    pub knob: Option<Image>,
    pub knob_back: Option<Image>,
    pub fader_cap: Option<Image>,
}

impl ThemeImages {
    pub const NONE: ThemeImages = ThemeImages { knob: None, knob_back: None, fader_cap: None };

    fn slot_mut(&mut self, field: &str) -> Option<&mut Option<Image>> {
        match field {
            "knob" => Some(&mut self.knob),
            "knob_back" => Some(&mut self.knob_back),
            "fader_cap" => Some(&mut self.fader_cap),
            _ => None,
        }
    }

    pub fn get(&self, field: &str) -> Option<&Image> {
        match field {
            "knob" => self.knob.as_ref(),
            "knob_back" => self.knob_back.as_ref(),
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
    Ok(Image { handle: Handle::from_memory(data), aspect, file: file.to_string() })
}

/// Lädt alle Einträge `(feld, datei)` aus `dir`; Fehler je Feld.
pub fn load_all(dir: &Path, entries: &[(String, String)]) -> (ThemeImages, Vec<(String, String)>) {
    let mut images = ThemeImages::default();
    let mut errors = Vec::new();
    for (field, file) in entries {
        let Some(slot) = images.slot_mut(field) else { continue };
        match load(dir, file) {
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
        assert!(check_field("fader_track").is_err() && check_field("knob").is_ok());
        std::fs::remove_dir_all(&dir).ok();
    }
}
