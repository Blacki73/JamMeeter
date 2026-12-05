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
use tokio::sync::broadcast;
use lm_i18n::tr;

#[derive(Debug, Clone, PartialEq)]
pub enum TrayEvent {
    /// Linksklick: Fenster zeigen bzw. verstecken.
    Toggle,
    /// Menü „Fenster anzeigen“.
    Show,
    /// Menü „Fenster verstecken“.
    Hide,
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

/// Symbol im gewählten Stil.
fn icons_for(style: IconStyle) -> Vec<ksni::Icon> {
    match style {
        IconStyle::Color => icons(),
        // Farben wie die symbolischen Symbole der Desktops (Adwaita/Breeze).
        IconStyle::MonoLight => mono_icons([0xF2, 0xF2, 0xF2]),
        IconStyle::MonoDark => mono_icons([0x2E, 0x34, 0x36]),
    }
}

/// Programmsymbol in drei Größen (aus packaging/icons/icon.png, RGBA), für
/// StatusNotifierItem als ARGB in Netzwerk-Bytefolge.
fn icons() -> Vec<ksni::Icon> {
    const SIZES: [(i32, &[u8]); 3] = [
        (32, include_bytes!("../../assets/tray/icon-32.rgba")),
        (64, include_bytes!("../../assets/tray/icon-64.rgba")),
        (128, include_bytes!("../../assets/tray/icon-128.rgba")),
    ];
    SIZES.iter().map(|&(size, rgba)| ksni::Icon { width: size, height: size, data: rgba_to_argb(rgba) }).collect()
}

/// Größen der einfarbigen Symbole: die üblichen Leistenhöhen plus HiDPI.
const MONO_SIZES: [i32; 7] = [16, 22, 24, 32, 48, 64, 128];

/// Einfarbiges Symbol: die Formen des Programmsymbols (Quadrat, zwei
/// Pegelbalken, Fader mit Kappe) ohne den dunklen Hintergrund,
/// gezeichnet mit 4×4-Überabtastung, damit es auch bei 16 px glatt ist.
fn mono_icons(rgb: [u8; 3]) -> Vec<ksni::Icon> {
    MONO_SIZES
        .iter()
        .map(|&size| {
            let mut data = Vec::with_capacity((size * size * 4) as usize);
            for y in 0..size {
                for x in 0..size {
                    let a = (mono_coverage(size, x, y) * 255.0).round() as u8;
                    data.extend_from_slice(&[a, rgb[0], rgb[1], rgb[2]]);
                }
            }
            ksni::Icon { width: size, height: size, data }
        })
        .collect()
}

/// Deckung eines Pixels (0..1) im 512er-Raster des Programmsymbols.
fn mono_coverage(size: i32, x: i32, y: i32) -> f32 {
    const N: i32 = 4;
    let scale = 512.0 / size as f32;
    let mut hits = 0;
    for sy in 0..N {
        for sx in 0..N {
            let px = (x as f32 + (sx as f32 + 0.5) / N as f32) * scale;
            let py = (y as f32 + (sy as f32 + 0.5) / N as f32) * scale;
            if mono_inside(px, py) {
                hits += 1;
            }
        }
    }
    hits as f32 / (N * N) as f32
}

/// Abgerundetes Rechteck: negativ = innen.
fn round_rect(px: f32, py: f32, (x0, y0, x1, y1): (f32, f32, f32, f32), r: f32) -> f32 {
    let (cx, cy, hx, hy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0, (y1 - y0) / 2.0);
    let qx = (px - cx).abs() - hx + r;
    let qy = (py - cy).abs() - hy + r;
    let (ox, oy) = (qx.max(0.0), qy.max(0.0));
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

/// Die Formen, kräftiger als im farbigen Symbol (Linien ≥ 1,4 px bei 22 px).
fn mono_inside(px: f32, py: f32) -> bool {
    let square = round_rect(px, py, (64.0, 64.0, 240.0, 240.0), 36.0) <= 0.0;
    let bar_high = round_rect(px, py, (64.0, 288.0, 136.0, 448.0), 16.0) <= 0.0;
    let bar_low = round_rect(px, py, (168.0, 336.0, 240.0, 448.0), 16.0) <= 0.0;
    // Fader: volle Kappe, die Bahn hält rundherum 24 Einheiten Abstand.
    let cap = round_rect(px, py, (280.0, 200.0, 416.0, 280.0), 24.0);
    let track = round_rect(px, py, (328.0, 64.0, 368.0, 448.0), 20.0) <= 0.0 && cap > 24.0;
    square || bar_high || bar_low || cap <= 0.0 || track
}

fn rgba_to_argb(rgba: &[u8]) -> Vec<u8> {
    rgba.chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect()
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
        ksni::ToolTip { title: "JAMMeeter".into(), description: tr!("Click: show/hide window").into(), ..Default::default() }
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        send(TrayEvent::Toggle);
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        let window = if self.window_open {
            StandardItem { label: tr!("Hide window").into(), activate: Box::new(|_: &mut Self| send(TrayEvent::Hide)), ..Default::default() }
        } else {
            StandardItem { label: tr!("Show window").into(), activate: Box::new(|_: &mut Self| send(TrayEvent::Show)), ..Default::default() }
        };
        vec![
            window.into(),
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
        set_status(TrayStatus::Failed(tr!("The system tray can no longer be reached.").into()));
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
    let _ = std::thread::Builder::new().name("tray".into()).spawn(move || {
        if HANDLE.lock().map(|h| h.is_some()).unwrap_or(false) {
            set_status(TrayStatus::Ready);
            return;
        }
        match (JamTray { window_open, style }).spawn() {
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
        let _ = std::thread::Builder::new().name("tray-stop".into()).spawn(move || handle.shutdown().wait());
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
    fn icons_are_argb_in_three_sizes() {
        let icons = icons();
        assert_eq!(icons.iter().map(|i| i.width).collect::<Vec<_>>(), [32, 64, 128]);
        for i in &icons {
            assert_eq!(i.data.len(), (i.width * i.height * 4) as usize);
        }
        assert_eq!(rgba_to_argb(&[1, 2, 3, 4]), [4, 1, 2, 3]);
        // Ecken durchsichtig, Mitte deckend: die Bytes sind wirklich ARGB.
        let big = &icons[2];
        assert_eq!(big.data[0], 0, "transparent corner");
        let mid = ((64 * 128 + 64) * 4) as usize;
        assert_eq!(big.data[mid], 255, "opaque centre");
    }

    #[test]
    fn mono_icons_are_one_color_with_the_shapes_and_no_background() {
        for (style, rgb) in [(IconStyle::MonoLight, [0xF2, 0xF2, 0xF2]), (IconStyle::MonoDark, [0x2E, 0x34, 0x36])] {
            let icons = icons_for(style);
            assert_eq!(icons.iter().map(|i| i.width).collect::<Vec<_>>(), MONO_SIZES);
            for i in &icons {
                assert_eq!(i.data.len(), (i.width * i.height * 4) as usize);
                assert!(i.data.chunks_exact(4).all(|p| p[1..] == rgb), "{style:?}: one color");
                let opaque = i.data.chunks_exact(4).filter(|p| p[0] == 255).count() as f32;
                let share = opaque / (i.width * i.height) as f32;
                assert!((0.15..0.5).contains(&share), "{style:?} {}px: {share:.2} covered", i.width);
                assert_eq!(i.data[0], 0, "{style:?}: corner transparent (no background tile)");
            }
            // Quadrat, Kappe und Bahn deckend, Abstand zwischen Kappe und Bahn frei.
            let big = &icons[icons.len() - 1];
            let alpha = |x: i32, y: i32| big.data[((y * 128 + x) * 4) as usize];
            assert_eq!(alpha(38, 38), 255, "square");
            assert_eq!(alpha(87, 60), 255, "fader cap");
            assert_eq!(alpha(87, 30), 255, "fader track");
            assert_eq!(alpha(87, 46), 0, "gap between track and cap");
        }
        assert_eq!(icons_for(IconStyle::Color).len(), 3, "colored icon unchanged");
        if let Some(dir) = std::env::var_os("LM_TRAY_PREVIEW") {
            for style in IconStyle::ALL {
                for i in icons_for(style) {
                    let rgba: Vec<u8> = i.data.chunks_exact(4).flat_map(|p| [p[1], p[2], p[3], p[0]]).collect();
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
