//! FX-Fenster: eigene LV2-Plugins eines Kanals (docs/PlanEigenePlugins.md,
//! Schritt 4).
//!
//! Links die Kette (an/aus, Reihenfolge, entfernen), darunter „+ Plugin“.
//! Rechts entweder die Plugin-Auswahl (Suche über Name, Klasse, Hersteller;
//! nur Plugins, die in einen Kanal passen) oder die Parameter des gewählten
//! Plugins: Regler für Zahlen, Schalter, Auswahllisten.

use iced::widget::{button, column, container, mouse_area, pick_list, row, scrollable, slider, space, text, text_input};
use iced::{Alignment, Background, Border, Element, Length, Padding, Theme};

use lm_protocol::{ParamInfo, ParamKind, PluginInfo, PluginSlot};

mod palette {
    use iced::Color;

    pub const BG_2: Color = Color { r: 0x17 as f32 / 255.0, g: 0x18 as f32 / 255.0, b: 0x1D as f32 / 255.0, a: 1.0 };
    pub const BG_3: Color = Color { r: 0x1E as f32 / 255.0, g: 0x20 as f32 / 255.0, b: 0x26 as f32 / 255.0, a: 1.0 };
    pub const BG_4: Color = Color { r: 0x26 as f32 / 255.0, g: 0x29 as f32 / 255.0, b: 0x32 as f32 / 255.0, a: 1.0 };
    pub const BORDER_1: Color = Color { r: 0x34 as f32 / 255.0, g: 0x37 as f32 / 255.0, b: 0x3F as f32 / 255.0, a: 1.0 };
    pub const TEXT_1: Color = Color { r: 0xE8 as f32 / 255.0, g: 0xEA as f32 / 255.0, b: 0xED as f32 / 255.0, a: 1.0 };
    pub const TEXT_2: Color = Color { r: 0x9B as f32 / 255.0, g: 0xA1 as f32 / 255.0, b: 0xAB as f32 / 255.0, a: 1.0 };
    pub const TEXT_3: Color = Color { r: 0x5C as f32 / 255.0, g: 0x61 as f32 / 255.0, b: 0x6B as f32 / 255.0, a: 1.0 };
    pub const ACCENT: Color = Color { r: 0xFF as f32 / 255.0, g: 0xB0 as f32 / 255.0, b: 0x20 as f32 / 255.0, a: 1.0 };
    pub const ACCENT_GLOW: Color = Color { r: 0xFF as f32 / 255.0, g: 0xB0 as f32 / 255.0, b: 0x20 as f32 / 255.0, a: 0.14 };
    pub const WARN: Color = Color { r: 0xFF as f32 / 255.0, g: 0x6B as f32 / 255.0, b: 0x5B as f32 / 255.0, a: 1.0 };
}

/// Suchfeld der Plugin-Auswahl (bekommt beim Öffnen den Fokus).
pub const SEARCH_ID: &str = "fx-plugin-search";

const PANEL_W: f32 = 760.0;
const PANEL_H: f32 = 460.0;
const CHAIN_W: f32 = 230.0;

#[derive(Debug, Clone)]
pub enum FxPanelMsg {
    Close,
    /// Ganze Kette überbrücken (wie Linksklick auf FX).
    ToggleBypass,
    Select(u32),
    Toggle(u32),
    Remove(u32),
    /// Slot an Position.
    Move(u32, usize),
    /// Plugin-Auswahl öffnen/schließen.
    Browse,
    Search(String),
    Add(String),
    ParamSearch(String),
    SetParam(u32, String, f32),
    ResetPlugin(u32),
    /// Eigenes Fenster des Plugins öffnen/schließen.
    ToggleUi(u32),
    DismissError,
}

/// Was das Fenster zeigt (Zustand liegt in der App).
pub struct FxView<'a> {
    pub strip_label: &'a str,
    pub slots: &'a [PluginSlot],
    pub bypass: bool,
    pub catalog: &'a [PluginInfo],
    pub selected: Option<u32>,
    pub browsing: bool,
    pub search: &'a str,
    pub param_search: &'a str,
    pub error: Option<&'a str>,
    /// Slots, deren eigenes Fenster offen ist.
    pub ui_open: Vec<u32>,
    /// Last je laufendem Slot (Anteil der Audiodauer, 1.0 = 100 %).
    pub load: Vec<(u32, f32)>,
    /// Gemeldete Latenz je laufendem Slot (ms).
    pub latency: Vec<(u32, f32)>,
    /// Latenz der ganzen Kette (eingeschaltete Plugins), ms; SYNC gleicht sie aus.
    pub chain_latency_ms: f32,
}

/// Latenz als Text: „20,1 ms“.
pub fn latency_label(ms: f32) -> String {
    format!("{ms:.1} ms").replace('.', ",")
}

/// Ab dieser Last wird die Anzeige rot (die Engine schaltet ein Plugin aus,
/// das dauerhaft über 50 % liegt).
const LOAD_WARN: f32 = 0.5;

/// Lastanzeige eines Slots: unter 10 % mit einer Nachkommastelle („0,4 %“),
/// darüber ganze Prozent, über 100 % „>100 %“.
pub fn load_label(load: f32) -> String {
    let pct = load * 100.0;
    if load > 1.0 {
        ">100 %".into()
    } else if pct < 9.95 {
        format!("{pct:.1} %").replace('.', ",")
    } else {
        format!("{pct:.0} %")
    }
}

/// Zusatz im Titel eines Mono-Plugins.
pub fn mono_note(has_window: bool) -> &'static str {
    if has_window { "Mono, je Kanal einmal (Fenster: links)" } else { "Mono, je Kanal einmal" }
}

/// Hinweis im Hauptfenster nach einem unsauberen Ende mit geladenen Plugins.
pub fn safe_mode_banner<'a, M: Clone + 'a>(ok: M) -> Element<'a, M> {
    container(
        row![
            text(
                "LinuxMeeter wurde unerwartet beendet – eigene Plugins (FX) sind ausgeschaltet. \
                 Sie lassen sich im FX-Fenster einzeln wieder einschalten."
            )
            .size(11)
            .color(palette::WARN)
            .width(Length::Fill),
            button(text("OK").size(10)).padding(Padding::from([2, 10])).style(enbtn(false)).on_press(ok),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([5, 12]))
    .width(Length::Fill)
    .into()
}

// ---- Regler-Abbildung (rein, getestet) --------------------------------------

/// Unterstes Ende der dB-Skala für Pegelregler, die bei 0 (−∞ dB) beginnen.
const G_FLOOR_DB: f32 = -60.0;

/// dB-Bereich eines linearen Pegelreglers (LSP: Einheit „G“). Linear gezogen
/// läge 0 dB bei einem Bereich bis +60 dB fast ganz links.
fn gain_range_db(p: &ParamInfo) -> Option<(f32, f32)> {
    if p.unit.as_deref() != Some("G") || p.max <= 0.0 || matches!(p.kind, ParamKind::Toggle | ParamKind::Enum | ParamKind::Int) {
        return None;
    }
    let hi = 20.0 * p.max.log10();
    let lo = if p.min > 0.0 { 20.0 * p.min.log10() } else { G_FLOOR_DB.min(hi - 1.0) };
    Some((lo, hi))
}

/// Reglerstellung 0…1 → Wert. Pegel (G) in dB, logarithmisch nur bei
/// positivem Bereich.
pub fn from_position(p: &ParamInfo, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if let Some((lo, hi)) = gain_range_db(p) {
        // Ganz links ist der echte Minimalwert (bei LSP 0 = −∞ dB).
        return if t <= 0.0 { p.min } else { 10f32.powf((lo + (hi - lo) * t) / 20.0).clamp(p.min, p.max) };
    }
    let v = if p.kind == ParamKind::Log && p.min > 0.0 && p.max > p.min {
        p.min * (p.max / p.min).powf(t)
    } else {
        p.min + (p.max - p.min) * t
    };
    if p.kind == ParamKind::Int { v.round() } else { v }
}

/// Wert → Reglerstellung 0…1.
pub fn to_position(p: &ParamInfo, v: f32) -> f32 {
    if p.max <= p.min {
        return 0.0;
    }
    let v = v.clamp(p.min, p.max);
    if let Some((lo, hi)) = gain_range_db(p) {
        return if v <= 0.0 { 0.0 } else { ((20.0 * v.log10() - lo) / (hi - lo)).clamp(0.0, 1.0) };
    }
    if p.kind == ParamKind::Log && p.min > 0.0 {
        (v / p.min).ln() / (p.max / p.min).ln()
    } else {
        (v - p.min) / (p.max - p.min)
    }
}

/// Anzeige eines Werts. LSP gibt Pegel linear an (Einheit „G“): als dB.
pub fn format_value(p: &ParamInfo, v: f32) -> String {
    match p.kind {
        ParamKind::Toggle => return if v >= 0.5 { "ON".into() } else { "OFF".into() },
        ParamKind::Enum => {
            if let Some(c) = p.choices.iter().find(|c| (c.value - v).abs() < 1e-3) {
                return c.label.clone();
            }
        }
        _ => {}
    }
    if p.unit.as_deref() == Some("G") {
        return if v <= 1e-6 { "−∞ dB".into() } else { format!("{:.1} dB", 20.0 * v.log10()) };
    }
    let num = if p.kind == ParamKind::Int {
        format!("{v:.0}")
    } else {
        let a = v.abs();
        if a >= 1000.0 { format!("{v:.0}") } else if a >= 100.0 { format!("{v:.1}") } else if a >= 1.0 { format!("{v:.2}") } else { format!("{v:.3}") }
    };
    match p.unit.as_deref() {
        Some(u) if !u.is_empty() => format!("{num} {u}"),
        _ => num,
    }
}

/// Plugins, die in einen Kanal passen und zur Suche passen: jedes Wort der
/// Suche kommt in Name, Klasse oder Hersteller vor (Groß/klein egal).
pub fn matching<'a>(catalog: &'a [PluginInfo], search: &str) -> Vec<&'a PluginInfo> {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    catalog
        .iter()
        .filter(|p| p.compatible)
        .filter(|p| {
            let hay = format!("{} {} {}", p.name, p.class, p.author.as_deref().unwrap_or("")).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

// ---- Ansicht ----------------------------------------------------------------

pub fn view<'a>(v: FxView<'a>) -> Element<'a, FxPanelMsg> {
    let header = row![
        text("EFFECTS").size(12),
        text(v.strip_label.to_string()).size(12).color(palette::TEXT_2),
        space().width(Length::Fill),
        text(if v.chain_latency_ms > 0.05 {
            format!("Latenz {} (SYNC gleicht aus)", latency_label(v.chain_latency_ms))
        } else {
            String::new()
        })
        .size(10)
        .color(palette::TEXT_3),
        button(text(if v.bypass { "BYPASS" } else { "AKTIV" }).size(10))
            .padding(Padding::from([4, 10]))
            .style(enbtn(!v.bypass))
            .on_press(FxPanelMsg::ToggleBypass),
        button(text("×").size(12).color(palette::TEXT_2))
            .padding(Padding::from([2, 8]))
            .style(enbtn(false))
            .on_press(FxPanelMsg::Close),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut body = column![header].spacing(10);
    if let Some(err) = v.error {
        body = body.push(
            row![
                text(err.to_string()).size(11).color(palette::WARN).width(Length::Fill),
                button(text("OK").size(10)).padding(Padding::from([2, 8])).style(enbtn(false)).on_press(FxPanelMsg::DismissError),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    let right: Element<'a, FxPanelMsg> = if v.browsing {
        browser(v.catalog, v.search)
    } else {
        match v.selected.and_then(|id| v.slots.iter().find(|s| s.slot_id == id)) {
            Some(slot) => params_view(
                slot,
                v.catalog.iter().find(|p| p.uri == slot.uri),
                v.param_search,
                v.ui_open.contains(&slot.slot_id),
                v.latency.iter().find(|(s, _)| *s == slot.slot_id).map(|(_, l)| *l).filter(|l| *l > 0.05),
            ),
            None => placeholder(if v.slots.is_empty() {
                "Noch keine Plugins. Mit „+ Plugin“ eines einfügen."
            } else {
                "Ein Plugin links anklicken, um seine Parameter zu sehen."
            }),
        }
    };

    body = body.push(
        row![
            container(chain(&v)).width(Length::Fixed(CHAIN_W)).height(Length::Fill),
            container(space()).width(Length::Fixed(1.0)).height(Length::Fill).style(divider),
            container(right).width(Length::Fill).height(Length::Fill),
        ]
        .spacing(12)
        .height(Length::Fill),
    );

    container(body)
        .width(Length::Fixed(PANEL_W))
        .height(Length::Fixed(PANEL_H))
        .padding(12)
        .style(panel_style)
        .into()
}

fn chain<'a>(v: &FxView<'a>) -> Element<'a, FxPanelMsg> {
    let n = v.slots.len();
    let mut list = column![].spacing(4);
    for (i, slot) in v.slots.iter().enumerate() {
        let id = slot.slot_id;
        let selected = v.selected == Some(id) && !v.browsing;
        let name_color = if slot.missing {
            palette::TEXT_3
        } else if selected {
            palette::ACCENT
        } else {
            palette::TEXT_1
        };
        let label = if slot.missing { format!("{} (fehlt)", slot.name) } else { slot.name.clone() };
        let small = |s: &'static str, msg: Option<FxPanelMsg>| {
            let b = button(text(s).size(10).center()).width(Length::Fixed(20.0)).padding(Padding::from([2, 0])).style(enbtn(false));
            match msg {
                Some(m) => b.on_press(m),
                None => b,
            }
        };
        list = list.push(
            row![
                button(text(if slot.enabled { "ON" } else { "OFF" }).size(9).center())
                    .width(Length::Fixed(32.0))
                    .padding(Padding::from([3, 0]))
                    .style(enbtn(slot.enabled && !slot.missing))
                    .on_press(FxPanelMsg::Toggle(id)),
                button(
                    container(text(label).size(11).color(name_color).wrapping(iced::widget::text::Wrapping::None))
                        .width(Length::Fill)
                        .clip(true),
                )
                    .width(Length::Fill)
                    .padding(Padding::from([3, 6]))
                    .style(row_button(selected))
                    .on_press(FxPanelMsg::Select(id)),
                {
                    let load = v.load.iter().find(|(s, _)| *s == id).map(|(_, l)| *l).filter(|_| slot.enabled && !slot.missing);
                    let color = if load.is_some_and(|l| l > LOAD_WARN) { palette::WARN } else { palette::TEXT_3 };
                    text(load.map(load_label).unwrap_or_default())
                        .size(9)
                        .color(color)
                        .width(Length::Fixed(34.0))
                        .align_x(iced::alignment::Horizontal::Right)
                },
                small("↑", (i > 0).then(|| FxPanelMsg::Move(id, i - 1))),
                small("↓", (i + 1 < n).then(|| FxPanelMsg::Move(id, i + 1))),
                small("×", Some(FxPanelMsg::Remove(id))),
            ]
            .spacing(3)
            .align_y(Alignment::Center),
        );
    }
    let add_label = if v.browsing { "Auswahl schließen" } else { "+ Plugin" };
    let add = button(text(add_label).size(11).center().width(Length::Fill))
        .width(Length::Fill)
        .padding(Padding::from([5, 0]))
        .style(enbtn(v.browsing))
        .on_press(FxPanelMsg::Browse);
    column![
        text("KETTE (nach dem EQ, vor dem Fader)").size(9).color(palette::TEXT_3),
        scrollable(list).height(Length::Fill),
        add,
    ]
    .spacing(8)
    .into()
}

fn browser<'a>(catalog: &'a [PluginInfo], search: &'a str) -> Element<'a, FxPanelMsg> {
    let search_box = text_input("Plugin suchen (Name, Art, Hersteller) …", search)
        .id(SEARCH_ID)
        .on_input(FxPanelMsg::Search)
        .size(11)
        .padding(6);
    if catalog.is_empty() {
        return column![search_box, placeholder("Plugin-Liste wird geladen …")].spacing(8).into();
    }
    let found = matching(catalog, search);
    let count = text(format!("{} Plugins", found.len())).size(9).color(palette::TEXT_3);
    let mut list = column![].spacing(2);
    for p in found {
        let mut sub = match &p.author {
            Some(a) => format!("{} · {a}", p.class),
            None => p.class.clone(),
        };
        if p.mono {
            sub = format!("Mono · {sub}");
        }
        list = list.push(
            button(
                row![
                    text(p.name.clone()).size(11).color(palette::TEXT_1).width(Length::Fill),
                    text(sub).size(9).color(palette::TEXT_3),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([4, 6]))
            .style(row_button(false))
            .on_press(FxPanelMsg::Add(p.uri.clone())),
        );
    }
    let list = list.padding(Padding { right: 12.0, ..Padding::ZERO });
    column![search_box, count, scrollable(list).height(Length::Fill)].spacing(6).into()
}

fn params_view<'a>(
    slot: &'a PluginSlot,
    info: Option<&'a PluginInfo>,
    search: &'a str,
    ui_open: bool,
    latency_ms: Option<f32>,
) -> Element<'a, FxPanelMsg> {
    let id = slot.slot_id;
    let mut title = row![text(slot.name.clone()).size(12).color(palette::TEXT_1)].spacing(6).align_y(Alignment::Center);
    // Mono-Plugin: läuft je Kanal einmal; das eigene Fenster zeigt den linken.
    if info.is_some_and(|i| i.mono) {
        title = title.push(text(mono_note(info.is_some_and(|i| i.ui))).size(9).color(palette::TEXT_3));
    }
    if let Some(ms) = latency_ms {
        title = title.push(text(format!("Latenz {}", latency_label(ms))).size(9).color(palette::TEXT_3));
    }
    title = title.push(space().width(Length::Fill));
    // Eigene Oberfläche des Plugins (eigenes Fenster), wenn es eine hat.
    if info.is_some_and(|i| i.ui) && !slot.missing {
        title = title.push(
            button(text("OBERFLÄCHE").size(10))
                .padding(Padding::from([3, 10]))
                .style(enbtn(ui_open))
                .on_press(FxPanelMsg::ToggleUi(id)),
        );
    }
    let title = title.push(
        button(text("RESET").size(10)).padding(Padding::from([3, 10])).style(enbtn(false)).on_press(FxPanelMsg::ResetPlugin(id)),
    );
    let Some(info) = info else {
        return column![title, placeholder("Dieses Plugin ist nicht installiert. Es bleibt in der Kette und leitet den Ton unverändert durch.")]
            .spacing(8)
            .into();
    };
    let q = search.trim().to_lowercase();
    let mut list = column![].spacing(5);
    let mut shown = 0;
    for p in info.params.iter().filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.symbol.to_lowercase().contains(&q)) {
        shown += 1;
        let value = slot.params.get(&p.symbol).copied().unwrap_or(p.default);
        let symbol = p.symbol.clone();
        let control: Element<'a, FxPanelMsg> = match p.kind {
            ParamKind::Toggle => {
                let on = value >= 0.5;
                button(text(if on { "ON" } else { "OFF" }).size(10).center())
                    .width(Length::Fixed(48.0))
                    .padding(Padding::from([3, 0]))
                    .style(enbtn(on))
                    .on_press(FxPanelMsg::SetParam(id, symbol, if on { 0.0 } else { 1.0 }))
                    .into()
            }
            ParamKind::Enum => {
                let choices: Vec<Choice> = p.choices.iter().map(|c| Choice { value: c.value, label: c.label.clone() }).collect();
                let current = choices.iter().find(|c| (c.value - value).abs() < 1e-3).cloned();
                pick_list(choices, current, move |c: Choice| FxPanelMsg::SetParam(id, symbol.clone(), c.value))
                    .text_size(10)
                    .padding([2, 6])
                    .width(Length::Fill)
                    .into()
            }
            _ => {
                let p2 = p.clone();
                slider(0.0..=1.0, to_position(p, value), move |t| FxPanelMsg::SetParam(id, symbol.clone(), from_position(&p2, t)))
                    .step(0.001_f32)
                    .height(14)
                    .width(Length::Fill)
                    .style(slider_style)
                    .into()
            }
        };
        let changed = slot.params.contains_key(&p.symbol) && (value - p.default).abs() > 1e-6;
        // Doppelklick auf den Namen setzt den Standardwert.
        let name = mouse_area(
            container(
                text(p.name.clone())
                    .size(10)
                    .color(if changed { palette::TEXT_1 } else { palette::TEXT_2 })
                    .wrapping(iced::widget::text::Wrapping::None),
            )
            .width(Length::Fixed(170.0))
            .clip(true),
        )
        .on_double_click(FxPanelMsg::SetParam(id, p.symbol.clone(), p.default));
        // Schalter und Listen zeigen ihren Wert schon selbst.
        let readout = match p.kind {
            ParamKind::Toggle | ParamKind::Enum => String::new(),
            _ => format_value(p, value),
        };
        list = list.push(
            row![
                name,
                control,
                text(readout)
                    .size(10)
                    .color(palette::TEXT_2)
                    .width(Length::Fixed(80.0))
                    .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    let search_box = text_input("Parameter suchen …", search).on_input(FxPanelMsg::ParamSearch).size(11).padding(5);
    let count = text(format!("{shown} von {} Parametern", info.params.len())).size(9).color(palette::TEXT_3);
    column![title, search_box, count, scrollable(list.padding(Padding { right: 12.0, ..Padding::ZERO })).height(Length::Fill)]
        .spacing(6)
        .into()
}

/// Eintrag einer Auswahlliste.
#[derive(Debug, Clone, PartialEq)]
struct Choice {
    value: f32,
    label: String,
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

fn placeholder<'a>(msg: &'static str) -> Element<'a, FxPanelMsg> {
    container(text(msg).size(11).color(palette::TEXT_3))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
}

fn panel_style(_t: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(palette::BG_2)),
        border: Border { color: palette::BORDER_1, width: 1.0, radius: 6.0.into() },
        text_color: Some(palette::TEXT_1),
        ..container::Style::default()
    }
}

fn divider(_t: &Theme) -> container::Style {
    container::Style { background: Some(Background::Color(palette::BORDER_1)), ..container::Style::default() }
}

fn enbtn(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered);
        let disabled = matches!(status, button::Status::Disabled);
        button::Style {
            background: Some(Background::Color(if active {
                palette::ACCENT_GLOW
            } else if hovered {
                palette::BG_4
            } else {
                palette::BG_3
            })),
            text_color: if disabled {
                palette::BORDER_1
            } else if active {
                palette::ACCENT
            } else {
                palette::TEXT_2
            },
            border: Border { color: if active { palette::ACCENT } else { palette::BORDER_1 }, width: 1.0, radius: 2.0.into() },
            ..button::Style::default()
        }
    }
}

fn row_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if selected {
                palette::ACCENT_GLOW
            } else if hovered {
                palette::BG_4
            } else {
                palette::BG_3
            })),
            text_color: palette::TEXT_1,
            border: Border { color: if selected { palette::ACCENT } else { palette::BG_3 }, width: 1.0, radius: 2.0.into() },
            ..button::Style::default()
        }
    }
}

fn slider_style(_theme: &Theme, status: slider::Status) -> slider::Style {
    use slider::{Handle, HandleShape, Rail, Style};
    let hover = !matches!(status, slider::Status::Active);
    Style {
        rail: Rail {
            backgrounds: (Background::Color(palette::ACCENT), Background::Color(palette::BG_4)),
            width: 3.0,
            border: Border { radius: 1.5.into(), ..Border::default() },
        },
        handle: Handle {
            shape: HandleShape::Rectangle { width: 7, border_radius: 1.5.into() },
            background: Background::Color(if hover { palette::TEXT_1 } else { palette::TEXT_2 }),
            border_width: 0.0,
            border_color: iced::Color::TRANSPARENT,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lm_protocol::ParamChoice;

    fn param(kind: ParamKind, min: f32, max: f32, unit: Option<&str>) -> ParamInfo {
        ParamInfo { symbol: "x".into(), name: "X".into(), min, max, default: min, kind, choices: Vec::new(), unit: unit.map(str::to_string) }
    }

    #[test]
    fn latency_reads_in_ms_with_a_comma() {
        assert_eq!(latency_label(20.0833), "20,1 ms");
        assert_eq!(latency_label(0.0), "0,0 ms");
    }

    #[test]
    fn load_reads_as_percent() {
        assert_eq!(load_label(0.0), "0,0 %");
        assert_eq!(load_label(0.0042), "0,4 %");
        assert_eq!(load_label(0.0996), "10 %");
        assert_eq!(load_label(0.123), "12 %");
        assert_eq!(load_label(1.0), "100 %");
        assert_eq!(load_label(3.0), ">100 %");
    }

    #[test]
    fn log_sliders_put_the_geometric_middle_in_the_middle() {
        let p = param(ParamKind::Log, 20.0, 20_000.0, Some("Hz"));
        assert!((from_position(&p, 0.5) - 632.46).abs() < 0.1);
        for v in [20.0, 100.0, 1000.0, 20_000.0] {
            assert!((from_position(&p, to_position(&p, v)) - v).abs() / v < 1e-4);
        }
    }

    #[test]
    fn linear_and_integer_sliders() {
        let p = param(ParamKind::Float, -12.0, 12.0, Some("dB"));
        assert_eq!(from_position(&p, 0.5), 0.0);
        assert_eq!(to_position(&p, 6.0), 0.75);
        let i = param(ParamKind::Int, 0.0, 3.0, None);
        assert_eq!(from_position(&i, 0.4), 1.0);
        // Log without a positive range falls back to linear.
        let l = param(ParamKind::Log, 0.0, 1.0, None);
        assert_eq!(from_position(&l, 0.25), 0.25);
    }

    #[test]
    fn gain_sliders_move_in_db() {
        // LSP output gain: 0 … +60 dB linear, unit G.
        let p = param(ParamKind::Float, 0.0, 1000.0, Some("G"));
        assert!((to_position(&p, 1.0) - 0.5).abs() < 1e-4, "0 dB in the middle of −60 … +60");
        assert_eq!(from_position(&p, 0.0), 0.0, "far left is −∞");
        assert!((from_position(&p, 0.75) - 31.62).abs() < 0.01, "+30 dB");
        // With a positive minimum the scale starts there.
        let q = param(ParamKind::Log, 0.015_85, 63.1, Some("G"));
        assert!((to_position(&q, 1.0) - 0.5).abs() < 1e-3);
        assert!((from_position(&q, 0.0) - 0.015_85).abs() < 1e-6);
    }

    #[test]
    fn values_read_like_the_plugin_means_them() {
        assert_eq!(format_value(&param(ParamKind::Log, 0.0, 1.0, Some("G")), 0.5), "-6.0 dB");
        assert_eq!(format_value(&param(ParamKind::Float, 0.0, 2000.0, Some("ms")), 20.0), "20.00 ms");
        assert_eq!(format_value(&param(ParamKind::Toggle, 0.0, 1.0, None), 1.0), "ON");
        let mut e = param(ParamKind::Enum, 0.0, 1.0, None);
        e.choices = vec![ParamChoice { value: 0.0, label: "Peak".into() }, ParamChoice { value: 1.0, label: "RMS".into() }];
        assert_eq!(format_value(&e, 1.0), "RMS");
    }

    #[test]
    fn browser_shows_compatible_matches_only() {
        let mk = |name: &str, class: &str, ok: bool| PluginInfo {
            uri: format!("urn:{name}"),
            name: name.into(),
            author: Some("LSP".into()),
            class: class.into(),
            compatible: ok,
            reason: None,
            params: Vec::new(),
            reports_latency: false,
            ui: false,
            mono: false,
        };
        let cat = vec![mk("Gate Stereo", "Gate Plugin", true), mk("Room", "Reverb Plugin", true), mk("SC Gate", "Gate Plugin", false)];
        assert_eq!(matching(&cat, "").len(), 2);
        assert_eq!(matching(&cat, "reverb")[0].name, "Room");
        assert_eq!(matching(&cat, "GATE").len(), 1, "incompatible variant hidden");
        assert_eq!(matching(&cat, "lsp").len(), 2, "author matches");
        assert_eq!(matching(&cat, "  gate   st ")[0].name, "Gate Stereo", "every word, in any field");
        assert!(matching(&cat, "gate reverb").is_empty());
    }
}
