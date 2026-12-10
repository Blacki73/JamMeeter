//! Läuft das Programm als Flatpak? Die Sandbox setzt `FLATPAK_ID` (die App-ID,
//! z. B. `io.github.Blacki73.JamMeeter`).

/// Die App-ID, wenn das Programm in einer Flatpak-Sandbox läuft.
pub fn app_id() -> Option<String> {
    std::env::var("FLATPAK_ID").ok().filter(|id| !id.is_empty())
}
