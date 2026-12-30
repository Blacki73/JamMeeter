//! Seite „Oberfläche“ des Einstellungsdialogs: Sprache, Symbol im
//! Infobereich (Tray), Fensterliste verstecken, Schließen in den Infobereich.
//! Gespeichert in `window.json` (`services::window_prefs`).

use crate::services::tray::{IconStyle, TrayStatus};
use crate::theme::t;
use crate::theme::{label, text};
use iced::widget::{checkbox, column, pick_list, row, Space};
use iced::{Element, Length};
use lm_i18n::tr;

#[derive(Debug, Clone)]
pub enum UiMsg {
    Autostart(bool),
    Tray(bool),
    SkipTaskbar(bool),
    CloseToTray(bool),
    Icon(IconStyle),
    Language(LangChoice),
    /// Skalierung in Prozent relativ zum System (BUG-048).
    Scale(ScaleChoice),
}

/// Eintrag der Skalierungsauswahl: Prozent relativ zur Systemeinstellung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleChoice(pub u16);

impl ScaleChoice {
    pub const ALL: [ScaleChoice; 8] =
        [ScaleChoice(75), ScaleChoice(90), ScaleChoice(100), ScaleChoice(110), ScaleChoice(125), ScaleChoice(150), ScaleChoice(175), ScaleChoice(200)];

    pub fn from_factor(f: f32) -> ScaleChoice {
        ScaleChoice((f * 100.0).round() as u16)
    }

    pub fn factor(self) -> f32 {
        f32::from(self.0) / 100.0
    }
}

impl std::fmt::Display for ScaleChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} %", self.0)
    }
}

/// Eintrag der Sprachauswahl: der Systemsprache folgen oder eine feste Sprache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LangChoice {
    System,
    Fixed(lm_i18n::Lang),
}

impl LangChoice {
    pub fn all() -> Vec<LangChoice> {
        std::iter::once(LangChoice::System).chain(lm_i18n::Lang::ALL.into_iter().map(LangChoice::Fixed)).collect()
    }

    /// Aus `window.json` `language`.
    pub fn from_setting(setting: &str) -> LangChoice {
        lm_i18n::Lang::from_code(setting).map_or(LangChoice::System, LangChoice::Fixed)
    }

    /// Für `window.json` `language`.
    pub fn setting(self) -> &'static str {
        match self {
            LangChoice::System => crate::services::window_prefs::LANGUAGE_SYSTEM,
            LangChoice::Fixed(l) => l.code(),
        }
    }
}

impl std::fmt::Display for LangChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // Sprachnamen in ihrer eigenen Sprache, damit man sie immer findet.
            LangChoice::System => f.write_str(&tr!("System language ({language})", language = lm_i18n::system().native_name())),
            LangChoice::Fixed(l) => f.write_str(l.native_name()),
        }
    }
}

pub struct UiView<'a> {
    /// Autostart-Eintrag vorhanden (`services::autostart`).
    pub autostart: bool,
    pub tray: bool,
    pub skip_taskbar: bool,
    pub close_to_tray: bool,
    pub icon: IconStyle,
    pub language: LangChoice,
    pub status: &'a TrayStatus,
    /// Wayland-Sitzung, die App läuft aber nicht unter XWayland: die
    /// Fensterliste lässt sich erst nach einem Neustart verstecken.
    pub skip_needs_restart: bool,
    pub scale: ScaleChoice,
    /// Skalierung des Systems (Faktor des Fensters, z. B. 1.3).
    pub system_scale: f32,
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
        TrayStatus::Starting => status = status.push(note(tr!("Registering the icon …"), t().panel_text_3)),
        TrayStatus::Ready => status = status.push(note(tr!("Tray icon active."), t().accent)),
        TrayStatus::Failed(e) => {
            status = status.push(note(e.as_str(), t().error));
            status = status.push(note(tr!("As long as there is no icon, JAMMeeter never hides the window."), t().panel_text_3));
        }
    }
    let indent = |e: Element<'static, UiMsg>| -> Element<'static, UiMsg> { row![Space::new().width(24), e].into() };
    let mut sub = column![].spacing(6);
    // Auch ohne Symbol wählbar: gilt, sobald es eingeschaltet wird.
    let icon = pick_list(&IconStyle::ALL[..], Some(v.icon), UiMsg::Icon).text_size(12).font(crate::theme::font_or_default());
    let icon_row: Element<'static, UiMsg> = row![text(tr!("Icon:")).size(12).color(if v.tray { t().panel_text_2 } else { t().panel_text_3 }), icon]
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .into();
    sub = sub.push(indent(icon_row));
    sub = sub.push(indent(option(v.skip_taskbar, tr!("Hide from the window list (taskbar)"), v.tray, UiMsg::SkipTaskbar)));
    if v.tray && v.skip_taskbar && v.skip_needs_restart {
        sub = sub.push(indent(note(
            tr!("Takes effect after restarting JAMMeeter: Wayland has no such setting, JAMMeeter then runs through XWayland."),
            t().warn,
        )));
    }
    sub = sub.push(indent(option(v.close_to_tray, tr!("Closing hides the window in the tray instead of quitting"), v.tray, UiMsg::CloseToTray)));
    let language = row![
        text(tr!("Language:")).size(12).color(t().panel_text_2),
        pick_list(LangChoice::all(), Some(v.language), UiMsg::Language).text_size(12).font(crate::theme::font_or_default()),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    // Eigene Auswahl, wenn window.json einen Wert außerhalb der Liste hat.
    let mut scales: Vec<ScaleChoice> = ScaleChoice::ALL.to_vec();
    if !scales.contains(&v.scale) {
        scales.push(v.scale);
        scales.sort_by_key(|c| c.0);
    }
    let scale = row![
        text(tr!("Scale:")).size(12).color(t().panel_text_2),
        pick_list(scales, Some(v.scale), UiMsg::Scale).text_size(12).font(crate::theme::font_or_default()),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    let system = (v.system_scale * 100.0).round();
    let effective = (v.system_scale * v.scale.factor() * 100.0).round();
    column![
        label(tr!("USER INTERFACE")).size(12),
        language,
        note(tr!("Without a translation for the system language, JAMMeeter is shown in English."), t().panel_text_3),
        scale,
        note(tr!("100 % = the system setting (now {system} %); in effect: {effective} %.", system = system, effective = effective), t().panel_text_3),
        Space::new().height(6),
        option(v.autostart, tr!("Start JAMMeeter when logging in (autostart)"), true, UiMsg::Autostart),
        option(v.tray, tr!("Show tray icon"), true, UiMsg::Tray),
        sub,
        status,
        Space::new().height(6),
        note(
            tr!("Clicking the icon shows or hides the window, right-clicking opens the menu with “Quit”. \
                 KDE and Cinnamon show the icon out of the box, GNOME needs the extension “AppIndicator and \
                 KStatusNotifierItem Support” (preinstalled on Ubuntu). With the icon, autostart starts \
                 in the tray."),
            t().panel_text_3,
        ),
    ]
    .spacing(8)
    .width(Length::Fill)
    .into()
}
