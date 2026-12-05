//! Seiten „About“ und „Lizenzen“ des Einstellungsdialogs.
//!
//! Die Lizenzliste der Rust-Pakete (`assets/licenses/crates.tsv`) und alle
//! Lizenztexte (`THIRD-PARTY-LICENSES.txt`) erzeugt `scripts/licenses.py`
//! (`make licenses`); beide sind ins Programm eingebettet, damit die Seite auch
//! ohne installierte Dokumentation vollständig ist. „Öffnen“ schreibt den Text
//! nach `~/.cache/jammeeter/` und öffnet ihn mit `xdg-open`.

use std::path::PathBuf;

use iced::widget::{button, column, container, row, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding, Theme};

use crate::theme::{label, t, text};

/// Projektseite (packaging/PKGBUILD).
pub const PROJECT_URL: &str = "https://github.com/Blacki73/JamMeeter";
/// Das Projekt, aus dem JAMMeeter hervorgegangen ist (GPL-3.0).
pub const ORIGINAL_URL: &str = "https://github.com/dslapelis/linuxmeeter";

/// Hinweis auf Herkunft und Änderungen (GPL-3.0 Abschnitt 5a).
/// Hinweis auf die KI-gestützte Entwicklung (README, Kasten „Vibecoded“).
macro_rules! ai_note {
    () => {
        "Mit KI entwickelt: JAMMeeter entsteht größtenteils im Dialog mit einer KI (Claude Code \
         von Anthropic), schon LinuxMeeter wurde KI-gestützt geschrieben. Der Code wird durch \
         automatische Tests und Ausprobieren geprüft, aber nicht Zeile für Zeile von Fachleuten \
         durchgesehen. Beim ersten Ausprobieren Kopfhörer und Lautsprecher leise stellen."
    };
}

macro_rules! origin_note {
    () => {
        "JAMMeeter basiert auf LinuxMeeter von Daniel Slapelis \
         (https://github.com/dslapelis/linuxmeeter), ebenfalls GPL-3.0; seit 2026 verändert und \
         weiterentwickelt. Teile der Engine und des Protokolls stammen noch von dort."
    };
}

const CRATES_TSV: &str = include_str!("../../assets/licenses/crates.tsv");
const THIRD_PARTY: &str = include_str!("../../assets/licenses/THIRD-PARTY-LICENSES.txt");
const GPL: &str = include_str!("../../../../LICENSE");
const FONT_OFL: &str = include_str!("../../assets/fonts/Antonio-OFL.txt");

/// Ein Dokument, das „Öffnen“ zeigen kann.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doc {
    /// JAMMeeters eigene Lizenz (GPL-3.0-or-later).
    Gpl,
    /// Alle Lizenztexte der Drittanbieter-Bibliotheken.
    ThirdParty,
    /// Lizenz der mitgelieferten Schrift Antonio (SIL OFL 1.1).
    Font,
}

impl Doc {
    fn file_name(self) -> &'static str {
        match self {
            Doc::Gpl => "LICENSE-GPL-3.0.txt",
            Doc::ThirdParty => "THIRD-PARTY-LICENSES.txt",
            Doc::Font => "Antonio-OFL.txt",
        }
    }

    fn content(self) -> &'static str {
        match self {
            Doc::Gpl => GPL,
            Doc::ThirdParty => THIRD_PARTY,
            Doc::Font => FONT_OFL,
        }
    }
}

#[derive(Debug, Clone)]
pub enum AboutMsg {
    Open(Doc),
}

/// Ein Rust-Paket aus `crates.tsv`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrateLicense {
    pub name: &'static str,
    pub version: &'static str,
    pub license: &'static str,
    pub url: &'static str,
}

/// Alle eingebauten Rust-Pakete, nach Namen sortiert.
pub fn crates() -> Vec<CrateLicense> {
    CRATES_TSV
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| {
            let mut f = l.split('\t');
            Some(CrateLicense { name: f.next()?, version: f.next()?, license: f.next()?, url: f.next()? })
        })
        .collect()
}

/// Schreibt `doc` nach `~/.cache/jammeeter/` und öffnet die Datei.
/// Liefert den Pfad (für die Rückmeldung) oder den Fehler.
pub fn open(doc: Doc) -> Result<PathBuf, String> {
    let dir = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .ok_or("kein Cache-Ordner (HOME fehlt)")?
        .join("jammeeter");
    let path = dir.join(doc.file_name());
    std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(&path, doc.content()))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    std::process::Command::new("xdg-open")
        .arg(&path)
        .spawn()
        .map_err(|e| format!("xdg-open: {e} (Datei liegt unter {})", path.display()))?;
    Ok(path)
}

/// Seite „About“.
pub fn about_view() -> Element<'static, AboutMsg> {
    let version = env!("CARGO_PKG_VERSION");
    let crate_count = crates().len();
    column![
        label("ABOUT").size(12),
        text("JAMMeeter").size(20),
        text(format!("Version {version}")).size(12).color(t().panel_text_2),
        text(
            "Virtueller Audio-Mixer für Linux im Stil von VoiceMeeter: Eingangskanäle mit \
             Gate, Compressor und EQ, Routing auf Hardware- und virtuelle Ausgänge, eigene \
             LV2-Effekte pro Kanal und Netzwerk-Audio (VBAN). Läuft als ein PipeWire-Knoten."
        )
        .size(12),
        Space::new().height(4),
        info_row("Projekt", PROJECT_URL.to_string()),
        info_row("Basiert auf", format!("LinuxMeeter von Daniel Slapelis – {ORIGINAL_URL}")),
        info_row("Lizenz", "GNU General Public License v3.0 oder später".to_string()),
        info_row("Audio", "PipeWire ≥ 1.0 mit WirePlumber".to_string()),
        info_row("Oberfläche", "iced (Rust)".to_string()),
        info_row("Bibliotheken", format!("{crate_count} Rust-Pakete, lilv für LV2 – siehe Lizenzen")),
        Space::new().height(4),
        text(concat!(
            "JAMMeeter ist freie Software: Sie dürfen es unter den Bedingungen der GNU GPL \
             (Version 3 oder später) weitergeben und ändern. Es wird ohne jede Gewährleistung \
             bereitgestellt; Einzelheiten im Lizenztext.\n\n",
            origin_note!(),
            "\n\n",
            ai_note!()
        ))
        .size(11)
        .color(t().panel_text_2),
        row![action("GPL ÖFFNEN", Doc::Gpl)].spacing(6),
    ]
    .spacing(8)
    .into()
}

/// Seite „Lizenzen“: eigene Lizenz, Schrift, C-Bibliotheken, Rust-Pakete.
pub fn licenses_view(note: Option<String>) -> Element<'static, AboutMsg> {
    let crates = crates();
    let mut list = column![].spacing(2);
    for c in &crates {
        list = list.push(
            row![
                text(c.name).size(11).width(Length::FillPortion(4)),
                text(c.version).size(11).color(t().panel_text_2).width(Length::FillPortion(2)),
                text(c.license).size(11).color(t().panel_text_2).width(Length::FillPortion(4)),
            ]
            .spacing(8),
        );
    }

    let mut page = column![
        label("LIZENZEN").size(12),
        section(
            "JAMMeeter",
            concat!("GNU General Public License v3.0 oder später (GPL-3.0-or-later). ", origin_note!()),
            Some(Doc::Gpl),
        ),
        section(
            "Schrift Antonio",
            "Mitgeliefert für die schmale Schrift einiger Themes. SIL Open Font License 1.1, \
             Copyright 2013 The Antonio Project Authors.",
            Some(Doc::Font),
        ),
        section(
            "lilv, serd, sord, sratom, zix",
            "LV2-Host für eigene Plugins (ISC-Lizenz, Copyright David Robillard u. a.). Im AppImage \
             mitgeliefert, sonst vom System.",
            Some(Doc::ThirdParty),
        ),
        section(
            "PipeWire, WirePlumber, Grafik- und Fensterbibliotheken",
            "Vom System, nie mitgeliefert (PipeWire: MIT).",
            None,
        ),
        row![
            label("RUST-PAKETE").size(12),
            text(format!("{} eingebaut", crates.len())).size(11).color(t().panel_text_2),
            Space::new().width(Length::Fill),
            action("ALLE LIZENZTEXTE ÖFFNEN", Doc::ThirdParty),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        text(
            "Alle Pakete stehen unter freien Lizenzen, die mit der GPL v3 vereinbar sind. \
             Die vollständigen Texte samt Rechteinhabern stehen in THIRD-PARTY-LICENSES.txt \
             (auch unter /usr/share/doc/jammeeter/)."
        )
        .size(11)
        .color(t().panel_text_2),
    ]
    .spacing(10);
    if let Some(note) = note {
        page = page.push(text(note).size(11).color(t().accent));
    }
    page.push(
        container(list)
            .padding(8)
            .width(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(Background::Color(t().panel_surface)),
                border: Border {
                    color: t().panel_border,
                    width: crate::theme::s().border,
                    radius: crate::theme::s().radius_mid.into(),
                },
                ..container::Style::default()
            }),
    )
    .into()
}

fn info_row(key: &'static str, value: String) -> Element<'static, AboutMsg> {
    row![
        text(key).size(12).color(t().panel_text_2).width(Length::Fixed(110.0)),
        text(value).size(12),
    ]
    .spacing(8)
    .into()
}

fn section(title: &'static str, body: &'static str, doc: Option<Doc>) -> Element<'static, AboutMsg> {
    let mut head = row![text(title).size(12), Space::new().width(Length::Fill)].align_y(Alignment::Center);
    if let Some(doc) = doc {
        head = head.push(action("ÖFFNEN", doc));
    }
    column![head, text(body).size(11).color(t().panel_text_2)].spacing(3).into()
}

fn action(caption: &'static str, doc: Doc) -> Element<'static, AboutMsg> {
    button(label(caption).size(10))
        .padding(Padding::from([3, 8]))
        .style(crate::theme::style::filled(|_t: &Theme, status| button::Style {
            background: Some(Background::Color(if matches!(status, button::Status::Hovered) {
                t().panel_hover
            } else {
                t().panel_surface
            })),
            text_color: t().panel_text_1,
            border: Border {
                color: t().panel_border,
                width: crate::theme::s().border,
                radius: crate::theme::s().radius_small.into(),
            },
            ..button::Style::default()
        }))
        .on_press(AboutMsg::Open(doc))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die eingebettete Liste muss zu Cargo.lock passen: Jede Zeile nennt ein
    /// Paket in genau dieser Version. Schlägt fehl, wenn Abhängigkeiten
    /// geändert wurden, ohne `make licenses` laufen zu lassen.
    #[test]
    fn crate_list_matches_cargo_lock() {
        let lock = include_str!("../../../../Cargo.lock");
        let mut locked = std::collections::HashSet::new();
        let mut name = "";
        for line in lock.lines() {
            if let Some(n) = line.strip_prefix("name = \"") {
                name = n.trim_end_matches('"');
            } else if let Some(v) = line.strip_prefix("version = \"") {
                locked.insert((name, v.trim_end_matches('"')));
            }
        }
        let list = crates();
        assert!(list.len() > 100, "nur {} Pakete", list.len());
        for c in &list {
            assert!(locked.contains(&(c.name, c.version)), "{} {} fehlt in Cargo.lock – make licenses", c.name, c.version);
            assert!(!c.license.is_empty() && !c.url.is_empty(), "{}", c.name);
        }
    }

    /// Die Seite sagt „mit der GPL v3 vereinbar“: Jede Lizenzangabe besteht
    /// nur aus solchen Lizenzen. GPL-2.0-only (nicht vereinbar) ist nur als
    /// Alternative (`OR`) erlaubt. Ein neues Paket mit anderer Lizenz lässt
    /// diesen Test fehlschlagen und muss geprüft werden.
    #[test]
    fn every_crate_license_is_gpl3_compatible() {
        const OK: &[&str] = &[
            "MIT", "Apache-2.0", "LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib",
            "Unlicense", "CC0-1.0", "Unicode-3.0", "BSL-1.0",
        ];
        for c in crates() {
            let ids: Vec<&str> = c
                .license
                .split(|ch: char| ch.is_whitespace() || "()/".contains(ch))
                .filter(|w| !w.is_empty() && !matches!(*w, "OR" | "AND" | "WITH"))
                .collect();
            for id in &ids {
                let alternative = *id == "GPL-2.0-only" && c.license.contains(" OR ");
                assert!(OK.contains(id) || alternative, "{} {}: {}", c.name, c.version, c.license);
            }
        }
    }

    /// Jedes Paket der Liste hat einen Lizenztext oder steht in Teil 2.
    #[test]
    fn every_crate_appears_in_the_license_texts() {
        for c in crates() {
            assert!(THIRD_PARTY.contains(&format!("{} {}", c.name, c.version)), "{} {}", c.name, c.version);
        }
        assert!(GPL.contains("GNU GENERAL PUBLIC LICENSE") && GPL.contains("Version 3"));
        assert!(FONT_OFL.contains("SIL OPEN FONT LICENSE"));
    }
}
