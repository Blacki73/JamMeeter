# Plan: Eigene Plugins pro Kanal (LV2)

Stand: 2026-12-03. Detailplan zu Phase 4 aus `docs/PlanEngineEinzelnode.md` (dort Abschnitt 3.6,
3.7 und Phase 4). Seit 2026-12-03 gibt es nur noch die Einzelnode-Engine.

> **Stand 2026-12-03 (Phasen A–C des Plans „eingebaute Effekte“):** Gate, Compressor, EQ und
> Limiter sind eigener Rust-Code (`crates/lm-dsp`); die Engine lädt keine LV2-Plugins mehr und
> hängt nicht mehr von `lm-host` ab. Damit ist überholt, was unten über `Host::lsp()`, die
> eingebaute LSP-Kette, `Dsp`/`DspMailbox` und `StripTaps` steht: Diese Teile sind entfernt
> (Muster für die Insert-Mailbox: Git-Stand 275018e, `mixer/dsp.rs`). Die eigenen Plugins sitzen
> **nach dem EQ, vor dem Fader**, erst LV2, CLAP später. Der Host lädt dafür direkt mit
> `full_scan()` im Hintergrund; die Grundfunktion wartet auf nichts. Paketabhängigkeiten
> (lilv, Vorschlag `lsp-plugins-lv2`) kommen mit dieser Phase zurück.
>
> **Stand 2026-12-03 (Phase D, Schritte 1–4 umgesetzt):**
> - Katalog: `lm-host/src/catalog.rs`. Toggle/Int/Log/Enum/Einheit über lilv geht wie
>   vermutet; Skalenpunkte sind oft `xsd:integer`, LSP-Pegel haben die Einheit „G“ (linear).
> - Insert-Mailbox und `InsertChain`: `lm-engine/src/mixer/inserts.rs`.
> - Listenlogik: `lm-engine/src/plugins.rs`.
> - Engine: `engine.rs`, Abschnitt „user plugins“.
> - Fenster: `gui2/src/components/fxpanel`. Umsortieren über ↑/↓ statt Ziehen.
> - Schritt 5 umgesetzt: Markierungsdatei `plugins-running` (vor dem ersten Instanziieren
>   angelegt, beim sauberen Shutdown gelöscht; gui2 beendet auch bei SIGTERM/SIGINT/SIGHUP
>   sauber), abgesicherter Start (alle aus, ausgeschaltete werden erst beim Einschalten
>   geladen), Lastmessung pro Slot (`SlotFlags::load_peak`, `LoadWatch`: aus nach ~0,5 s
>   Dauerüberlast > 50 %), Lastanzeige im FX-Fenster. Grenze: Abschalten wirkt erst ab dem
>   nächsten 30-Hz-Tick; ein Plugin, das hängt statt langsam zu sein, blockiert den RT-Thread
>   weiterhin (dafür bräuchte es einen eigenen Prozess).
> - Schritt 6 umgesetzt: Mono-Plugins (1 → 1) als Dual-Mono, zwei Instanzen in einem
>   `lm_host::Plugin` mit gemeinsamen `Params`. Das eigene Fenster hängt an der linken
>   Instanz (Nachrichten des Fensters gehen an beide). 1 → 2 (Mono rein, Stereo raus) bleibt
>   abgelehnt.
> - Schritt 7 umgesetzt: Latenz in SYNC (siehe dort, mit Abweichung vom ursprünglichen Plan).
> - LV2-State umgesetzt (2026-12-04), ohne Handshake: siehe „LV2-State“ unten.
> - Eigene Plugin-Oberfläche (Nachtrag): X11-UIs in einem eigenen Fenster
>   (`lm-host/src/ui.rs`), Reglerwerte in beide Richtungen, Atom-Nachrichten und
>   Ausgabe-Regler über `UiLink` (Grafiken, Pegel). Offen: GTK/Qt-UIs (bräuchten suil),
>   UI in einem Hilfsprozess (Absturzschutz), Dateien laden ist ungeprüft.

Kennzeichnung: **[ungeprüft]** = Annahme, die im genannten Schritt bestätigt werden muss.
**[Entscheidung]** = vom Nutzer zu entscheiden, Vorschlag steht dabei.

---

## 1. Ziel

- Jeder Kanal (Hardware und virtuell) kann eine eigene Kette aus beliebigen installierten
  LV2-Plugins bekommen. Beispiele: Rauschunterdrückung fürs Mikrofon, De-Esser, Hall,
  Stereo-Verbreiterung.
- Das Hinzufügen, Entfernen, Umsortieren und An/Aus eines Plugins wirkt sofort, ohne Neustart.
  Andere Kanäle hören dabei **keinen** Aussetzer.
- Die Plugins werden über eine einheitliche Parameteransicht in LinuxMeeter bedient (Regler,
  Schalter, Auswahllisten). Native Plugin-Oberflächen kommen erst später (Phase 6 des
  Engine-Plans).
- Die Kette pro Kanal wird im Profil gespeichert. Ein deinstalliertes Plugin bleibt als grauer,
  durchgeleiteter Platz stehen, so wie ein ausgeschaltetes Gerät.

Nicht Teil dieses Plans: CLAP (Phase 5), native Plugin-GUIs (Phase 6), Plugins auf Bussen (siehe
§8), Plugins in einem eigenen Prozess.

## 2. Ausgangslage (Code, Stand heute)

| Baustein | Stand | Was fehlt |
|---|---|---|
| `lm_host::Host` | `Host::lsp()` lädt nur das LSP-Bundle (≈1,8 s); `full_scan()` lädt alle LV2-Plugins (≈2 s) | Katalog: Name, Hersteller, Klasse, Port-Beschreibungen |
| `Host::instantiate(uri, rate)` | lädt jedes Plugin mit 2 Audio-Eingängen und 2 Audio-Ausgängen, `Params` per Symbol (Atomics) | Mono-Plugins, Prüfung der benötigten LV2-Features vorab, Latenz auslesen |
| `lm_host::Chain` | Plugins in Reihe, in place, RT-sicher, mit Abgriffen | An/Aus pro Plugin ohne Neuaufbau |
| `mixer/dsp.rs` `Dsp` + `DspMailbox` | tauscht **alle** Ketten aller Kanäle und Busse auf einmal (bei Ratenwechsel) | Tausch einer einzelnen Kanal-Kette |
| Protokoll / Profil | `StripState` mit gate/comp/eq | `plugins` je Kanal, Befehle, Katalog-Event |
| gui2 | EQ- und DYN-Fenster als Overlay, Rechtsklick öffnet sie | FX-Knopf, FX-Fenster, Plugin-Auswahl, Parameteransicht |

`livi` 0.9 bringt mit:
- LV2-State (`Instance::state()` / `restore_state()`, als Turtle-Text);
- die Worker-Erweiterung;
- eine Liste der unterstützten Features (`supported_features()`).

`livi::Port` kennt nur Name, Symbol, Default, Min und Max. Eigenschaften wie „Schalter“,
„Ganzzahl“, „logarithmisch“, „Auswahlliste (scale points)“ und Einheiten müssen über die
lilv-Ebene gelesen werden (`plugin.raw()`). Der genaue Zugriff ist **[ungeprüft]** und wird in
Schritt 1 geklärt.

## 3. Signalweg

```
Eingang → Gate → Compressor → EQ → [eigene Plugins 1…n] → Fader → Meter → Routing → Busse
```

- **[Entscheidung] Position:** Vorschlag **nach** dem EQ, vor dem Fader (so steht es auch im
  Engine-Plan).
  - Dafür spricht: Pegel und Klang sind dort schon aufbereitet, und Effekte wie Hall bekommen
    das fertige Signal.
  - Dagegen spricht: Eine Rauschunterdrückung arbeitet besser **vor** Gate und Compressor.
  - Alternative: zwei Plätze, „vor der Dynamik“ und „nach dem EQ“. Das kostet etwas mehr
    Oberfläche. Vorschlag: erst nur „nach dem EQ“, den zweiten Platz später, wenn er gebraucht
    wird.
- Die Abgriffe für die EQ- und DYN-Analyse bleiben, wo sie sind; eigene Plugins verschieben sie
  nicht.
- Der Kanal-Meter misst nach den eigenen Plugins, wie heute nach der eingebauten Kette.

## 4. Umsetzung in Schritten

Jeder Schritt ist für sich lauffähig, testbar und einzeln committbar.

### Schritt 1 – Plugin-Katalog (`lm-host`)

- Der Host lädt mit `full_scan()` statt `lsp()`. Laut Phase-2-Messung dauert das kaum länger
  (≈2 s statt ≈1,8 s) und läuft schon heute im Hintergrund-Thread.
  - **[ungeprüft]** Bei sehr vielen installierten Plugins (z. B. 1000+) kann es deutlich länger
    dauern.
  - Die eingebaute Kette darf darauf nicht warten. Falls nötig: LSP zuerst laden, den Vollscan
    danach.
- `Host::catalog() -> Vec<PluginInfo>` mit:
  - URI, Name, Hersteller, LV2-Klasse (z. B. „Reverb“, „Dynamics“);
  - Audio-Ein-/Ausgänge;
  - `compatible: Result<(), Grund>`;
  - `params: Vec<ParamInfo>`.
- `ParamInfo`:
  - Symbol, Name, Min, Max, Default;
  - Art: `Float`, `Log`, `Int`, `Toggle` oder `Enum(Vec<(f32, String)>)`;
  - Einheit (dB, Hz, ms, %).
- Kompatibel ist ein Plugin, wenn:
  - es 2 Ein- und 2 Ausgänge hat, oder 1 und 1 (siehe Schritt 6);
  - alle **benötigten** Features in `livi::supported_features()` stehen;
  - es keine weiteren Audio- oder CV-Eingänge hat. Sidechain-Varianten (z. B. LSP
    `*_sc_stereo`) sind damit ausgeschlossen.
  - Instrumente werden ausgeblendet.

  Inkompatible Plugins tauchen im Katalog mit Grund auf, aber nicht in der Auswahl.
- Latenz: Gibt es einen Control-Ausgang mit `lv2:reportsLatency`, merkt sich der Katalog dessen
  Index (für Schritt 7).

Tests (`make test`, braucht `lsp-plugins-lv2`):
- Der Katalog enthält die LSP-Plugins.
- Der Gate hat `gt` mit plausiblem Bereich.
- Ein Toggle- und ein Enum-Port werden richtig erkannt.
- Eine Sidechain-Variante ist inkompatibel.

### Schritt 2 – Kette pro Kanal tauschen, ohne die anderen zu stören (`mixer/dsp.rs`)

Heute baut jede Änderung an Plugins ein komplettes neues `Dsp`. Dabei würden **alle** Plugins
aller Kanäle neu instanziiert. Folgen:
- Compressor-Hüllkurven und EQ-Filter beginnen von vorn.
- Die Bus-Limiter erzeugen die bekannte 6-ms-Lücke (Lookahead).

Das widerspricht dem Ziel „keine Aussetzer auf anderen Kanälen“. Deshalb:

- Jeder Kanal bekommt im `Dsp` neben seiner eingebauten Kette einen eigenen **Insert-Platz**.
  Das ist ein `InsertMailbox` (gleiches Muster wie `DspMailbox`: `incoming`/`retired` als
  `AtomicPtr<InsertChain>`).
- Der RT-Callback prüft am Zyklusanfang für jeden Kanal, ob eine neue `InsertChain` bereitliegt,
  und hängt sie ein. Die alte parkt er in `retired`. Der 30-Hz-Takt der Engine holt sie ab und
  gibt sie frei. Auf dem RT-Thread wird nie etwas freigegeben oder angelegt.
- `InsertChain` = `lm_host::Chain` + pro Plugin ein `enabled`-Atomic.
  - Ausgeschaltete Plugins werden übersprungen. Ein- und Ausschalten braucht dadurch keinen
    Neuaufbau.
  - Der Übergang wird über 10 ms überblendet, wie die Fader-Rampen, damit es nicht knackt.
- Wird eine Kette mit gleichen Plugins neu aufgebaut (z. B. beim Umsortieren), entstehen neue
  Instanzen. Hall-Fahnen u. ä. brechen auf **diesem** Kanal kurz ab; das ist akzeptabel.
  - Zum Wiederverwenden der alten Instanzen müsste die alte Kette zuerst vom RT-Thread
    zurückkommen. Das wäre ein zweistufiger Tausch mit kurzer Durchleitung dazwischen; den
    lassen wir vorerst weg.
- Beim Ratenwechsel wird wie bisher alles neu gebaut, die eigenen Plugins eingeschlossen.
- Die Abgriffe (`StripTaps`) betreffen nur die eingebaute Kette und bleiben unverändert.

Tests:
- Unit-Tests der Mailbox: einhängen, parken, abholen; keine Freigabe auf der RT-Seite.
- Audio-Test (`make test-audio`): Während Kanal 2 durchgehend einen Sinus spielt, werden in
  Kanal 1 zehnmal Plugins eingefügt und entfernt.
  - Prüfung: Am Bus gibt es für Kanal 2 keine Lücke und keinen Pegelsprung. Das minimale
    Kurzzeit-RMS bleibt über dem 10-ms-Fenster stabil.

### Schritt 3 – Protokoll, Engine-Befehle, Profil

`lm-protocol` wird geändert (das frühere `src/lib/types.ts` ist entfallen).

- **Typen:**
  - `PluginInfo` und `ParamInfo` (aus Schritt 1, serialisierbar).
  - `PluginSlot` mit diesen Feldern:

    | Feld | Bedeutung |
    |---|---|
    | `slot_id: u32` | stabile ID pro Kanal |
    | `uri` | LV2-URI des Plugins |
    | `name` | gemerkt, für die Anzeige, wenn das Plugin fehlt |
    | `enabled` | an/aus |
    | `params: BTreeMap<String, f32>` | Symbol → Wert, nur Abweichungen vom Default |
    | `state: Option<String>` | LV2-State, siehe unten |
    | `missing: bool` | Laufzeitwert: Plugin nicht installiert |
    | `latency_samples: u32` | Laufzeitwert |
  - `StripState.plugins: Vec<PluginSlot>` mit `#[serde(default)]`, damit alte Profile weiter
    laden.
- **Befehle:**

  | Befehl | Wirkung |
  |---|---|
  | `ListPlugins` | Katalog anfordern |
  | `AddPlugin { strip, uri, index }` | Plugin an Position einfügen |
  | `RemovePlugin { strip, slot }` | Plugin entfernen |
  | `MovePlugin { strip, slot, index }` | Plugin umsortieren |
  | `SetPluginEnabled { strip, slot, enabled }` | Plugin an/aus |
  | `SetPluginParam { strip, slot, symbol, value }` | Parameter setzen |
  | `ResetPlugin { strip, slot }` | alle Werte auf Default |

  Parameteränderungen gehen nur in die `Params`-Atomics. Wie bei den Fadern sendet die Engine
  dabei kein `State`-Echo, damit Regler beim Ziehen nicht springen.
- **Events:**
  - `PluginCatalog(Vec<PluginInfo>)` – einmal, sobald der Scan fertig ist, und auf Anfrage.
  - `PluginError { strip, slot, message }` – z. B. „Instanziierung fehlgeschlagen“.
- **Engine:**
  - `build_inserts(strip)` instanziiert die Slots, setzt die Parameter und bietet die neue Kette
    über die Mailbox des Kanals an.
  - Fehlende oder fehlgeschlagene Plugins werden ausgelassen und als `missing` markiert. Sie
    bleiben im Profil.
- **Profil:** Die Slots werden mit gespeichert. `sanitize()` setzt `missing` und
  `latency_samples` zurück.
- **LV2-State:**
  - Erster Ansatz: nur Control-Port-Werte. Damit funktionieren alle LSP-Plugins und die meisten
    einfachen Effekte.
  - Plugins mit innerem Zustand, etwa Faltungshall mit Impulsantwort-Datei, brauchen
    `Instance::state()`. Das darf nicht gleichzeitig mit `run` laufen. Dafür braucht es später
    einen Handshake: Die Kette kommt kurz vom RT-Thread zurück, der State wird gelesen, dann
    geht sie wieder hin.
  - **[ungeprüft]** Ob `state:mapPath` und `state:makePath` (Dateipfade) von livi unterstützt
    werden. Bis dahin werden solche Plugins im Katalog als „Zustand wird nicht gespeichert“
    markiert.
  - **Umgesetzt (2026-12-04), anders als oben geplant:** Kein Handshake nötig. Laut
    `state.h` (LV2 State) hat `save()` eine eigene Thread-Klasse und darf gleichzeitig mit
    `run()` laufen; nur `restore()` nicht. Die Annahme oben war falsch.
    - lm-host: `Plugin::state_tap()` → `StateTap` (Zeiger auf die erste Instanz + `Weak` auf
      das Plugin); `Host::save_state` liest per lilv ohne Port-Werte (die stehen in
      `params`), Turtle-Text; `Host::restore_state` über livi vor dem ersten Lauf, bei
      Dual-Mono in beide Instanzen.
    - Dateipfade: lilv schreibt sie als absolute `file://`-URI; `mapPath` stellt lilv selbst.
      Kein Kopieren der Dateien.
    - Engine: `PluginSlot.state`; Lesen alle ~2 s und vor jedem Speichern; Wiederherstellen
      in `build_inserts`.
    - Nebenbei: `Host` bedient den LV2-Worker (`run_workers` auf eigenem Thread). LSP
      braucht ihn nicht (lädt Dateien auch ohne, geprüft), andere Plugins mit
      `work:schedule` schon.

Tests:
- Protokoll-Roundtrip der neuen Typen (camelCase wie `types.ts`).
- Ein altes Profil ohne `plugins` lädt.
- Profil-Roundtrip mit zwei Slots und Parametern.
- Engine-Unit-Test für Einfügen, Verschieben und Entfernen samt Slot-IDs. Die reine Logik
  bekommt eine Funktion ohne PipeWire, wie `app_move_step`.

### Schritt 4 – Oberfläche: FX-Knopf und FX-Fenster (gui2)

- **Im Kanal:**
  - Neben EQ und DYN kommt ein Knopf **FX**. Sind Plugins aktiv, zeigt er deren Zahl
    („FX 2“).
  - Linksklick schaltet die ganze eigene Kette an oder aus (Bypass). Rechtsklick öffnet das
    FX-Fenster.
  - Ein Tooltip erklärt das, wie bei EQ und DYN.
- **FX-Fenster** (Overlay wie EQ und DYN, gleicher Kopf mit Titel, Kanalname und ×):
  - **Links: Kette** – eine Liste der Slots.
    - Jede Zeile hat An/Aus, den Namen und ×.
    - Die Reihenfolge ändert man per Ziehen; dafür gibt es schon das Drag-Muster der
      Programm-Chips.
    - Fehlende Plugins stehen grau mit dem Hinweis „nicht installiert“.
    - Darunter sitzt **„+ Plugin“**.
  - **Plugin-Auswahl** (öffnet sich über „+ Plugin“):
    - Suchfeld und Filter nach LV2-Klasse (Dynamik, EQ, Hall, Delay, Modulation,
      Rauschunterdrückung …).
    - Die Liste zeigt Name und Hersteller, nur kompatible Plugins.
    - Doppelklick oder Enter fügt ein.
  - **Rechts: Parameter** des gewählten Slots, als scrollbare Liste. Pro Port:

    | Port-Art | Bedienelement |
    |---|---|
    | `Float` / `Log` | waagrechter Regler mit Wert und Einheit |
    | `Toggle` | Schalter |
    | `Enum` | Auswahlliste |

    - Doppelklick setzt auf den Default zurück, wie bei den übrigen Reglern.
    - LSP-Plugins haben teils über 100 Ports. Deshalb gibt es ein Suchfeld über der Liste.
      **[ungeprüft]** Ob sich LSP-Ports sinnvoll gruppieren lassen (gemeinsame Präfixe).
- Die Werte gehen sofort an die Engine. Die Anzeige bleibt beim Ziehen beim eigenen Wert, wie
  bei den Programm-Reglern.
- Abnahme: Screenshot-Prüfung unter Xvfb.
  1. LSP-Hall (oder ein anderes installiertes Plugin) einfügen.
  2. Einen Parameter ändern; das muss hörbar bzw. messbar sein.
  3. Umsortieren und entfernen.
  4. Neustart: die Kette ist wieder da.

### Schritt 5 – Absicherung gegen fehlerhafte Plugins

Ein abstürzendes C/C++-Plugin reißt den ganzen Mixer mit; `catch_unwind` hilft dabei nicht.
Deshalb gibt es drei Maßnahmen:

- **Abgesicherter Start:**
  - Beim Einhängen einer eigenen Kette schreibt die Engine eine Markierungsdatei
    (`~/.config/linuxmeeter/plugins-running`). Beim sauberen Beenden löscht sie sie wieder.
  - Liegt die Datei beim Start noch da, werden alle eigenen Plugins **ausgeschaltet** geladen.
  - gui2 zeigt dann den Hinweis „LinuxMeeter wurde unerwartet beendet – eigene Plugins sind
    ausgeschaltet“. Die Plugins lassen sich einzeln wieder einschalten.
- **Laufzeit je Plugin:**
  - Der RT-Callback misst pro Plugin die Zeit, mit `clock_gettime` (vDSO, RT-tauglich), und
    schreibt sie in Atomics, wie die vorhandenen `RtStats`.
  - Braucht ein Plugin wiederholt mehr als z. B. 50 % des Zyklus, schaltet die Engine es aus und
    meldet `PluginError`.
  - Das FX-Fenster zeigt die Last pro Plugin.
- **Prüfung beim Einfügen:**
  - Die Instanziierung läuft auf dem Engine-Thread, nie auf dem RT-Thread.
  - Vor dem Einhängen läuft ein Probelauf mit Stille (ein Block). Liefert er NaN oder Inf,
    wird das Plugin abgelehnt.

### Schritt 6 – Mono-Plugins

- Viele Effekte gibt es nur in Mono, z. B. einige Rauschunterdrücker.
  **[ungeprüft]** Welche das beim Nutzer sind.
- Ein Mono-Plugin läuft als zwei Instanzen, eine pro Kanal (Dual-Mono). Parameter werden an
  beide gesetzt.
- Es gibt keine Option „Mono summieren“; die kann später kommen, falls gewünscht.

### Schritt 7 – Latenz eigener Plugins

- Plugins mit Lookahead (Limiter, manche Rauschunterdrücker) verzögern den Kanal. Laufen dabei
  zwei Kanäle in denselben Bus, kommen sie versetzt an.
- Die gemeldete Latenz (`lv2:reportsLatency`) wird pro Kanal summiert und in die vorhandene
  SYNC-Berechnung eingerechnet (`sync_delays_ms`). Mit SYNC gleicht der Kanal dann auch
  Plugin-Latenz aus; das FX-Fenster zeigt sie an.
- Ohne SYNC gibt es keinen Ausgleich. Das entspricht dem heutigen Verhalten, wenn SYNC aus ist.

**Umgesetzt (2026-12-04), Nutzerentscheidung „Kanäle angleichen“:** Innerhalb eines Kanals hebt
sich Plugin-Latenz auf (alle Ausgänge sind gleich spät), deshalb gleicht SYNC jetzt zwischen
Kanälen aus:
- `lm_host::Params::latency_samples()`: `Plugin::run` liest den Latenz-Ausgang
  (`latency_port_index`) nach jedem Lauf in ein Atomic (bei Dual-Mono die linke Instanz).
- `plugin_tick` summiert pro Kanal über eingeschaltete Slots (Bypass → 0) nach
  `StripState.plugin_latency_ms`; bei Änderung neu rechnen. `PluginLoad.latency_ms` pro Slot.
- `sync_delays_all`: (Kanal, Bus)-Paare werden zu Gruppen verbunden: gleicher Bus, oder beide
  A-Busse eines Kanals mit SYNC. Jede Gruppe kommt so spät an wie ihr langsamstes Paar
  (Plugin- + Gerätelatenz); verzögert werden nur Kanäle mit SYNC, Kanäle ohne SYNC zählen als
  feste Referenz. B-Busse werden nur für Plugin-Latenz verzögert. Ohne Plugin-Latenz ist das
  Ergebnis dasselbe wie vorher.
- FX-Fenster: Latenz pro Plugin und der Kette.

## 5. Reihenfolge und Aufwand (grob)

| Schritt | Inhalt | Abhängig von | Grobe Größe |
|---|---|---|---|
| 1 | Katalog | – | klein |
| 2 | Insert-Mailbox pro Kanal | – | mittel (RT-kritisch) |
| 3 | Protokoll, Engine, Profil | 1, 2 | mittel |
| 4 | FX-Knopf, FX-Fenster, Auswahl, Parameter | 3 | groß |
| 5 | Absicherung | 3 | mittel |
| 6 | Mono | 1–3 | klein |
| 7 | Latenz in SYNC | 3 | klein |

Erster sinnvoller Zwischenstand für den Nutzer: **Schritte 1–4**, also Plugins einfügen und
bedienen. Schritt 5 gehört vor eine Veröffentlichung, weil fremde Plugins abstürzen können.

## 6. Tests insgesamt

- `make test`:
  - Katalog und Port-Arten;
  - Mailbox;
  - Slot-Logik (einfügen, verschieben, entfernen, IDs);
  - Protokoll-Roundtrip und Profil-Migration;
  - Erkennung „fehlendes Plugin“.
- `make test-audio`:
  - Ein Plugin in Kanal 1 ändert Kanal 2 nicht.
  - Einfügen und Entfernen in Kanal 1 erzeugt bei Kanal 2 keine Lücke.
  - Ein bekannter Effekt ist messbar, z. B. LSP-EQ als eigenes Plugin mit +6 dB bei 1 kHz.
  - Bypass (An/Aus) ist ohne Sprung.
  - Nach Profil-Neuladen ist dieselbe Wirkung messbar.
- Manuell: echte Plugins des Nutzers (Rauschunterdrückung, Hall) mit Ohren prüfen; Last in
  `pw-top`.

## 7. Risiken

| Risiko | Gegenmaßnahme |
|---|---|
| Plugin stürzt ab → Mixer weg | Abgesicherter Start (Schritt 5); langfristig optional ein eigener Host-Prozess |
| Langsames Plugin → Aussetzer auf allen Kanälen | Laufzeitmessung und automatisches Ausschalten (Schritt 5) |
| Plugin legt im RT-Thread Speicher an oder sperrt | nicht verhinderbar; Laufzeitanzeige macht es sichtbar |
| Plugin braucht ein nicht unterstütztes LV2-Feature | Vorabprüfung im Katalog (Schritt 1) |
| Viele Ports (LSP) → unübersichtliche Parameteransicht | Suchfeld; später Gruppierung oder native GUI (Phase 6) |
| Zustand mit Dateien (Impulsantworten) | LV2-State im Profil, Pfad als `file://`-URI (umgesetzt) |
| Vollscan dauert bei vielen Plugins lange | eingebaute Kette zuerst; Katalog nachgeladen |

## 8. Offene Entscheidungen

1. **Position** der eigenen Plugins: nur nach dem EQ (Vorschlag) oder zusätzlich vor der
   Dynamik?
2. **Busse:** auch auf A1/A2/B1/B2? Die Architektur ist dieselbe (Insert-Mailbox pro Bus, vor
   dem Limiter). Vorschlag: nach Schritt 4, wenn die Kanäle laufen.
3. **Mono-Plugins** gleich mit (Schritt 6) oder erst bei Bedarf?
4. **Plugin-Presets:** LV2-Presets der Plugins anbieten (lilv kann sie lesen) oder erst später?
