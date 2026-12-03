#!/bin/bash
# Phase 0 (a)+(b): pw_filter + virtuelle Geräte gegen einen privaten PipeWire-Daemon.
# Pfad: App (pw-play) → lm.spike.sink → Monitor → lm.spike.engine (−6 dB) → lm.spike.mic → pw-record
# Aufruf aus dem Repo-Wurzelverzeichnis:
#   cargo build --release --manifest-path spikes/Cargo.toml
#   scripts/with-test-daemon.sh spikes/run-filter-spike.sh [target-dir]
set -u
T=${1:-spikes/target}/release
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
python3 - "$W/tone.wav" <<'PY'
import math, struct, sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(2); w.setsampwidth(2); w.setframerate(48000)
w.writeframes(b"".join(struct.pack("<hh", int(0.5*32767*math.sin(2*math.pi*1000*i/48000)),
                                   int(0.25*32767*math.sin(2*math.pi*1000*i/48000))) for i in range(48000*15)))
PY
"$T/filter" 8 & FP=$!
sleep 1
pw-play "$W/tone.wav" & PP=$!
pw-record --channels 2 --format s16 "$W/mic.wav" & RP=$!
sleep 1
pw-link pw-play:output_FL lm.spike.sink:playback_FL
pw-link pw-play:output_FR lm.spike.sink:playback_FR
pw-link lm.spike.sink:monitor_FL lm.spike.engine:strip.1.FL
pw-link lm.spike.sink:monitor_FR lm.spike.engine:strip.1.FR
pw-link lm.spike.engine:bus.b1.FL lm.spike.mic:input_FL
pw-link lm.spike.engine:bus.b1.FR lm.spike.mic:input_FR
pw-link lm.spike.mic:capture_FL pw-record:input_FL
pw-link lm.spike.mic:capture_FR pw-record:input_FR
sleep 2.5   # filter fügt nach 3 s strip.2.* hinzu
pw-link lm.spike.sink:monitor_FL lm.spike.engine:strip.2.FL
pw-link lm.spike.sink:monitor_FR lm.spike.engine:strip.2.FR
wait $FP; sleep 0.3; kill $RP $PP 2>/dev/null; wait $RP 2>/dev/null
echo "lm.*-Nodes nach Exit: $(pw-cli ls Node | grep -c '"lm\.')"
python3 - "$W/mic.wav" <<'PY'
import math, struct, sys, wave
w = wave.open(sys.argv[1]); n = w.getnframes(); r = w.getframerate()
d = struct.unpack("<%dh" % (n*2), w.readframes(n))
db = lambda v: 20*math.log10(max(v, 1e-9))
for t in range(n // r):
    s = d[t*r*2:(t+1)*r*2]
    print("Aufnahme s%d  L %7.2f  R %7.2f dBFS" % (t, db(max(map(abs, s[0::2]))/32768), db(max(map(abs, s[1::2]))/32768)))
PY
