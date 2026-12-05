//! Seite „Oberfläche“ des Einstellungsdialogs: Symbol im Infobereich (Tray),
//! Fensterliste verstecken, Schließen in den Infobereich. Gespeichert in
//! `window.json` (`services::window_prefs`).

use crate::services::tray::{IconStyle, TrayStatus};
use crate::theme::t;
use crate::theme::{label, text};
use iced::widget::{checkbox, column, pick_list, row, Space};
use iced::{Element, Length};

#[derive(Debug, Clone)]
pub enum UiMsg {
    Tray(bool),
    SkipTaskbar(bool),
    CloseToTray(bool),
    Icon(IconStyle),
}

pub struct UiView<'a> {
    pub tray: bool,
    pub skip_taskbar: bool,
    pub close_to_tray: bool,
    pub icon: IconStyle,
    pub status: &'a TrayStatus,
    /// Wayland-Sitzung, die App läuft aber nicht unter XWayland: die
    /// Fensterliste lässt sich erst nach einem Neustart verstecken.
    pub skip_needs_restart: bool,
}

fn option<'a>(on: bool, caption: &'a str, enabled: bool, msg: fn(bool) -> UiMsg) -> Element<'a, UiMsg> {
    let mut c = checkbox(on).label(caption).text_size(12).font(crate::theme::font_or_default());
    if enabled {
        c = c.on_toggle(msg);
    }
    c.into()
}

fn note<'a>(s: impl iced::widget::text::IntoFragment<'a>, color: iced::Color) -> Element<'a, UiMsg> {
    text(s).size(11).color(color).into()
}

pub fn view(v: UiView<'_>) -> Element<'_, UiMsg> {
    let mut status = column![].spacing(2);
    match v.status {
        TrayStatus::Off => {}
        TrayStatus::Starting => status = status.push(note("Symbol wird angemeldet …", t().panel_text_3)),
        TrayStatus::Ready => status = status.push(note("Symbol im Infobereich aktiv.", t().accent)),
        TrayStatus::Failed(e) => {
            status = status.push(note(e.as_str(), t().error));
            status = status.push(note("Solange kein Symbol da ist, versteckt JAMMeeter das Fenster nie.", t().panel_text_3));
        }
    }
    let indent = |e: Element<'static, UiMsg>| -> Element<'static, UiMsg> { row![Space::new().width(24), e].into() };
    let mut sub = column![].spacing(6);
    // Auch ohne Symbol wählbar: gilt, sobald es eingeschaltet wird.
    let icon = pick_list(&IconStyle::ALL[..], Some(v.icon), UiMsg::Icon).text_size(12).font(crate::theme::font_or_default());
    let icon_row: Element<'static, UiMsg> = row![text("Symbol:").size(12).color(if v.tray { t().panel_text_2 } else { t().panel_text_3 }), icon]
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .into();
    sub = sub.push(indent(icon_row));
    sub = sub.push(indent(option(v.skip_taskbar, "In der Fensterliste (Taskleiste) verstecken", v.tray, UiMsg::SkipTaskbar)));
    if v.tray && v.skip_taskbar && v.skip_needs_restart {
        sub = sub.push(indent(note(
            "Wirkt nach einem Neustart von JAMMeeter: Wayland kennt diese Angabe nicht, JAMMeeter läuft dann über XWayland.",
            t().warn,
        )));
    }
    sub = sub.push(indent(option(v.close_to_tray, "Schließen versteckt das Fenster im Infobereich, statt zu beenden", v.tray, UiMsg::CloseToTray)));
    column![
        label("OBERFLÄCHE").size(12),
        option(v.tray, "Symbol im Infobereich (Tray) anzeigen", true, UiMsg::Tray),
        sub,
        status,
        Space::new().height(6),
        note(
            "Klick auf das Symbol zeigt oder versteckt das Fenster, Rechtsklick öffnet das Menü mit „Beenden“. \
             KDE und Cinnamon zeigen das Symbol ab Werk, GNOME braucht die Erweiterung „AppIndicator and \
             KStatusNotifierItem Support“ (bei Ubuntu vorinstalliert). Mit Symbol startet der Autostart \
             im Infobereich.",
            t().panel_text_3,
        ),
    ]
    .spacing(8)
    .width(Length::Fill)
    .into()
}
