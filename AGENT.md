**Plan zur Umwandlung des Projekts in ein reines Rust‑Projekt**

---

Wenn du Systempakete installierst, trag sie auch in Containerfile im Projektordner ein.

### 1. Stand

Die Umwandlung ist abgeschlossen (2026-12-04): Logik und Oberfläche sind reines Rust
(`crates/lm-protocol`, `crates/lm-engine`, `crates/lm-dsp`, `crates/lm-host`, GUI mit iced in
`crates/gui2`). Das frühere Tauri/Svelte-Frontend (`src/`, `src-tauri/`, `mockup/`, Vite/vitest)
ist entfernt; es steht nur noch in der Git-Historie. Die App-Icons liegen in `packaging/icons/`.
Gebaut und getestet wird über das `Makefile` (siehe `CLAUDE.md`, `BUILD.md`).

---

### 2. Protokolierung

Prorokoliere deine Arbeit in docs/projektumwandlung-protokoll.txt nach ausführung von anpassungen.
Lade die datei docs/projektumwandlung-protokoll.txt vor änderungen und berücksichtige bereits von dir vorgenommene anpassungen.

### 3. Referenz

Das Original Projekt findest du unter https://github.com/dslapelis/linuxmeeter

## Umgang mit bekannten Fehlern

Vor jeder Fehlerbehebung und vor größeren
Codeänderungen muss BUGS.md gelesen werden.

Regeln:

1. Prüfe, ob das aktuelle Problem bereits
   in BUGS.md dokumentiert ist.

2. Berücksichtige bekannte Fehler bei jeder
   Änderung am betroffenen Code.

3. Behebe keine bereits dokumentierten Fehler
   ohne Prüfung ihrer bisherigen Ursachen.

4. Ergänze neue Fehler in BUGS.md, wenn sie
   während der Arbeit entdeckt werden.

5. Entferne einen Fehler erst aus der Liste,
   wenn die Behebung überprüft wurde.

6. Dokumentiere bei jeder Änderung:
   - Ursache
   - Lösung
   - Betroffene Komponenten
   - Durchgeführte Tests

7. Erfinde keine Fehler und markiere
   unbestätigte Vermutungen entsprechend.
