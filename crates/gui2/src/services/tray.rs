//! Symbol im Infobereich (Tray) über StatusNotifierItem (D-Bus, `ksni`).
//!
//! Das verstehen KDE Plasma, Cinnamon (xapp-sn-watcher) und GNOME mit der
//! Erweiterung „AppIndicator and KStatusNotifierItem Support“ (bei Ubuntu ab
//! Werk an). Gibt es keinen Infobereich, meldet `start` das als
//! `TrayEvent::Failed`; die App versteckt das Fenster dann nie, sonst wäre sie
//! nicht mehr erreichbar.
//!
//! Klicks und Menü laufen über einen broadcast-Kanal in die iced-Subscription
//! (`App::subscription`). Der Stand (angemeldet, gescheitert, Infobereich weg)
//! steht in `status()`; die App fragt ihn im 33-ms-Takt ab, damit kein
//! Ergebnis verloren geht, das vor dem Abonnieren eintraf.

use std::sync::{Mutex, OnceLock};

use ksni::blocking::{Handle, TrayMethods};
use lm_i18n::tr;
use tokio::sync::broadcast;

#[derive(Debug, Clone, PartialEq)]
pub enum TrayEvent {
    /// Linksklick: Fenster zeigen bzw. verstecken.
    Toggle,
    /// Menü „Fenster anzeigen“.
    Show,
    /// Menü „Fenster verstecken“.
    Hide,
    /// Menü „Effekt-Umschalter“: eigenes Fenster öffnen.
    Switcher,
    /// Menü „Beenden“.
    Quit,
}

/// Stand des Symbols für die Oberfläche.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum TrayStatus {
    #[default]
    Off,
    Starting,
    Ready,
    Failed(String),
}

impl TrayStatus {
    pub fn is_ready(&self) -> bool {
        *self == TrayStatus::Ready
    }
}

static STATUS: Mutex<TrayStatus> = Mutex::new(TrayStatus::Off);

fn set_status(s: TrayStatus) {
    if let Ok(mut st) = STATUS.lock() {
        *st = s;
    }
}

/// Aktueller Stand des Symbols.
pub fn status() -> TrayStatus {
    STATUS.lock().map(|s| s.clone()).unwrap_or_default()
}

fn channel() -> &'static broadcast::Sender<TrayEvent> {
    static TX: OnceLock<broadcast::Sender<TrayEvent>> = OnceLock::new();
    TX.get_or_init(|| broadcast::channel(32).0)
}

fn send(event: TrayEvent) {
    let _ = channel().send(event);
}

pub fn events() -> broadcast::Receiver<TrayEvent> {
    channel().subscribe()
}

static HANDLE: Mutex<Option<Handle<JamTray>>> = Mutex::new(None);

/// Aussehen des Symbols (Seite „Oberfläche“, `window.json` `tray_icon`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconStyle {
    /// Das Programmsymbol in Farbe.
    #[default]
    Color,
    /// Einfarbig hell: für dunkle Leisten (dunkle System-Themes).
    MonoLight,
    /// Einfarbig dunkel: für helle Leisten (helle System-Themes).
    MonoDark,
}

impl IconStyle {
    pub const ALL: [IconStyle; 3] = [IconStyle::Color, IconStyle::MonoLight, IconStyle::MonoDark];
}

impl std::fmt::Display for IconStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            IconStyle::Color => tr!("Colored"),
            IconStyle::MonoLight => tr!("Monochrome light (for dark panels)"),
            IconStyle::MonoDark => tr!("Monochrome dark (for light panels)"),
        })
    }
}

struct JamTray {
    window_open: bool,
    style: IconStyle,
}

/// Symbol im gewählten Stil: `Assets/Taskicon.svg`, gerendert in den
/// üblichen Leistengrößen plus HiDPI; einmal je Stil.
fn icons_for(style: IconStyle) -> Vec<ksni::Icon> {
    static CACHE: [OnceLock<Vec<ksni::Icon>>; 3] =
        [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let i = IconStyle::ALL.iter().position(|s| *s == style).unwrap_or(0);
    CACHE[i].get_or_init(|| render_icons(style)).clone()
}

/// Größen der Symbole: die üblichen Leistenhöhen plus HiDPI.
const SIZES: [i32; 7] = [16, 22, 24, 32, 48, 64, 128];

/// Füllfarbe je Stil (hell/dunkel wie die symbolischen Symbole von
/// Adwaita/Breeze), `None` = das Orange der Vorlage.
fn fill(style: IconStyle) -> Option<&'static str> {
    match style {
        IconStyle::Color => None,
        IconStyle::MonoLight => Some("#f2f2f2"),
        IconStyle::MonoDark => Some("#2e3436"),
    }
}

fn render_icons(style: IconStyle) -> Vec<ksni::Icon> {
    use resvg::{tiny_skia, usvg};
    let mut svg = String::from_utf8_lossy(crate::brand::TASK_ICON).into_owned();
    if let Some(c) = fill(style) {
        svg = svg.replace(crate::brand::SVG_ORANGE, c);
    }
    let Ok(tree) = usvg::Tree::from_str(&svg, &usvg::Options::default()) else {
        tracing::warn!("tray icon: Taskicon.svg could not be read");
        return Vec::new();
    };
    let view = tree.size();
    SIZES
        .iter()
        .filter_map(|&size| {
            let mut pixmap = tiny_skia::Pixmap::new(size as u32, size as u32)?;
            // Eingepasst und zentriert (die Vorlage ist fast quadratisch).
            let scale = size as f32 / view.width().max(view.height());
            let (dx, dy) = (
                (size as f32 - view.width() * scale) / 2.0,
                (size as f32 - view.height() * scale) / 2.0,
            );
            resvg::render(
                &tree,
                tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy),
                &mut pixmap.as_mut(),
            );
            // StatusNotifierItem: ARGB in Netzwerk-Bytefolge, nicht vormultipliziert.
            let data = pixmap
                .pixels()
                .iter()
                .flat_map(|p| {
                    let c = p.demultiply();
                    [c.alpha(), c.red(), c.green(), c.blue()]
                })
                .collect();
            Some(ksni::Icon {
                width: size,
                height: size,
                data,
            })
        })
        .collect()
}

impl ksni::Tray for JamTray {
    fn id(&self) -> String {
        "jammeeter".into()
    }
    fn title(&self) -> String {
        "JAMMeeter".into()
    }
    fn category(&self) -> ksni::Category {
        ksni::Category::ApplicationStatus
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        icons_for(self.style)
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "JAMMeeter".into(),
            description: tr!("Click: show/hide window").into(),
            ..Default::default()
        }
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        send(TrayEvent::Toggle);
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        let window = if self.window_open {
            StandardItem {
                label: tr!("Hide window").into(),
                activate: Box::new(|_: &mut Self| send(TrayEvent::Hide)),
                ..Default::default()
            }
        } else {
            StandardItem {
                label: tr!("Show window").into(),
                activate: Box::new(|_: &mut Self| send(TrayEvent::Show)),
                ..Default::default()
            }
        };
        vec![
            window.into(),
            StandardItem {
                label: tr!("Effect switcher").into(),
                activate: Box::new(|_: &mut Self| send(TrayEvent::Switcher)),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: tr!("Quit").into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|_: &mut Self| send(TrayEvent::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }
    fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool {
        tracing::warn!("Infobereich nicht mehr erreichbar: {reason:?}");
        set_status(TrayStatus::Failed(
            tr!("The system tray can no longer be reached.").into(),
        ));
        true
    }
    fn watcher_online(&self) {
        set_status(TrayStatus::Ready);
    }
}

/// Text zu einem Anmeldefehler.
fn failure_text(e: &ksni::Error) -> String {
    match e {
        ksni::Error::Dbus(e) => tr!("No connection to the session bus (D-Bus): {error}", error = e),
        _ => tr!("No system tray found. On GNOME, enable the extension “AppIndicator and KStatusNotifierItem Support”.").into(),
    }
}

/// Symbol anmelden (eigener Thread, die Anmeldung wartet auf D-Bus). Ergebnis
/// in `status()`: `Ready` oder `Failed`.
pub fn start(window_open: bool, style: IconStyle) {
    set_status(TrayStatus::Starting);
    let _ = std::thread::Builder::new()
        .name("tray".into())
        .spawn(move || {
            if HANDLE.lock().map(|h| h.is_some()).unwrap_or(false) {
                set_status(TrayStatus::Ready);
                return;
            }
            // In der Flatpak-Sandbox darf das Programm keinen eigenen Busnamen
            // (org.kde.StatusNotifierItem-<pid>-<n>) besitzen; die Anmeldung beim
            // Watcher geht dann über den eindeutigen Verbindungsnamen.
            let sandboxed = crate::services::flatpak::app_id().is_some();
            match (JamTray { window_open, style })
                .disable_dbus_name(sandboxed)
                .spawn()
            {
                Ok(handle) => {
                    if let Ok(mut h) = HANDLE.lock() {
                        *h = Some(handle);
                    }
                    tracing::info!(target: lm_engine::STATUS, "Symbol im Infobereich angemeldet");
                    set_status(TrayStatus::Ready);
                }
                Err(e) => {
                    tracing::warn!("Symbol im Infobereich: {e}");
                    set_status(TrayStatus::Failed(failure_text(&e)));
                }
            }
        });
}

/// Symbol entfernen.
pub fn stop() {
    set_status(TrayStatus::Off);
    let handle = HANDLE.lock().ok().and_then(|mut h| h.take());
    if let Some(handle) = handle {
        let _ = std::thread::Builder::new()
            .name("tray-stop".into())
            .spawn(move || handle.shutdown().wait());
    }
}

/// Aussehen des Symbols ändern (ksni meldet das neue Bild an den Infobereich).
pub fn set_style(style: IconStyle) {
    if let Ok(h) = HANDLE.lock() {
        if let Some(h) = h.as_ref() {
            h.update(|t| t.style = style);
        }
    }
}

/// Tooltip und Menü neu anmelden (nach einem Sprachwechsel).
pub fn refresh_texts() {
    if let Ok(h) = HANDLE.lock() {
        if let Some(h) = h.as_ref() {
            h.update(|_| {});
        }
    }
}

/// Menüeintrag „Fenster anzeigen/verstecken“ nachführen.
pub fn set_window_open(open: bool) {
    if let Ok(h) = HANDLE.lock() {
        if let Some(h) = h.as_ref() {
            h.update(|t| t.window_open = open);
        }
    }
}

#[cfg(test)]

mod tests {
    use super::*;

    #[test]
    fn every_style_comes_in_every_size_in_its_one_color() {
        for (style, rgb) in [
            (IconStyle::Color, [0xF5, 0x60, 0x29]),
            (IconStyle::MonoLight, [0xF2, 0xF2, 0xF2]),
            (IconStyle::MonoDark, [0x2E, 0x34, 0x36]),
        ] {
            let icons = icons_for(style);

            assert_eq!(
                icons.iter().map(|i| i.width).collect::<Vec<_>>(),
                SIZES,
                "{style:?}"
            );

            for i in &icons {
                assert_eq!(i.data.len(), (i.width * i.height * 4) as usize);

                // ARGB: vollständig deckende Pixel müssen exakt
                // die Stilfarbe haben. Antialiasing wird ignoriert.
                let solid: Vec<_> = i
                    .data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[0] == 255)
                    .collect();

                assert!(!solid.is_empty(), "{style:?} {}px: nothing drawn", i.width);

                assert!(
                    solid.iter().all(|p| p[1..] == rgb),
                    "{style:?} {}px: wrong solid color",
                    i.width
                );

                let share = solid.len() as f32 / (i.width * i.height) as f32;

                assert!(
                    (0.1..0.8).contains(&share),
                    "{style:?} {}px: {share:.2} covered",
                    i.width
                );
            }

            // Rahmen deckend, das Innere durchsichtig.
            let big = &icons[icons.len() - 1];
            let alpha = |x: i32, y: i32| big.data[((y * 128 + x) * 4) as usize];

            assert_eq!(alpha(2, 64), 255, "{style:?}: frame");
            assert_eq!(alpha(30, 60), 0, "{style:?}: inside the dial");
        }

        if let Some(dir) = std::env::var_os("LM_TRAY_PREVIEW") {
            for style in IconStyle::ALL {
                for i in icons_for(style) {
                    let rgba: Vec<u8> = i
                        .data
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .flat_map(|p| [p[1], p[2], p[3], p[0]])
                        .collect();

                    let name = format!("{style:?}-{}.rgba", i.width);

                    std::fs::write(std::path::Path::new(&dir).join(name), rgba).unwrap();
                }
            }
        }
    }

    #[test]
    fn a_missing_tray_explains_the_gnome_extension() {
        let text = failure_text(&ksni::Error::WontShow);
        assert!(text.contains("AppIndicator"), "{text}");
    }
}
