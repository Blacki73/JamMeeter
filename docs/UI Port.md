**Was bisher umgesetzt**

- Das Projekt ist nun ein eigenständiger **Rust‑Workspace** ohne Tauri/Vite.
- Im `gui`‑Crate existiert bereits eine rudimentäre Iced‑App (`main.rs`).  
  Sie startet die Engine, speichert die Channels im globalen State und besitzt einen einfachen Slider – damit das Fenster geöffnet wird.

---

## Warum die UI noch nicht aussieht wie die Original‑Svelte‑Version

Die Svelte‑UI besteht aus **> 50 Komponenten** (BusStrip, InputStrip, Knob, Fader, Meter …).  
Jede Komponente hat komplexe Logik (Drag‑Events, Canvas‑Rendering, Zustands‑Synchronisation mit der Engine) und nutzt CSS‑Variablen für das Design.

Im aktuellen `gui`‑Crate ist **nur ein einziger Slider** implementiert. Deshalb sieht die UI schlicht aus – alle Strip‑Elemente fehlen noch.

---

## Vorgehensweise zum vollständigen Port

1. **Analyse & Abstraktion**
   - Für jede Svelte-Komponente eine Rust‑Entsprechung in Iced definieren.
   - Gemeinsame Logik (z.B. Drag‑Handler, Value‑Formatierung) als Hilfsmodule auslagern.

2. **Zustandsmodell**
   - `mixer`‑State wird als `Arc<Mutex<Mixer>>` im Rust‑Crate gehalten – das entspricht dem Svelte‑Store.
   - Jede Komponente erhält einen “View”‑Befehl, der die aktuellen Strip‑/Bus‑Daten aus dem State liest.

3. **Canvas‑Rendering**
   - Meter, EQ‑Kurve, Dynamics‑Plot usw. werden mit `iced::widget::canvas` umgesetzt.
   - Für jedes Canvas‑Element wird ein eigener Renderer (wie in Svelte) implementiert, der die Daten aus dem State holt und zeichnet.

4. **Drag & Interaktion**
   - Iced bietet keine native “vdrag” – dafür eigene Hilfsmodule (`vdrag.rs`) erstellen, die Pointer‑Events abfangen.
   - Für Knobs, Fader, Meter‑Handles wird ein ähnlicher „pointer‑drag“‑Mechanismus implementiert.

5. **Layout & Styling**
   - CSS‑Variablen aus `tokens.css` werden als Rust‑Konstanten in eine Theme‑Struktur übertragen.
   - Iced erlaubt das Einfügen von Styles über `iced::widget::Container::style(...)`.  
     Wir bauen einen eigenen `ThemeStyle` mit den Farben und Abmessungen.

6. **Komponenten‑Mapping** (Beispiel)

| Svelte‑Komponente   | Rust‑Entsprechung                                                           |
| ------------------- | --------------------------------------------------------------------------- |
| `BusStrip.svelte`   | `BusStrip` Widget – enthält `Meter`, `Fader`, `Knob`, etc.                  |
| `InputStrip.svelte` | `InputStrip` Widget – analog zu BusStrip, aber mit Gate/Comp Knobs.         |
| `Knob.svelte`       | `Knob` Widget – kreisförmiger Regler (SVG + Drag).                          |
| `Fader.svelte`      | `Fader` Widget – vertikaler Slider.                                         |
| `Meter.svelte`      | `Meter` Canvas – 2‑Channel Meter.                                           |
| `EqPanel.svelte`    | `EqPanel` Popup – Canvas mit 4 Band‑Handles.                                |
| `DynPanel.svelte`   | `DynPanel` Popup – Canvas für Compressor/Gate.                              |
| `StripRack.svelte`  | Haupt‑Layout, enthält alle Strip‑Widgets in einer horizontalen Scroll‑View. |

7. **State‑Synchronisation**
   - Die Rust‑Engine sendet über Channels Änderungen (`EngineEvent::State`, `Meters`).  
     Iced‑Subscription empfängt diese und ruft `app.update(Message::Engine { … })` auf.
   - UI‑Aktionen (z.B. Knob‑Änderung) senden Befehle an die Engine via `cmd_tx`.

8. **Testing**
   - Unit‑Tests für jede Komponente: Render‑Test, Drag‑Simulation, Befehl‑Auslösung.
   - Integrationstest: Start der App, Änderung eines Strips → korrekte Engine‑Befehle.

---

## Erste Schritte zum Port

1. **Theme‑Struktur in Rust**
   ```rust
   struct Theme {
       bg0: iced::Color,
       bg1: iced::Color,
       ...
   }
   ```
2. **Hilfsmodule `vdrag.rs`** – Drag‑Handler für Fader, Knob, Meter‑Handles.
3. **Common Widgets** (`Knob`, `Fader`) als eigene Dateien im `gui/src/widgets`.
4. **Meter Renderer** – ähnlich wie in Svelte: berechnet die Farben und zeichnet mit `iced::canvas::Frame`.
5. **StripWidgets** – bauen aus den oben genannten Widgets.

---

## Ergebnis

Nach vollständiger Implementierung haben wir:

- Eine reine Rust‑Anwendung, die **alle Strip‑Elemente** (Hardware/Virtual/Buses) anzeigt.
- Interaktive Regler (Gain, Gate, Compressor, EQ) mit Drag‑Support.
- Meter‑Canvas und Pop‑Up‑Panels für Dynamics/EQ.
- Konsistente UI‑Styles, übernommen aus `tokens.css`.

---

## Nächste Schritte für dich

Da die Umsetzung von mehr als 50 Komponenten ein sehr umfangreiches Unterfangen ist, würde ich vorschlagen:

1. **Bestätige** den Plan (oder gib mir ein Feedback zu bestimmten Komponenten, die du zuerst umgesetzt haben möchtest).
2. Sobald der Plan bestätigt ist, beginne ich mit dem **erste‑Stufe‑Port**:
   - Theme + Drag‑Helper
   - Knob & Fader Widgets
   - Meter Canvas

Das wird bereits einen sichtbaren Fortschritt bringen und lässt dir sofort sehen, wie die UI in Rust aussieht. Danach können wir Stück für Stück weitere Komponenten hinzufügen.

Wenn du damit einverstanden bist, sag einfach Bescheid – dann setze ich den ersten Port‑Schritt um!
