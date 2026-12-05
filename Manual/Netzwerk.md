# Netzwerk-Audio (VBAN)

LinuxMeeter kann Ton über das lokale Netzwerk **senden** und **empfangen**. Dafür nutzt es VBAN,
das Netzwerkprotokoll von Voicemeeter. Gegenstellen können ein zweiter Rechner mit LinuxMeeter,
ein Windows-Rechner mit Voicemeeter oder ein anderes VBAN-Programm sein.

Die Funktion ist **ab Werk aus**. Solange sie aus ist, öffnet LinuxMeeter keinen Netzwerk-Port
und lädt nichts.

> **Nur fürs eigene Netz.** VBAN ist unverschlüsselt und kennt keine Anmeldung. Jeder im selben
> Netz kann mithören, was gesendet wird, und an einen offenen Empfänger senden. Über das Internet
> sollte VBAN nicht laufen.

## Einschalten

**⚙** (Titelleiste) öffnet die Einstellungen. Links stehen die Seiten **Audio** und
**Network (VBAN)**; ein Rechtsklick auf **NET** in einem Bus öffnet gleich die Netzwerkseite. Hinter
dem Tab steht **ON**, solange Netzwerk-Audio an ist, und ein roter Punkt bei einer offenen Meldung.

- Der Schalter oben rechts schaltet Netzwerk-Audio an oder aus.
- Der Schalter gilt für **alle Profile**.
- Die Sender und Empfänger selbst gehören zum **Profil**. Ein anderes Profil kann andere Ziele
  haben.

## Senden

Jeder Ausgang (A1, A2 …, B1 …) kann zusätzlich zu seinem Gerät ins Netzwerk senden.

1. **+ SEND** legt einen Sender an.
2. Links den Bus wählen.
3. **Streamname** eintragen. Unter diesem Namen findet die Gegenstelle den Stream (Voicemeeter:
   „Stream Name“).
   - 1–16 Zeichen, keine Umlaute.
   - Vorgabe ist `LM-<Bus>`, z. B. `LM-A1`.
4. **IP-Adresse** des Zielrechners eintragen, z. B. `192.168.1.20`.
   - Rechnernamen gehen nicht, nur Adressen.
   - Eine Broadcast-Adresse wie `192.168.1.255` sendet an alle Rechner im Netz.
5. **Port**: Vorgabe ist 6980, der übliche VBAN-Port.

Textfelder übernimmt LinuxMeeter erst mit **Enter**. Bis dahin ist das Feld amber umrandet, und
daneben steht „Enter applies“. Auswahllisten und Haken wirken sofort.

Weitere Einstellungen:

| Einstellung | Bedeutung |
|---|---|
| Format (16 bit, 24 bit, 32 float) | Auflösung im Netz. 16 bit braucht die halbe Datenmenge und reicht zum Hören; 24 bit für Aufnahmen. Nach einem Wechsel muss ein PipeWire-Empfänger auf der Gegenseite einmal neu starten (siehe „Wenn etwas nicht geht“). |
| on | Sender an/aus, ohne ihn zu löschen |
| × | Sender löschen |

Der Stream hat das Kanalformat des Busses (Stereo, 5.1 …) und läuft mit 48 kHz.

Rechts steht der Zustand:

| Anzeige | Bedeutung |
|---|---|
| sending | Der Sender läuft. |
| needs an address | Es fehlt noch die IP-Adresse. |
| off | Der Sender oder Netzwerk-Audio ist ausgeschaltet. |
| not running | Der Sender sollte laufen, konnte aber nicht geladen werden (Meldung oben im Abschnitt). |

### NET-Knopf im Bus

Ein Bus mit Sender zeigt unten zwischen **UPMIX** und **M** den Knopf **NET**:

- **Amber:** Der Bus sendet gerade.
- **Grau:** Die Sender sind aus, es fehlt eine Adresse, oder Netzwerk-Audio ist ausgeschaltet.
- **Klick:** Alle Sender dieses Busses an oder aus.
- **Rechtsklick:** öffnet die Einstellungen.
- Der Tooltip zeigt die Ziele (Streamname → Adresse:Port).

Busse ohne Sender haben keinen NET-Knopf.

## Empfangen

Ab Werk gibt es einen Empfänger auf **UDP-Port 6980**. Sobald Netzwerk-Audio eingeschaltet ist,
nimmt er jeden VBAN-Stream an, der an diesen Rechner gesendet wird.

| Einstellung | Bedeutung |
|---|---|
| UDP port | Port, auf dem empfangen wird (Enter übernimmt). Pro Port gibt es einen Empfänger. |
| buffer | Puffer gegen ungleichmäßig ankommende Pakete. So viel später kommt der Ton an. Im kabelgebundenen Netz reichen 20–50 ms, im WLAN eher 100 ms oder mehr. |
| on / × | Empfänger an/aus bzw. löschen |
| + RECEIVER | weiterer Empfänger auf dem nächsten freien Port |

Unter **INCOMING STREAMS** stehen die Streams, die gerade ankommen, mit Kanalzahl. Dahinter steht,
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
- LinuxMeeter verbindet einen ankommenden Stream **nie von selbst**. Ein fremder Absender im Netz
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

- **Von Voicemeeter zu LinuxMeeter:**
  - In Voicemeeter unter **VBAN** einen Outgoing Stream anlegen: IP dieses Rechners, Port 6980,
    Stream-Name frei wählen.
  - In LinuxMeeter erscheint er unter INCOMING STREAMS und in der Geräteauswahl.
- **Von LinuxMeeter zu Voicemeeter:**
  - In LinuxMeeter einen Sender mit der IP des Windows-Rechners anlegen.
  - In Voicemeeter einen Incoming Stream mit demselben Stream-Namen und der IP dieses Rechners
    anlegen.
- Fernsteuerung von Voicemeeter über VBAN (VBAN-Text) und MIDI über VBAN unterstützt LinuxMeeter
  nicht, nur Ton.

Die Zusammenarbeit mit Voicemeeter ist noch nicht an echten Geräten geprüft.

## Wenn etwas nicht geht

| Problem | Ursache / Abhilfe |
|---|---|
| Rote Meldung „… konnte nicht geladen werden“ | PipeWire ohne VBAN-Module. Sie liegen bei Debian/Ubuntu im Paket `libpipewire-0.3-modules` (kommt mit `pipewire`); sehr alte PipeWire-Versionen haben sie noch nicht. |
| Hinweis „Another program also receives VBAN“ | Ein anderes Programm (oder eine eigene PipeWire-Konfiguration) empfängt ebenfalls VBAN. Laufen zwei Empfänger auf demselben Port, bekommt nur einer die Pakete. Den anderen abschalten oder hier einen anderen Port wählen. |
| Stream erscheint nicht | Netzwerk-Audio an? Empfänger „listening“? Firewall offen? Sendet die Gegenstelle an die richtige Adresse und den richtigen Port? |
| Aussetzer, Knacken | Puffer erhöhen (buffer), besonders im WLAN. |
| Lautes Rauschen, nachdem der Sender das Format (16/24 bit, float) geändert hat | Der Empfänger von PipeWire, also auch LinuxMeeter, behält das Format, mit dem der Stream zuerst ankam. Am Empfänger den Empfänger einmal aus- und einschalten (Haken „on“). Vor einem Formatwechsel am besten die Lautstärke des Kanals am Empfänger herunterziehen. |
| Ton etwas zu hoch/tief in den ersten Sekunden | Der Empfänger gleicht die Uhren beider Rechner an; nach wenigen Sekunden ist das vorbei. |
