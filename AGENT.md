**Plan zur Umwandlung des Projekts in ein reines Rust‑Projekt**

---

Wenn du Systempakete installierst, trag sie auch in Containerfile im Projektordner ein.

### 1. Projektübersicht

- Das aktuelle Repository ist ein Mixed‑Stack‑Projekt:
  - **Rust**: Backend‑Logik (`crates/lm-protocol`, `crates/lm-engine`) und Tauri‑Wrapper (`src-tauri`).
  - **JavaScript/TypeScript + Svelte**: Front‑End UI (in `src`, `scripts`, `vite.config.ts`, usw.).
- Ziel: Vollständige Rust‑Implementierung – sowohl Logik als auch UI – ohne JavaScript/TS.

---

### 2. Analyse der bestehenden Struktur

| Verzeichnis                                        | Inhalt                                                                          | Status           |
| -------------------------------------------------- | ------------------------------------------------------------------------------- | ---------------- |
| `crates/lm-protocol`                               | Rust crate, definiert das Kommunikationsprotokoll (Message‑Serialisierung etc.) | ✅               |
| `crates/lm-engine`                                 | Rust crate, Audio‑Engine und Logik                                              | ✅               |
| `src-tauri`                                        | Tauri‑Konfiguration + Rust‑Code für die Desktop‑Anwendung                       | ✅               |
| `src`                                              | Svelte/TS UI                                                                    | ❌ (zu ersetzen) |
| `scripts`, `vite.config.ts`, `tsconfig.json`, etc. | Build‑Tools, TypeScript Konfiguration                                           | ❌               |

---

### 3. Schritte zur Umwandlung

1. **Abhängigkeiten prüfen**
   - Alle Rust‑Crates (`serde`, `tokio`, `thiserror` usw.) sind bereits im Workspace definiert.
   - Entferne TS/JS Abhängigkeiten aus `package.json` und `pnpm-lock.yaml`.  
     _Plan_: In Act‑Modus entfernen, danach `cargo clean`.

2. **UI in Rust**

- Als Desktop‑GUI‑Framework nutze iced reactive UI für die Umsetzung
  _Vorteile_: einfache Integration mit `src-tauri`, nutzt Rust‑Standardbibliotheken, keine JS‑Brücke.

3. **Projektstruktur neu organisieren**
   - Erstelle einen neuen Crate `crates/gui` (oder benutze das bestehende `src-tauri` als GUI).
   - Verschiebe/konvertiere die Svelte‑Dateien in Rust‑UI‑Komponenten:
     - `index.html`, `App.svelte`, etc. → Rust‑Strukturen (`State`, `Message`, `View`).
   - Binde die Engine über FFI bzw. Direktzugriff (da dieselbe Sprache).

4. **Build‑Konfiguration**
   - Ersetze Vite/Tauri‑Build durch Cargo‑Build:
     ```bash
     cargo build --release
     ```
   - Falls ein Bundle für Windows/Mac/Linux benötigt wird, nutze `cargo bundle` oder `tauri bundle` (Tauri bleibt möglich, falls plattformübergreifende Distribution gewünscht).
   - Entferne `vite.config.ts`, `tsconfig.json`, `svelte.config.js`.

5. **Tests & CI**
   - Konvertiere vorhandene Tests (falls vorhanden) in Rust‑Unit/Integration‑Tests.
   - Passe CI‑Scripts (`Makefile`) an:
     ```make
     build:
         cargo build --release
     test:
         cargo test
     ```
   - Optional: Docker‑Image für reproducible Builds.

6. **Dokumentation & README**
   - Aktualisiere `README.md`, `CLAUDE.md` usw., um die neue Build‑Anleitung zu beschreiben.
   - Füge Hinweise zur Entwicklung mit dem gewählten GUI‑Framework hinzu.

7. **Fehlerbehandlung & Logging**
   - Nutze bereits vorhandenes `tracing` für Logik und UI.
   - Stelle sicher, dass Fehlermeldungen klar in der UI angezeigt werden.

---

### 4. Zeitplan (geschätzt)

| Phase                          | Dauer    |
| ------------------------------ | -------- |
| Analyse & Tool‑Auswahl         | 1 Tag    |
| Entfernen JS/TS Abhängigkeiten | 0.5 Tag  |
| GUI‑Framework‑Einrichtung      | 2 Tage   |
| Konvertierung UI-Komponenten   | 3–4 Tage |
| Integration Engine & Tests     | 2 Tage   |
| Build & CI anpassen            | 1 Tag    |
| Dokumentation & Abschluss      | 1 Tag    |

---

### 5. Risiken & Gegenmaßnahmen

- **UI‑Komplexität**: Falls die Svelte‑App sehr komplex ist, kann die Umwandlung länger dauern.  
  _Maßnahme_: Priorisiere Kernfunktionen und erstelle ein MVP.
- **Performance**: Rust‑GUI‑Frameworks können unterschiedliche Performance‑Profilen haben.  
  _Maßnahme_: Profiling nach ersten Builds durchführen.
- **Abhängigkeiten**: Manche JS‑Bibliotheken (z.B. für Audio‑Processing) könnten nicht direkt in Rust verfügbar sein.  
  _Maßnahme_: Prüfe Rust‑Alternativen oder bleibe bei Tauri‑Audio‑Wrapper.

---

### 6. Nächster Schritt

Bitte bestätige, ob du mit dem vorgeschlagenen Ansatz einverstanden bist (insbesondere die Wahl von **iced** als GUI‑Framework). Sobald das bestätigt ist, wechsle in den Act‑Modus und wir starten mit der konkreten Umsetzung – beginnend mit dem Entfernen der JS/TS‑Abhängigkeiten.

### 7. Protokolierung

Prorokoliere deine Arbeit in docs/projektumwandlung-protokoll.txt nach ausführung von anpassungen.
Lade die datei docs/projektumwandlung-protokoll.txt vor änderungen und berücksichtige bereits von dir vorgenommene anpassungen.

### 8. Referenz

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
