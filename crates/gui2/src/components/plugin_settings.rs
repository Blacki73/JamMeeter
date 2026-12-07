//! Seite „Plugins“ des Einstellungsdialogs (docs/PlanClapPlugins.md): je
//! Plugin-Format ein Schalter (der Host wird nur geladen, wenn er an ist),
//! wie viele Plugins gefunden wurden, „Neu scannen“ und die Dateien, die
//! beim letzten Scan abgestürzt sind und darum übersprungen werden.

use crate::components::network_settings::panel_button;
use crate::theme::t;
use crate::theme::{label, text};
use iced::widget::{button, column, row, toggler, Space};
use iced::{Alignment, Element, Length, Padding};
use lm_i18n::tr;
use lm_protocol::{EngineCommand, PluginFormat, PluginInfo};

#[derive(Debug, Clone)]
pub enum PluginMsg {
    Enable(PluginFormat, bool),
    Rescan(PluginFormat),
}

pub struct PluginView<'a> {
    /// Eingeschaltete Formate.
    pub formats: &'a [PluginFormat],
    /// Formate, deren Scan gerade läuft.
    pub scanning: &'a [PluginFormat],
    /// Gefundene Plugins der eingeschalteten Formate.
    pub catalog: &'a [PluginInfo],
    /// Übersprungene CLAP-Dateien (Absturz beim Scan).
    pub blocked: &'a [String],
}

pub fn command(msg: &PluginMsg) -> EngineCommand {
    match *msg {
        PluginMsg::Enable(format, on) => EngineCommand::SetPluginFormat { format, on },
        PluginMsg::Rescan(format) => EngineCommand::RescanPlugins { format },
    }
}

/// „12 plugins, 9 of them fit into a channel“.
pub fn count_line(catalog: &[PluginInfo], format: PluginFormat) -> String {
    let all = catalog.iter().filter(|p| p.format == format).count();
    let fit = catalog
        .iter()
        .filter(|p| p.format == format && p.compatible)
        .count();
    tr!(
        "{count} plugins found, {usable} of them fit into a channel",
        count = all,
        usable = fit
    )
}

fn description(format: PluginFormat) -> &'static str {
    match format {
        PluginFormat::Lv2 => tr!("LV2 plugins from the usual folders (LV2_PATH, ~/.lv2, /usr/lib/lv2 …)."),
        PluginFormat::Clap => tr!(
            "CLAP plugins from CLAP_PATH, ~/.clap and /usr/lib/clap. The first scan loads every plugin once; \
             a plugin that crashes it is skipped from then on."
        ),
    }
}

pub fn view(v: PluginView<'_>) -> Element<'_, PluginMsg> {
    let mut content = column![
        label(tr!("PLUGIN FORMATS")).size(12),
        text(tr!(
            "Effects of every switched-on format appear together in the FX window of a channel. \
             A format that is off is not loaded; its plugins stay in the profile and pass the sound through."
        ))
        .size(11)
        .color(t().panel_text_2),
    ]
    .spacing(8);
    for format in PluginFormat::ALL {
        let on = v.formats.contains(&format);
        let scanning = v.scanning.contains(&format);
        content = content.push(Space::new().height(6));
        content = content.push(
            row![
                label(format.label()).size(12).width(Length::Fixed(60.0)),
                text(description(format))
                    .size(11)
                    .color(t().panel_text_2)
                    .width(Length::Fill),
                toggler(on)
                    .size(16)
                    .on_toggle(move |b| PluginMsg::Enable(format, b)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
        if !on {
            continue;
        }
        let status = if scanning {
            tr!("Scanning …").to_string()
        } else {
            count_line(v.catalog, format)
        };
        let mut rescan = small_button(tr!("RESCAN"), false);
        if !scanning {
            rescan = rescan.on_press(PluginMsg::Rescan(format));
        }
        content = content.push(
            row![
                Space::new().width(70),
                text(status)
                    .size(11)
                    .color(t().panel_text_3)
                    .width(Length::Fill),
                rescan
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
        if format == PluginFormat::Clap && !v.blocked.is_empty() {
            content = content.push(row![
                Space::new().width(70),
                text(tr!(
                    "Skipped because they crashed a scan (RESCAN tries them again):"
                ))
                .size(11)
                .color(t().warn)
            ]);
            for file in v.blocked {
                content = content.push(row![
                    Space::new().width(82),
                    text(file.clone()).size(11).color(t().panel_text_2)
                ]);
            }
        }
    }
    content.width(Length::Fill).into()
}

fn small_button(label: &str, accent: bool) -> button::Button<'_, PluginMsg> {
    button(text(label).size(10))
        .padding(Padding::from([3, 8]))
        .style(crate::theme::style::filled(panel_button(accent)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_become_engine_commands() {
        assert!(matches!(
            command(&PluginMsg::Enable(PluginFormat::Clap, true)),
            EngineCommand::SetPluginFormat {
                format: PluginFormat::Clap,
                on: true
            }
        ));
        assert!(matches!(
            command(&PluginMsg::Rescan(PluginFormat::Lv2)),
            EngineCommand::RescanPlugins {
                format: PluginFormat::Lv2
            }
        ));
    }

    #[test]
    fn counts_per_format() {
        let mk = |format, compatible| PluginInfo {
            uri: "x".into(),
            name: "x".into(),
            author: None,
            class: "Plugin".into(),
            compatible,
            reason: None,
            params: Vec::new(),
            reports_latency: false,
            ui: false,
            mono: false,
            format,
        };
        let cat = [
            mk(PluginFormat::Clap, true),
            mk(PluginFormat::Clap, false),
            mk(PluginFormat::Lv2, true),
        ];
        assert_eq!(
            count_line(&cat, PluginFormat::Clap),
            "2 plugins found, 1 of them fit into a channel"
        );
    }
}
