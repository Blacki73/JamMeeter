#!/usr/bin/env python3
"""Lizenzen der Drittanbieter-Bibliotheken für ⚙ → Lizenzen und die Pakete.

Erzeugt aus `cargo metadata` (nur Linux x86_64, nur was ausgeliefert wird:
gui2 und das Stimmen-Plugin jam-voice, normale Abhängigkeiten, keine Build-
und Test-Abhängigkeiten):

  crates/gui2/assets/licenses/crates.tsv
      Name, Version, Lizenz (SPDX), Projektseite – die Liste im Dialog.
  crates/gui2/assets/licenses/THIRD-PARTY-LICENSES.txt
      Die Lizenztexte selbst: aus den Paketquellen (LICENSE*, COPYING*,
      NOTICE* …), gleiche Texte zusammengefasst. Pakete ohne eigene Datei
      bekommen ihre SPDX-Angabe und Autoren plus Verweis auf den Standardtext
      im Anhang. Dazu die C-Bibliotheken, die das AppImage mitbringt (lilv,
      serd, sord, sratom, zix; aus /usr/share/doc/*/copyright des Build-Hosts).

Aufruf: `make licenses` (nach jeder Änderung an Cargo.lock). Ein Test in gui2
prüft, dass jede Zeile von crates.tsv zu Cargo.lock passt.
"""
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "crates", "gui2", "assets", "licenses")
TARGET = "x86_64-unknown-linux-gnu"
LICENSE_FILE = re.compile(r"^(licen[cs]e|copying|notice|copyright|unlicense)", re.I)
# Vom AppImage mitgelieferte C-Bibliotheken (packaging/build-packages.sh).
BUNDLED_C = [
    ("lilv", "liblilv-0-0"),
    ("serd", "libserd-0-0"),
    ("sord", "libsord-0-0"),
    ("sratom", "libsratom-0-0"),
    ("zix", "libzix-0-0"),
]
# Standardtexte für Pakete ohne eigene Lizenzdatei: aus einem Paket, das den
# Text mitbringt (Inhaltsmerkmal → erster Treffer im Cargo-Register).
STANDARD = [
    ("MIT", "Permission is hereby granted, free of charge"),
    ("Apache-2.0", "Apache License\n                           Version 2.0"),
    ("Zlib", "This software is provided 'as-is'"),
    ("BSL-1.0", "Boost Software License - Version 1.0"),
]


def metadata():
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET],
        cwd=ROOT, check=True, capture_output=True, text=True,
    ).stdout
    return json.loads(out)


def linked_packages(m):
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    pkgs = {p["id"]: p for p in m["packages"]}
    ws = set(m["workspace_members"])
    # Ausgeliefert: das Programm und das Stimmen-Plugin (lib/clap/jam-voice.clap).
    roots = [p["id"] for p in m["packages"] if p["name"] in ("gui2", "jam-voice")]
    seen, stack = set(), list(roots)
    while stack:
        i = stack.pop()
        if i in seen:
            continue
        seen.add(i)
        for d in nodes[i]["deps"]:
            if any(k["kind"] is None for k in d["dep_kinds"]):
                stack.append(d["pkg"])
    # Eigene Crates (lm-*) gehören zu JAMMeeter selbst.
    own = {i for i in seen if i in ws}
    return sorted((pkgs[i] for i in seen - own), key=lambda p: (p["name"], p["version"]))


def license_files(p):
    d = os.path.dirname(p["manifest_path"])
    names = sorted(f for f in os.listdir(d) if LICENSE_FILE.match(f) and os.path.isfile(os.path.join(d, f)))
    if p.get("license_file"):
        lf = os.path.normpath(os.path.join(d, p["license_file"]))
        if os.path.isfile(lf) and os.path.basename(lf) not in names:
            names.append(os.path.relpath(lf, d))
    out = []
    for n in names:
        with open(os.path.join(d, n), encoding="utf-8", errors="replace") as f:
            out.append((n, f.read().strip("\n").replace("\r\n", "\n")))
    return out


def url(p):
    return p.get("repository") or p.get("homepage") or f"https://crates.io/crates/{p['name']}"


def standard_texts(pkgs):
    found = {}
    for p in pkgs:
        for _, text in license_files(p):
            for spdx, mark in STANDARD:
                if spdx not in found and mark in text:
                    found[spdx] = generic(text)
    return found


def generic(text):
    """Standardtext ohne die Copyright-Zeilen des Pakets, aus dem er stammt."""
    lines = text.split("\n")
    while lines and (lines[0].strip() == "" or lines[0].lstrip().lower().startswith("copyright")):
        lines.pop(0)
    return "Copyright (c) <Rechteinhaber, siehe Teil 2>\n\n" + "\n".join(lines)


def bundled_c():
    parts = []
    for name, pkg in BUNDLED_C:
        path = f"/usr/share/doc/{pkg}/copyright"
        if os.path.isfile(path):
            with open(path, encoding="utf-8", errors="replace") as f:
                parts.append((name, f.read().strip("\n")))
    return parts


def main():
    m = metadata()
    pkgs = linked_packages(m)
    os.makedirs(OUT, exist_ok=True)

    with open(os.path.join(OUT, "crates.tsv"), "w", encoding="utf-8") as f:
        f.write("# name\tversion\tlicense\turl  (erzeugt von scripts/licenses.py)\n")
        for p in pkgs:
            f.write(f"{p['name']}\t{p['version']}\t{p.get('license') or 'siehe Lizenzdatei'}\t{url(p)}\n")

    # Gleiche Texte einmal, darüber alle Pakete, die ihn mitbringen.
    groups, order, missing = {}, [], []
    for p in pkgs:
        files = license_files(p)
        if not files:
            missing.append(p)
        for name, text in files:
            if text not in groups:
                groups[text] = []
                order.append(text)
            groups[text].append(f"{p['name']} {p['version']} ({name})")

    out = [
        "JAMMeeter – Lizenzen der Drittanbieter-Bibliotheken",
        "=" * 54,
        "",
        "JAMMeeter selbst steht unter der GNU General Public License v3.0 oder",
        "später (Datei LICENSE bzw. copyright). Dieses Dokument enthält die Lizenzen",
        "der eingebauten Rust-Bibliotheken und der mitgelieferten C-Bibliotheken.",
        f"Erzeugt von scripts/licenses.py aus Cargo.lock ({len(pkgs)} Rust-Pakete, {TARGET}).",
        "",
        "Teil 1: Rust-Pakete und ihre Lizenztexte",
        "-" * 40,
        "",
    ]
    for text in order:
        out.append("Gilt für: " + ", ".join(groups[text]))
        out.append("")
        out.append(text)
        out.append("")
        out.append("~" * 72)
        out.append("")

    out += ["Teil 2: Rust-Pakete ohne eigene Lizenzdatei", "-" * 43, "",
            "Diese Pakete nennen ihre Lizenz nur in Cargo.toml. Es gilt der jeweilige",
            "Standardtext (Teil 4) mit den genannten Autoren als Rechteinhabern.", ""]
    for p in missing:
        authors = ", ".join(p.get("authors") or []) or "die Autoren des Projekts"
        out.append(f"{p['name']} {p['version']}: {p.get('license')}; Copyright (c) {authors}; {url(p)}")
    out.append("")

    out += ["Teil 3: Mitgelieferte C-Bibliotheken (AppImage)", "-" * 47, "",
            "Das AppImage enthält den LV2-Host lilv mit seinen Bibliotheken. Das .deb-Paket",
            "nutzt die Bibliotheken des Systems. PipeWire (MIT) und die Grafik-/",
            "Fensterbibliotheken des Systems werden nie mitgeliefert.", ""]
    for name, text in bundled_c():
        out += [f"== {name} ==", "", text, ""]

    out += ["Teil 4: Standardtexte", "-" * 21, ""]
    for spdx, text in standard_texts(pkgs).items():
        out += [f"== {spdx} ==", "", text, ""]
    out += ["== CC0-1.0 ==", "",
            "Creative Commons Zero v1.0 Universal: Verzicht auf alle Rechte, soweit",
            "gesetzlich möglich. Volltext: https://creativecommons.org/publicdomain/zero/1.0/legalcode", ""]

    with open(os.path.join(OUT, "THIRD-PARTY-LICENSES.txt"), "w", encoding="utf-8") as f:
        f.write("\n".join(out))
    print(f"{len(pkgs)} Pakete, {len(order)} verschiedene Lizenztexte, {len(missing)} ohne Datei → {OUT}")


if __name__ == "__main__":
    sys.exit(main())
