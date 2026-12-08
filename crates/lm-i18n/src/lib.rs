//! Sprachen der Oberfläche (Englisch als Quelle und Rückfall, Deutsch, Französisch,
//! Spanisch, Italienisch, Dänisch).
//!
//! Im Code steht der englische Text: `tr!("No playback")`, mit Platzhaltern
//! `tr!("Bus {bus} does not exist.", bus = id)`. Die Übersetzungen stehen in
//! `locales/<sprache>.toml` (englischer Text → übersetzter Text) und sind
//! eingebettet. Die aktive Sprache ist ein globaler Wert wie das Theme: Die
//! Texte werden in Ansichtsfunktionen gebraucht, die keinen Zugriff auf den
//! App-Zustand haben, und die Engine (gleicher Prozess) formuliert ihre
//! Fehlermeldungen in derselben Sprache.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// Eine Sprache der Oberfläche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    De,
    Fr,
    Es,
    It,
    Da,
}

impl Lang {
    /// Alle Sprachen, in der Reihenfolge der Auswahl.
    pub const ALL: [Lang; 6] = [Lang::En, Lang::De, Lang::Fr, Lang::Es, Lang::It, Lang::Da];

    /// Kurzkennung (window.json, Umgebungsvariablen): "en", "de", "fr", "es", "it", "da".
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::De => "de",
            Lang::Fr => "fr",
            Lang::Es => "es",
            Lang::It => "it",
            Lang::Da => "da",
        }
    }

    /// Name in der Sprache selbst (für die Auswahl).
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::De => "Deutsch",
            Lang::Fr => "Français",
            Lang::Es => "Español",
            Lang::It => "Italiano",
            Lang::Da => "Dansk",
        }
    }

    /// Kennung → Sprache; unbekannt → `None`.
    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == code)
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Setzt die aktive Sprache.
pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// Die aktive Sprache.
pub fn current() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Lang::De,
        2 => Lang::Fr,
        3 => Lang::Es,
        4 => Lang::It,
        5 => Lang::Da,
        _ => Lang::En,
    }
}

/// Sprache des Systems: erste Angabe aus `LANGUAGE`, sonst `LC_ALL`,
/// `LC_MESSAGES`, `LANG` (wie gettext). Keine unterstützte → Englisch.
pub fn system() -> Lang {
    let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    from_locale_vars(
        get("LANGUAGE"),
        get("LC_ALL"),
        get("LC_MESSAGES"),
        get("LANG"),
    )
}

fn from_locale_vars(
    language: Option<String>,
    lc_all: Option<String>,
    lc_messages: Option<String>,
    lang: Option<String>,
) -> Lang {
    // LANGUAGE gilt nur, wenn die Locale nicht "C" ist (gettext-Regel).
    let locale = lc_all.or(lc_messages).or(lang);
    if locale.as_deref().is_some_and(|l| l == "C" || l == "POSIX") {
        return Lang::En;
    }
    let mut candidates: Vec<String> = language
        .map(|l| l.split(':').map(str::to_string).collect())
        .unwrap_or_default();
    candidates.extend(locale);
    for c in candidates {
        // "de_DE.UTF-8", "de_AT@euro", "en" …
        let code = c
            .split(['_', '.', '@', '-'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if let Some(l) = Lang::from_code(&code) {
            return l;
        }
    }
    Lang::En
}

/// Einstellung "system" oder ein `code()` (window.json) → Sprache.
pub fn resolve(setting: &str) -> Lang {
    Lang::from_code(setting).unwrap_or_else(system)
}

fn table(lang: Lang) -> Option<&'static HashMap<&'static str, &'static str>> {
    static DE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    static FR: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    static ES: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    static IT: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    static DA: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    match lang {
        Lang::En => None,
        Lang::De => Some(DE.get_or_init(|| parse(include_str!("../locales/de.toml")))),
        Lang::Fr => Some(FR.get_or_init(|| parse(include_str!("../locales/fr.toml")))),
        Lang::Es => Some(ES.get_or_init(|| parse(include_str!("../locales/es.toml")))),
        Lang::It => Some(IT.get_or_init(|| parse(include_str!("../locales/it.toml")))),
        Lang::Da => Some(DA.get_or_init(|| parse(include_str!("../locales/da.toml")))),
    }
}

fn parse(src: &str) -> HashMap<&'static str, &'static str> {
    let value: toml::Table =
        toml::from_str(src).expect("locales/*.toml must be valid TOML (test checks it)");
    value
        .into_iter()
        .filter_map(|(k, v)| {
            let v = v.as_str()?.to_string();
            Some((
                &*Box::leak(k.into_boxed_str()),
                &*Box::leak(v.into_boxed_str()),
            ))
        })
        .collect()
}

/// Übersetzung von `en` in die aktive Sprache (ohne Eintrag: `en`).
pub fn tr(en: &'static str) -> &'static str {
    table(current())
        .and_then(|t| t.get(en).copied())
        .unwrap_or(en)
}

/// Wie `tr`, dann `{name}` durch die Werte ersetzt.
pub fn trf(en: &'static str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = tr(en).to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), &value.to_string());
    }
    out
}

/// Dezimalzeichen der aktiven Sprache in einer formatierten Zahl: „20.1 ms“
/// bleibt im Englischen, wird in allen anderen Sprachen „20,1 ms“.
pub fn decimal(formatted: String) -> String {
    match current() {
        Lang::De | Lang::Fr | Lang::Es | Lang::It | Lang::Da => formatted.replace('.', ","),
        Lang::En => formatted,
    }
}

/// `tr!("Text")` → `&'static str`; `tr!("Bus {bus}", bus = x)` → `String`.
#[macro_export]
macro_rules! tr {
    ($en:literal) => {
        $crate::tr($en)
    };
    ($en:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::trf($en, &[$((stringify!($name), &$value as &dyn ::std::fmt::Display)),+])
    };
}

#[cfg(test)]
mod tests;
