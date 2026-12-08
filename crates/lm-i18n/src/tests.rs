use super::*;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn locale_variables_pick_the_language_like_gettext() {
    let s = |v: &str| Some(v.to_string());
    assert_eq!(
        from_locale_vars(None, None, None, s("de_DE.UTF-8")),
        Lang::De
    );
    assert_eq!(
        from_locale_vars(None, None, None, s("en_US.UTF-8")),
        Lang::En
    );
    assert_eq!(
        from_locale_vars(None, None, None, s("fr_FR.UTF-8")),
        Lang::Fr
    );
    assert_eq!(
        from_locale_vars(None, None, None, s("es_MX.UTF-8")),
        Lang::Es
    );
    assert_eq!(
        from_locale_vars(None, None, None, s("it_IT.UTF-8")),
        Lang::It
    );
    assert_eq!(
        from_locale_vars(None, None, None, s("da_DK.UTF-8")),
        Lang::Da
    );
    assert_eq!(
        from_locale_vars(None, None, None, s("fr_CA.UTF-8")),
        Lang::Fr,
        "every French locale"
    );
    assert_eq!(
        from_locale_vars(None, None, None, s("pt_BR.UTF-8")),
        Lang::En,
        "unsupported → English"
    );
    assert_eq!(from_locale_vars(None, None, None, None), Lang::En);
    assert_eq!(
        from_locale_vars(None, s("de_AT@euro"), None, s("en_US.UTF-8")),
        Lang::De,
        "LC_ALL wins"
    );
    assert_eq!(
        from_locale_vars(None, None, s("de_CH.UTF-8"), s("en_US.UTF-8")),
        Lang::De,
        "LC_MESSAGES before LANG"
    );
    assert_eq!(
        from_locale_vars(s("pt:de:en"), None, None, s("en_US.UTF-8")),
        Lang::De,
        "first supported of LANGUAGE"
    );
    assert_eq!(
        from_locale_vars(s("de"), s("C"), None, None),
        Lang::En,
        "LANGUAGE is ignored for the C locale"
    );
}

#[test]
fn settings_resolve_to_a_language() {
    assert_eq!(resolve("en"), Lang::En);
    assert_eq!(resolve("de"), Lang::De);
    assert_eq!(resolve("fr"), Lang::Fr);
    assert_eq!(resolve("es"), Lang::Es);
    assert_eq!(resolve("it"), Lang::It);
    assert_eq!(resolve("da"), Lang::Da);
    assert_eq!(resolve("system"), system());
    for l in Lang::ALL {
        assert_eq!(Lang::from_code(l.code()), Some(l));
    }
}

#[test]
fn translation_falls_back_to_english_and_fills_placeholders() {
    // Ein Test für beide Sprachen, weil die Sprache global ist.
    set(Lang::En);
    assert_eq!(tr("no such text"), "no such text");
    assert_eq!(trf("{a} and {b}", &[("a", &1), ("b", &"x")]), "1 and x");
    set(Lang::De);
    assert_eq!(
        tr("no such text"),
        "no such text",
        "missing entry → English"
    );
    if let Some((en, de)) = table(Lang::De).and_then(|t| t.iter().next()) {
        assert_eq!(tr(en), *de);
    }
    assert_eq!(decimal("20.1 ms".into()), "20,1 ms", "German decimal comma");
    set(Lang::Fr);
    assert_eq!(tr("no such text"), "no such text", "missing entry → English");
    if let Some((en, fr)) = table(Lang::Fr).and_then(|t| t.iter().next()) {
        assert_eq!(tr(en), *fr);
    }
    assert_eq!(decimal("20.1 ms".into()), "20,1 ms", "French decimal comma");
    for l in [Lang::Es, Lang::It, Lang::Da] {
        set(l);
        assert_eq!(current(), l);
        if let Some((en, t)) = table(l).and_then(|t| t.iter().next()) {
            assert_eq!(tr(en), *t);
        }
        assert_eq!(decimal("20.1 ms".into()), "20,1 ms", "{l:?} decimal comma");
    }
    set(Lang::En);
    assert_eq!(decimal("20.1 ms".into()), "20.1 ms");
}

/// Die englischen Texte aller `tr!("…")` in den Quellen der Crates.
fn texts_in_code() -> BTreeSet<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = BTreeSet::new();
    for krate in ["gui2", "lm-engine", "lm-host"] {
        scan_dir(&root.join(krate).join("src"), &mut out);
    }
    out
}

fn scan_dir(dir: &Path, out: &mut BTreeSet<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            scan_dir(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            let src = std::fs::read_to_string(&p).unwrap();
            for text in literals_after(&src, "tr!(") {
                out.insert((text, p.display().to_string()));
            }
        }
    }
}

/// Der Zeichenkettenliteral direkt nach jedem `marker` (Escapes aufgelöst).
fn literals_after(src: &str, marker: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = src;
    while let Some(i) = rest.find(marker) {
        // Nur ein eigenständiges `tr!(`, nicht `include_str!(`.
        let glued = rest[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        rest = &rest[i + marker.len()..];
        if glued {
            continue;
        }
        let trimmed = rest.trim_start();
        let Some(body) = trimmed.strip_prefix('"') else {
            continue;
        };
        let mut text = String::new();
        let mut chars = body.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('n') => text.push('\n'),
                    Some('t') => text.push('\t'),
                    Some('\n') => {
                        // Zeilenfortsetzung: führende Leerzeichen der nächsten Zeile fallen weg.
                        let rest: String = chars.clone().collect();
                        let skip = rest.len() - rest.trim_start().len();
                        for _ in 0..rest[..skip].chars().count() {
                            chars.next();
                        }
                    }
                    Some(other) => text.push(other),
                    None => break,
                },
                c => text.push(c),
            }
        }
        found.push(text);
    }
    found
}

fn placeholders(s: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        rest = &rest[i + 1..];
        if let Some(j) = rest.find('}') {
            let name = &rest[..j];
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                out.insert(name.to_string());
            }
            rest = &rest[j + 1..];
        }
    }
    out
}

/// Jede Übersetzungsdatei mit ihrem Namen (eine pro Sprache außer Englisch).
fn locale_files() -> Vec<(&'static str, HashMap<&'static str, &'static str>)> {
    vec![
        ("de.toml", parse(include_str!("../locales/de.toml"))),
        ("fr.toml", parse(include_str!("../locales/fr.toml"))),
        ("es.toml", parse(include_str!("../locales/es.toml"))),
        ("it.toml", parse(include_str!("../locales/it.toml"))),
        ("da.toml", parse(include_str!("../locales/da.toml"))),
    ]
}

#[test]
fn every_language_has_a_file() {
    let files = locale_files();
    assert_eq!(files.len() + 1, Lang::ALL.len(), "one locales/<code>.toml per language besides English");
    for l in Lang::ALL.into_iter().filter(|l| *l != Lang::En) {
        assert!(files.iter().any(|(f, _)| *f == format!("{}.toml", l.code())), "{l:?}");
        assert!(table(l).is_some(), "{l:?} has no table");
    }
}

#[test]
fn every_text_in_the_code_is_translated() {
    let files = locale_files();
    let used = texts_in_code();
    let mut problems = Vec::new();
    for (en, file) in &used {
        for (name, table) in &files {
            match table.get(en.as_str()) {
                None => problems.push(format!("{name}: missing {en:?} ({file})")),
                Some(t) if placeholders(t) != placeholders(en) => {
                    problems.push(format!("{name}: placeholders differ: {en:?} → {t:?}"))
                }
                _ => {}
            }
        }
        // Ein tr! lohnt sich nur, wenn mindestens eine Sprache abweicht.
        if files.iter().all(|(_, t)| t.get(en.as_str()) == Some(&en.as_str())) {
            problems.push(format!("identical in every language, drop tr!: {en:?} ({file})"));
        }
    }
    let used: BTreeSet<&str> = used.iter().map(|(e, _)| e.as_str()).collect();
    for (name, table) in &files {
        for en in table.keys() {
            if !used.contains(en) {
                problems.push(format!("unused entry in {name}: {en:?}"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_scanner_reads_escapes_and_continuations() {
    let src = "tr!(\"a \\\"b\\\"\") include_str!(\"x\") tr!( \"line \\\n        two\", n = 1)";
    assert_eq!(
        literals_after(src, "tr!("),
        vec!["a \"b\"".to_string(), "line two".to_string()]
    );
}
