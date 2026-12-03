Entwicklungsplan: Erweiterung einer Linux Audio-Routing-Plattform um erweiterte Konfiguration und Netzwerk-Audio
1. Projektziel

Ziel ist die Erweiterung eines bereits vorhandenen Linux Audio Mixers um umfangreiche Konfigurationsmöglichkeiten und eine vollständige Netzwerk-Audioverwaltung.

Die bestehende Mixer-GUI bleibt erhalten und wird nicht im Rahmen dieses Entwicklungsplans neu entwickelt.

Stattdessen sollen die notwendigen Backend-, Verwaltungs- und Netzwerkfunktionen implementiert werden, die später über ein separates Konfigurationsfenster zugänglich gemacht werden.

Das Projekt verfolgt einen hybriden Ansatz (Variante C):

Einfache Bedienung über den vorhandenen Mixer.
Erweiterte Konfigurationsmöglichkeiten über ein separates Fenster.
Erweiterte Audio-Routing-Funktionen.
Vollständige Netzwerk-Audioverwaltung.
Unterstützung verschiedener Netzwerk-Audioprotokolle.
Modulare Architektur zur späteren Erweiterung um weitere Betriebssysteme.
Verbindliche Rahmenbedingungen
Programmiersprache: Rust.
Erste und einzige Zielplattform: Linux.
Audio-Backend: PipeWire.
Session Management: WirePlumber.
Architektur: Modular und erweiterbar.
GUI-Entwicklung: Separater Entwicklungsplan.
Netzwerk-Audio: Bestandteil dieses Entwicklungsplans.
Windows- und macOS-Unterstützung: Ausschließlich zukünftige Erweiterungsmöglichkeiten.

Die Architektur soll spätere plattformspezifische Implementierungen ermöglichen, ohne bereits jetzt unnötige Abstraktionen oder zusätzliche Betriebssystemabhängigkeiten einzuführen.

2. Technologische Grundlage
2.1 Programmiersprache

Die gesamte neue Implementierung erfolgt in Rust.

Rust wird für folgende Bereiche verwendet:

Audio-Verwaltung.
Routing-Engine.
Netzwerkverwaltung.
Protokolladapter.
Konfigurationsverwaltung.
Geräteerkennung.
Hintergrunddienste.
Schnittstellen zur späteren GUI.

Die Architektur soll möglichst auf sichere Speicherverwaltung, nebenläufige Verarbeitung und klar definierte Schnittstellen setzen.

2.2 Audio-Backend

Erste Implementierung:

PipeWire.
WirePlumber.

Die Anwendung soll die vorhandene Linux-Audioinfrastruktur nutzen, anstatt ein eigenes Audio-Backend zu entwickeln.

Aufgaben:

Erkennung lokaler Audiogeräte.
Verwaltung virtueller Audiogeräte.
Erstellen und Entfernen von Audioverbindungen.
Verwaltung von Nodes und Ports.
Verwaltung von Audiokanälen.
Erkennung von Änderungen im Audio-System.
Wiederherstellung von Audioverbindungen.
Überwachung des Audio-Graphen.
2.3 Vorgesehene Rust-Bibliotheken

Die konkrete Bibliotheksauswahl wird während der technischen Vorbereitungsphase validiert.

Mögliche Grundlage:

Bereich	Technologie
Sprache	Rust
Audio-Backend	PipeWire
PipeWire-Bindings	pipewire-rs
Asynchrone Verarbeitung	Tokio
Datenserialisierung	Serde
Konfiguration	TOML / JSON
Logging	tracing
Fehlerbehandlung	thiserror / anyhow
Netzwerk	Tokio / geeignete Protokollbibliotheken
Tests	cargo test

Bei zeitkritischer Audioverarbeitung ist darauf zu achten, dass keine unnötigen Speicherallokationen, blockierenden Operationen oder unvorhersehbaren Sperren im Echtzeit-Audiopfad stattfinden.

3. Softwarearchitektur

Die Anwendung wird in mehrere logisch getrennte Komponenten unterteilt.

3.1 Core

Der Core bildet die zentrale Verwaltungslogik.

Aufgaben:

Verwaltung interner Audioquellen.
Verwaltung interner Audioziele.
Verwaltung von Audiobussen.
Verwaltung von Routing-Verbindungen.
Verwaltung virtueller Audiogeräte.
Verwaltung von Audioformaten.
Verwaltung von Konfigurationen.
Bereitstellung einer einheitlichen internen API.

Der Core soll möglichst unabhängig von PipeWire und Netzwerkprotokollen bleiben.

3.2 Linux Audio Backend

Diese Komponente enthält die Linux-spezifische Integration.

Aufgaben:

PipeWire-Anbindung.
WirePlumber-Integration, soweit erforderlich.
Geräteerkennung.
Verwaltung virtueller Geräte.
Verwaltung des Audio-Graphen.
Audioverbindungen.
Überwachung des Systemzustands.
Wiederherstellung nach Änderungen oder Ausfällen.

Alle direkten PipeWire-Abhängigkeiten sollen innerhalb dieser Komponente gekapselt werden.

3.3 Network Audio Manager

Zentrale Verwaltung sämtlicher Netzwerk-Audiofunktionen.

Aufgaben:

Verwaltung von Netzwerk-Sendern.
Verwaltung von Netzwerk-Empfängern.
Verwaltung aktiver Streams.
Verwaltung von Netzwerkgeräten.
Zuordnung von Streams zu Audiobussen.
Verbindungsüberwachung.
Wiederverbindung.
Überwachung der Übertragungsqualität.
Verwaltung von Netzwerkparametern.

Die Netzwerkverwaltung muss unabhängig von einem bestimmten Übertragungsprotokoll funktionieren.

3.4 Protocol Adapter

Jedes Netzwerkprotokoll erhält eine eigene Rust-Implementierung beziehungsweise einen gekapselten Adapter.

Geplante Protokolle:

VBAN.
ROC Streaming.
RTP.
Optional später ein eigenes Netzwerkprotokoll.

Alle Adapter verwenden eine gemeinsame interne Schnittstelle.

Dadurch kann der Network Audio Manager sämtliche Protokolle einheitlich verwalten.

3.5 Configuration Manager

Zentrale Verwaltung sämtlicher Anwendungseinstellungen.

Aufgaben:

Laden und Speichern von Konfigurationen.
Profilverwaltung.
Versionierung.
Import und Export.
Validierung von Einstellungen.
Wiederherstellung gespeicherter Zustände.
Verwaltung von Netzwerk- und Audiokonfigurationen.
4. Plattformunabhängigkeit vorbereiten

Obwohl zunächst ausschließlich Linux unterstützt wird, soll die Architektur spätere Erweiterungen ermöglichen.

Dabei gilt:

Keine Windows- oder macOS-Implementierung im ersten Entwicklungsumfang.

Die Trennung erfolgt über klar definierte Schnittstellen.

4.1 Plattformneutraler Core

Der Core darf keine direkten Abhängigkeiten zu PipeWire oder anderen Linux-spezifischen Bibliotheken enthalten.

Er verwaltet ausschließlich die anwendungsinternen Audio- und Routing-Strukturen.

4.2 Plattformabhängige Implementierungen

Für Linux wird zunächst ausschließlich ein PipeWire-Backend implementiert.

Später könnten weitere Backends ergänzt werden:

Windows: WASAPI.
macOS: CoreAudio.

Diese Erweiterungen müssen den bestehenden Core nicht verändern.

4.3 Plattformübergreifende Konfiguration

Das Konfigurationsformat soll möglichst unabhängig vom Betriebssystem sein.

Plattformspezifische Einstellungen werden in separaten Bereichen gespeichert.

Beim Import einer Konfiguration auf einer anderen Plattform sollen nicht unterstützte Funktionen erkannt und entsprechend behandelt werden.

4.4 Keine vorzeitige Abstraktion

Die Architektur soll nicht durch hypothetische zukünftige Anforderungen unnötig komplex werden.

Abstrahiert werden nur Bereiche, bei denen eine tatsächliche Trennung sinnvoll ist:

Audio-Backend.
Netzwerkprotokolle.
Konfigurationsverwaltung.
Plattformabhängige Systemfunktionen.
5. Erweiterte Audioverwaltung
5.1 Geräteverwaltung
Erkennung aller lokalen Audiogeräte.
Verwaltung virtueller Audiogeräte.
Übersicht verfügbarer Ein- und Ausgänge.
Kanalverwaltung.
Geräteaktivierung und -deaktivierung.
Standardgeräte festlegen.
Erkennung neu angeschlossener Geräte.
Erkennung entfernter Geräte.
5.2 Erweitertes Routing
Übersicht aller Audioquellen.
Übersicht aller Audioziele.
Erstellung und Entfernung von Audioverbindungen.
Zuordnung zu mehreren Audiobussen.
Verwaltung von Kanalzuordnungen.
Erkennung ungültiger Verbindungen.
Überwachung des Audio-Graphen.

Die bestehende Mixer-Funktionalität bleibt erhalten.

5.3 Virtuelle Audiogeräte

Virtuelle Audiogeräte müssen für normale Linux-Anwendungen als reguläre Audio-Ein- und Ausgänge verfügbar sein.

Die Verwaltung soll folgende Möglichkeiten bieten:

Virtuelle Eingänge erstellen.
Virtuelle Ausgänge erstellen.
Geräte umbenennen.
Geräte konfigurieren.
Geräte deaktivieren.
Geräte entfernen.
Geräte bestimmten Audiobussen zuordnen.
6. Netzwerk-Audioverwaltung
6.1 Allgemeine Netzwerkverwaltung
Erkennung lokaler Netzwerkadapter.
Erkennung verfügbarer Netzwerkadressen.
Verwaltung aktiver Netzwerkverbindungen.
Übersicht aller Netzwerkstreams.
Manuelles Hinzufügen von Netzwerkgeräten.
Verwaltung bekannter Netzwerkgeräte.
Überwachung aktiver Verbindungen.
6.2 Netzwerk-Sender

Jeder interne Audiobus beziehungsweise jede geeignete Audioquelle soll als Netzwerkstream bereitgestellt werden können.

Einstellungen:

Streamname.
Audioquelle.
Übertragungsprotokoll.
Ziel-IP-Adresse.
Netzwerkport.
Abtastrate.
Audioformat.
Kanalanzahl.
Übertragungsparameter.
Aktivierungsstatus.

Mehrere unabhängige Sender müssen parallel funktionieren.

6.3 Netzwerk-Empfänger

Eingehende Netzwerkstreams sollen als interne Audioquellen verfügbar gemacht werden.

Einstellungen:

Netzwerkprotokoll.
Senderadresse.
Netzwerkport.
Streamname.
Audioformat.
Kanalanzahl.
Latenzparameter.
Ziel-Audiobus.
Automatische Wiederverbindung.
6.4 Stream-Überwachung

Jeder Stream erhält eine eigene Statusverwaltung.

Anzuzeigen sind:

Streamname.
Protokoll.
Senderadresse.
Empfängeradresse.
Verbindungsstatus.
Abtastrate.
Kanalanzahl.
Datenrate.
Paketverluste, sofern verfügbar.
Latenz, sofern messbar.
Fehlerzustand.

Streams müssen unabhängig voneinander verwaltet werden können.

7. Netzwerkprotokolle
7.1 VBAN

VBAN ist ein wichtiges Ziel für die spätere Kompatibilität mit Voicemeeter.

Funktionen:

VBAN-Sender.
VBAN-Empfänger.
Mehrere gleichzeitige Streams.
Verwaltung von Streamnamen.
Konfiguration von IP-Adressen und Ports.
Unterstützung der verfügbaren Audiokanäle und Formate.
Integration in die interne Routing-Engine.

Die vorhandenen PipeWire-VBAN-Module sollen zunächst untersucht werden.

Wenn diese die Anforderungen nicht vollständig erfüllen, wird ein eigener VBAN-Adapter in Rust entwickelt.

Die Kompatibilität mit Voicemeeter muss durch praktische Tests in beide Übertragungsrichtungen nachgewiesen werden.

7.2 ROC Streaming

ROC wird als zusätzliche Übertragungsmöglichkeit integriert.

Ziele:

Robuste Netzwerk-Audioübertragung.
Niedrige und konfigurierbare Latenz.
Umgang mit Paketverlusten.
Synchronisierung.
Integration in den Network Audio Manager.
7.3 RTP

RTP wird als zusätzliche standardisierte Übertragungsmöglichkeit vorgesehen.

Ziele:

Kompatibilität mit RTP-fähigen Systemen.
Unicast-Unterstützung.
Optional Multicast.
Integration in die einheitliche Stream-Verwaltung.
7.4 Eigenes Netzwerkprotokoll

Ein eigenes Protokoll ist zunächst nicht Bestandteil der Implementierung.

Die Architektur soll eine spätere Integration ermöglichen.

8. Konfigurations- und Profilverwaltung

Alle wichtigen Audio- und Netzwerkeinstellungen müssen dauerhaft gespeichert werden.

8.1 Profile

Ein Profil enthält:

Audio-Routing.
Virtuelle Audiogeräte.
Kanalzuordnungen.
Netzwerk-Sender.
Netzwerk-Empfänger.
Netzwerkprotokolle.
Stream-Konfigurationen.
Audioeinstellungen.
8.2 Profilfunktionen
Profile erstellen.
Profile bearbeiten.
Profile duplizieren.
Profile löschen.
Profile exportieren.
Profile importieren.
Profile automatisch laden.
Standardprofil festlegen.
8.3 Konfigurationsformat

TOML oder JSON können als Grundlage verwendet werden.

Das endgültige Format soll:

Versioniert sein.
Erweiterbar sein.
Dokumentiert sein.
Plattformunabhängig sein.
Unbekannte zukünftige Felder möglichst tolerieren.
Backend-spezifische Einstellungen getrennt behandeln.
9. Stabilität und Fehlerbehandlung

Die Anwendung muss auch bei Audio- und Netzwerkfehlern stabil bleiben.

Zu berücksichtigen sind:

Neustart von PipeWire.
Neustart von WirePlumber.
Entfernung lokaler Audiogeräte.
Verlust einer Netzwerkverbindung.
Neustart eines entfernten Systems.
Änderung einer IP-Adresse.
Paketverluste.
Ungültige Stream-Konfigurationen.
Nicht unterstützte Audioformate.
Nicht erreichbare Netzwerkports.

Ein Fehler in einem Netzwerkstream darf nicht zum Absturz des gesamten Mixers führen.

Zeitkritische Audioverarbeitung muss von nicht zeitkritischen Verwaltungsaufgaben getrennt werden.

10. Sicherheit
Netzwerkkommunikation auf geeignete Schnittstellen begrenzen.
Unnötig geöffnete Netzwerkports vermeiden.
Eingehende Verbindungen kontrollieren.
Netzwerkgeräte nicht automatisch als vertrauenswürdig behandeln.
Protokollspezifische Sicherheitsmöglichkeiten berücksichtigen.
Vertrauliche Informationen nicht ungeschützt speichern.

Für ein späteres eigenes Netzwerkprotokoll sind Authentifizierung und Verschlüsselung von Beginn an einzuplanen.

11. Entwicklungsphasen
Phase 1 – Bestandsaufnahme und Architektur
Bestehenden Mixer analysieren.
Vorhandene Rust-Struktur untersuchen.
PipeWire-Integration analysieren.
Bestehende Audio-Routing-Funktionen dokumentieren.
Architektur der neuen Komponenten festlegen.
Interne Schnittstellen definieren.
Bibliotheken evaluieren.

Ergebnis: Technische Architektur und dokumentierte Schnittstellen.

Phase 2 – Core und Backend-Struktur
Core implementieren beziehungsweise erweitern.
PipeWire-Backend kapseln.
Audio-Geräteverwaltung integrieren.
Audioquellen und Audioziele abstrahieren.
Audioverbindungen verwalten.
Audiozustände überwachen.

Ergebnis: Erweiterbare Audio-Verwaltungsbasis.

Phase 3 – Konfigurationsverwaltung
Configuration Manager implementieren.
Konfigurationsformat festlegen.
Versionierung integrieren.
Profilverwaltung implementieren.
Import und Export ermöglichen.
Wiederherstellung von Konfigurationen testen.

Ergebnis: Persistente und erweiterbare Konfigurationsverwaltung.

Phase 4 – Network Audio Manager
Netzwerkverwaltung implementieren.
Senderverwaltung integrieren.
Empfängerverwaltung integrieren.
Stream-Verwaltung implementieren.
Statusüberwachung ergänzen.
Wiederverbindung implementieren.
Netzwerkstreams in das interne Routing integrieren.

Ergebnis: Protokollunabhängige Netzwerk-Audioverwaltung.

Phase 5 – VBAN
PipeWire-VBAN-Funktionalität evaluieren.
Erforderliche VBAN-Funktionen identifizieren.
VBAN-Sender integrieren.
VBAN-Empfänger integrieren.
Voicemeeter-Kompatibilität testen.
Mehrere parallele Streams testen.

Ergebnis: Funktionierende VBAN-Kompatibilität.

Phase 6 – ROC und RTP
ROC-Integration.
RTP-Integration.
Gemeinsame Schnittstellen testen.
Mehrere Protokolle parallel betreiben.
Latenz und Stabilität überprüfen.

Ergebnis: Erweiterbare Netzwerk-Audioinfrastruktur.

Phase 7 – Stabilität und Optimierung
Fehlerbehandlung.
Wiederherstellung nach Verbindungsabbrüchen.
Belastungstests.
Latenzmessungen.
Ressourcenverbrauch optimieren.
Audioqualität überprüfen.
Automatisierte Tests erweitern.

Ergebnis: Stabiler Linux-Audio- und Netzwerkbetrieb.

Phase 8 – Vorbereitung der GUI-Integration
Verwaltungs-API dokumentieren.
Schnittstellen stabilisieren.
Ereignisverwaltung bereitstellen.
Konfigurationszugriff ermöglichen.
Netzwerkstatus bereitstellen.
Geräte- und Stream-Verwaltung zugänglich machen.

Ergebnis: Vollständig nutzbare Backend-Funktionalität für die separate GUI-Entwicklung.

12. Qualitätsanforderungen
Vollständige Implementierung in Rust.
Linux als einzige aktuelle Zielplattform.
PipeWire als primäres Audio-Backend.
Klare Trennung zwischen Core und Linux-Backend.
Klare Trennung zwischen Netzwerkverwaltung und Protokollen.
Keine blockierenden Operationen im Echtzeit-Audiopfad.
Keine unnötigen Speicherallokationen im Echtzeit-Audiopfad.
Fehlerisolation einzelner Netzwerkstreams.
Versionierte Konfigurationen.
Automatisierte Tests.
Dokumentierte interne Schnittstellen.
Erweiterbarkeit ohne grundlegende Architekturänderungen.
13. Definition of Done

Die Erweiterung gilt als erfolgreich umgesetzt, wenn:

Der vorhandene Mixer unverändert weiter funktioniert.
Die neue Audio-Verwaltungslogik vollständig integriert ist.
Virtuelle Audiogeräte verwaltet werden können.
Erweiterte Routing-Funktionen verfügbar sind.
Netzwerk-Sender erstellt werden können.
Netzwerk-Empfänger erstellt werden können.
Mehrere Netzwerkstreams parallel funktionieren.
Netzwerkstreams internen Audiobussen zugeordnet werden können.
VBAN-Kommunikation mit Voicemeeter in beide Richtungen funktioniert.
Weitere Protokolle über Adapter integriert werden können.
Profile gespeichert und wiederhergestellt werden können.
Netzwerkfehler den Mixer nicht zum Absturz bringen.
Die Verwaltungsfunktionen unabhängig von der GUI funktionieren.
Eine dokumentierte Schnittstelle für die spätere GUI-Integration vorhanden ist.
14. Langfristige Erweiterungsmöglichkeiten

Diese Funktionen sind ausdrücklich nicht Bestandteil der ersten Linux-Implementierung.

Die Architektur soll jedoch spätere Erweiterungen ermöglichen:

Windows-Unterstützung über WASAPI.
macOS-Unterstützung über CoreAudio.
Plattformübergreifende Audio-Routing-Konfigurationen.
Weitere Netzwerkprotokolle.
Eigenes Netzwerk-Audioprotokoll.
Netzwerkgeräteerkennung über mehrere Subnetze.
Erweiterte Synchronisierung mehrerer Systeme.
Erweiterte Audioverarbeitung.
Zentrale Verwaltung mehrerer Audio-Systeme.
Grundprinzip der Architektur

Eine in Rust entwickelte, modulare Audio-Routing-Engine mit PipeWire als Linux-Backend, einer unabhängigen Netzwerkverwaltung und austauschbaren Protokolladaptern.

Linux steht vollständig im Mittelpunkt der ersten Entwicklungsphase. Die spätere Erweiterbarkeit auf andere Betriebssysteme wird durch saubere Schnittstellen ermöglicht, ohne die erste Implementierung unnötig zu verkomplizieren.