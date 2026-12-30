<img src="../../Assets/Logo.svg" alt="JAM|Meeter" height="40">

# Netzwerk-Audio (VBAN)

[English](../Network.md) | **Deutsch**

JAMMeeter kann Ton über das lokale Netzwerk **senden** und **empfangen**. Dafür nutzt es VBAN,
das Netzwerkprotokoll von Voicemeeter. Gegenstellen können ein zweiter Rechner mit JAMMeeter,
ein Windows-Rechner mit Voicemeeter oder ein anderes VBAN-Programm sein.

Die Funktion ist **ab Werk aus**. Solange sie aus ist, öffnet JAMMeeter keinen Netzwerk-Port
und lädt nichts.

> **Nur fürs eigene Netz.** VBAN ist unverschlüsselt und kennt keine Anmeldung. Jeder im selben
> Netz kann mithören, was gesendet wird, und an einen offenen Empfänger senden. Über das Internet
> sollte VBAN nicht laufen.

## Einschalten

**⚙** (Titelleiste) öffnet die Einstellungen. Links stehen die Seiten **Audio** und
**Netzwerk (VBAN)**; ein Rechtsklick auf **NET** in einem Bus öffnet gleich die Netzwerkseite. Hinter
dem Tab steht **ON**, solange Netzwerk-Audio an ist, und ein roter Punkt bei einer offenen Meldung.

- Der Schalter oben rechts schaltet Netzwerk-Audio an oder aus.
- Der Schalter gilt für **alle Profile**.
- Die Sender und Empfänger selbst gehören zum **Profil**. Ein anderes Profil kann andere Ziele
  haben.

## Senden

Jeder Ausgang (A1, A2 …, B1 …) kann zusätzlich zu seinem Gerät ins Netzwerk senden.

1. **+ SENDEN** legt einen Sender an.
2. Links den Bus wählen.
3. **Streamname** eintragen. Unter diesem Namen findet die Gegenstelle den Stream (Voicemeeter:
   „Stream Name“).
   - 1–16 Zeichen, keine Umlaute.
   - Vorgabe ist `JAM-<Bus>`, z. B. `JAM-A1` (bis Version 0.13.1 `LM-<Bus>`; vorhandene Sender behalten ihren Namen).
4. **IP-Adresse** des Zielrechners eintragen, z. B. `192.168.1.20`.
   - Rechnernamen gehen nicht, nur Adressen.
   - Eine Broadcast-Adresse wie `192.168.1.255` sendet an alle Rechner im Netz.
5. **Port**: Vorgabe ist 6980, der übliche VBAN-Port.

Textfelder übernimmt JAMMeeter erst mit **Enter**. Bis dahin ist das Feld amber umrandet, und
daneben steht „Enter übernimmt“. Auswahllisten und Haken wirken sofort.

Weitere Einstellungen:

| Einstellung | Bedeutung |
|---|---|
| Format (16 bit, 24 bit, 32 float) | Auflösung im Netz. 16 bit braucht die halbe Datenmenge und reicht zum Hören; 24 bit für Aufnahmen. Nach einem Wechsel muss ein PipeWire-Empfänger auf der Gegenseite einmal neu starten, außer dort ist **Formatwechsel abfangen** an (siehe [Empfangen](#empfangen)). |
| an | Sender an/aus, ohne ihn zu löschen |
| × | Sender löschen |

Der Stream hat das Kanalformat des Busses (Stereo, 5.1 …) und läuft mit 48 kHz.

Rechts steht der Zustand:

| Anzeige | Bedeutung |
|---|---|
| sendet | Der Sender läuft. |
| Adresse fehlt | Es fehlt noch die IP-Adresse. |
| aus | Der Sender oder Netzwerk-Audio ist ausgeschaltet. |
| läuft nicht | Der Sender sollte laufen, konnte aber nicht geladen werden (Meldung oben im Abschnitt). |

### NET-Knopf im Bus

Solange Netzwerk-Audio eingeschaltet ist, zeigt ein Bus mit Sender unten in einer eigenen Zeile
unter **UPMIX** und **M** den Knopf **NET** (die anderen Busse halten diese Zeile frei, damit alle
Fader auf einer Höhe bleiben):

- **Amber:** Der Bus sendet gerade.
- **Grau:** Die Sender sind aus, oder es fehlt eine Adresse.
- **Klick:** Alle Sender dieses Busses an oder aus.
- **Rechtsklick:** öffnet die Einstellungen.
- Der Tooltip zeigt die Ziele (Streamname → Adresse:Port).

Busse ohne Sender haben keinen NET-Knopf; bei ausgeschaltetem Netzwerk-Audio zeigt ihn kein Bus.

## Empfangen

Ab Werk gibt es einen Empfänger auf **UDP-Port 6980**. Sobald Netzwerk-Audio eingeschaltet ist,
nimmt er jeden VBAN-Stream an, der an diesen Rechner gesendet wird.

| Einstellung | Bedeutung |
|---|---|
| UDP-Port | Port, auf dem empfangen wird (Enter übernimmt). Pro Port gibt es einen Empfänger. |
| Puffer | Puffer gegen ungleichmäßig ankommende Pakete. So viel später kommt der Ton an. Im kabelgebundenen Netz reichen 20–50 ms, im WLAN eher 100 ms oder mehr. |
| an / × | Empfänger an/aus bzw. löschen |
| Formatwechsel abfangen | siehe unten. Standard: aus. |
| + EMPFÄNGER | weiterer Empfänger auf dem nächsten freien Port |

**Formatwechsel abfangen:** Der VBAN-Empfänger von PipeWire, den
JAMMeeter benutzt, merkt sich das Format (16 bit, 24 bit, float) eines Streams beim ersten Paket.
Stellt der Sender danach um, kommt lautes, stotterndes Rauschen an. Ist der Haken gesetzt, nimmt
JAMMeeter die Pakete auf diesem Port selbst an, prüft bei jedem Paket das Format und startet bei
einem Wechsel nur den Empfang dieses einen Streams neu:

- Der Ton setzt für einen Moment aus und kommt dann im neuen Format zurück, ohne Rauschen. Der
  Kanal, der den Stream benutzt, verbindet sich von selbst wieder.
- Das gilt für jeden Sender (JAMMeeter, Voicemeeter, andere), auch für einen Wechsel der
  Kanalzahl oder der Abtastrate.
- Zusätzliche Verzögerung: gemessen etwa 0,02 ms pro Paket, höchstens 0,1 ms. Das ist neben dem
  Puffer (Standard 50 ms) nicht zu merken.
- Nur Audio-Streams (PCM) werden angenommen; VBAN-MIDI, -Text und andere Codecs werden auf diesem
  Port ignoriert. Höchstens 32 verschiedene Streams pro Empfänger.
- Ist der Port schon von einem anderen Programm belegt, erscheint eine rote Meldung.

Unter **EINGEHENDE STREAMS** stehen die Streams, die gerade ankommen, mit Kanalzahl. Dahinter steht,
welcher Kanal sie benutzt.

### Einen Stream in den Mixer holen

Ein ankommender Stream ist ein Gerät wie ein Mikrofon:

1. Neben **Hardware** auf **+** klicken (neuer Hardware-Kanal).
2. In der Geräteauswahl des Kanals den Stream wählen, z. B. **VBAN: Wohnzimmer von 192.168.1.20**.
3. Den Kanal wie jeden anderen auf A1 … B2 leiten und mit Gate, EQ usw. bearbeiten.

Hinweise:

- Das Kanalformat springt dabei auf **Auto** („A Stereo“, „A 5.1“). VBAN überträgt nur die Zahl der
  Kanäle; Auto passt den Kanal daran an.
- Der Kanal merkt sich den Stream an **Streamname und Absenderadresse**. Startet der Sender neu,
  ist der Stream wieder im selben Kanal.
- Kommt der Stream nicht mehr an, wird der Kanal grau („Nicht verbunden“) und läuft weiter, sobald
  der Stream zurück ist.
- JAMMeeter verbindet einen ankommenden Stream **nie von selbst**. Ein fremder Absender im Netz
  erscheint nur in der Liste.
- Leite einen Kanal nicht auf den Bus, der genau diesen Stream sendet. Sonst entsteht eine
  Rückkopplungsschleife.

## Firewall

Der **Empfänger** braucht eingehende UDP-Pakete auf seinem Port (6980). Bei aktiver Firewall
z. B.:

```sh
sudo ufw allow 6980/udp            # Ubuntu (ufw)
sudo firewall-cmd --add-port=6980/udp --permanent && sudo firewall-cmd --reload   # Fedora
```

Fürs **Senden** ist meist nichts nötig. Am Zielrechner muss der Port aber offen sein; bei
Voicemeeter muss dort die Windows-Firewall VBAN durchlassen.

## Mit Voicemeeter

- **Von Voicemeeter zu JAMMeeter:**
  - In Voicemeeter unter **VBAN** einen Outgoing Stream anlegen: IP dieses Rechners, Port 6980,
    Stream-Name frei wählen.
  - In JAMMeeter erscheint er unter EINGEHENDE STREAMS und in der Geräteauswahl.
- **Von JAMMeeter zu Voicemeeter:**
  - In JAMMeeter einen Sender mit der IP des Windows-Rechners anlegen.
  - In Voicemeeter einen Incoming Stream mit demselben Stream-Namen und der IP dieses Rechners
    anlegen.
- Fernsteuerung von Voicemeeter über VBAN (VBAN-Text) und MIDI über VBAN unterstützt JAMMeeter
  nicht, nur Ton.

Die Zusammenarbeit mit Voicemeeter ist noch nicht an echten Geräten geprüft.

## Wenn etwas nicht geht

| Problem | Ursache / Abhilfe |
|---|---|
| Rote Meldung „Port … lässt sich nicht öffnen“ (mit Formatwechsel abfangen) | Ein anderes Programm empfängt schon auf diesem Port. Es beenden oder einen anderen Port wählen. |
| Rote Meldung „… konnte nicht geladen werden“ | PipeWire ohne VBAN-Module. Sie liegen bei Debian/Ubuntu im Paket `libpipewire-0.3-modules` (kommt mit `pipewire`); sehr alte PipeWire-Versionen haben sie noch nicht. |
| Hinweis „Another program also receives VBAN“ | Ein anderes Programm (oder eine eigene PipeWire-Konfiguration) empfängt ebenfalls VBAN. Laufen zwei Empfänger auf demselben Port, bekommt nur einer die Pakete. Den anderen abschalten oder hier einen anderen Port wählen. |
| Stream erscheint nicht | Netzwerk-Audio an? Empfänger „empfängt“? Firewall offen? Sendet die Gegenstelle an die richtige Adresse und den richtigen Port? |
| Aussetzer, Knacken | Puffer erhöhen, besonders im WLAN. |
| Lautes Rauschen, nachdem der Sender das Format (16/24 bit, float) geändert hat | Der Empfänger von PipeWire, also auch JAMMeeter, behält das Format, mit dem der Stream zuerst ankam. Dauerhaft: am Empfänger **Catch format changes** einschalten. Sonst den Empfänger einmal aus- und einschalten (Haken „on“) und vor einem Formatwechsel die Lautstärke des Kanals am Empfänger herunterziehen. |
| Ton etwas zu hoch/tief in den ersten Sekunden | Der Empfänger gleicht die Uhren beider Rechner an; nach wenigen Sekunden ist das vorbei. |
