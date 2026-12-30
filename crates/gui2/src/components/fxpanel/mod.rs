//! FX-Fenster: eigene LV2-Plugins eines Kanals (docs/PlanEigenePlugins.md,
//! Schritt 4).
//!
//! Links die Kette (an/aus, Reihenfolge, entfernen), darunter „+ Plugin“.
//! Rechts entweder die Plugin-Auswahl (Suche über Name, Klasse, Hersteller;
//! nur Plugins, die in einen Kanal passen) oder die Parameter des gewählten
//! Plugins: Regler für Zahlen, Schalter, Auswahllisten.
//!
//! Ein externer Insert (docs/PlanSendReturn.md) steht als Slot in derselben
//! Kette; rechts dann Ziel/Rückweg (andere Programme), Status und Latenz.

pub mod presets;

use crate::theme::t;
use iced::widget::{button, column, container, mouse_area, pick_list, row, scrollable, slider, space, text_input};
use iced::{Alignment, Background, Border, Element, Length, Padding, Theme};

use lm_protocol::{ChainItem, ParamInfo, ParamKind, PluginFormat, PluginInfo, PluginSlot};
use crate::theme::{label, text};
use lm_i18n::tr;


/// Suchfeld der Plugin-Auswahl (bekommt beim Öffnen den Fokus).
pub const SEARCH_ID: &str = "fx-plugin-search";

const PANEL_W: f32 = 760.0;
const PANEL_H: f32 = 460.0;
const CHAIN_W: f32 = 245.0;

#[derive(Debug, Clone)]
pub enum FxPanelMsg {
    Close,
    /// Ganze Kette überbrücken (wie Linksklick auf FX).
    ToggleBypass,
    Select(u32),
    Toggle(u32),
    Remove(u32),
    /// Glied der ganzen Kette (eingebaut oder Plugin) an Position.
    Move(ChainItem, usize),
    /// Ziehen am Griff beginnt (BUG-042); verschoben wird erst beim
    /// Loslassen (`Message::FxDragReleased` → `Move`).
    DragStart(ChainItem),
    /// Beim Ziehen über Zeile n bzw. aus ihr heraus.
    DragOver(usize),
    DragLeave(usize),
    /// Eingebauten Effekt ein-/ausschalten.
    ToggleBuiltIn(ChainItem),
    /// EQ- bzw. DYN-Fenster des eingebauten Effekts öffnen.
    OpenBuiltIn(ChainItem),
    /// Plugin-Auswahl öffnen/schließen.
    Browse,
    Search(String),
    /// Nur Plugins eines Formats zeigen (None = alle).
    Filter(Option<PluginFormat>),
    Add(String),
    ParamSearch(String),
    SetParam(u32, String, f32),
    ResetPlugin(u32),
    /// Eigenes Fenster des Plugins öffnen/schließen.
    ToggleUi(u32),
    DismissError,
    /// Externen Insert anhängen.
    AddExternal,
    /// Ziel des Sends (None = von Hand verbinden).
    ExtSend(u32, Option<String>),
    /// Quelle des Rückwegs (None = von Hand verbinden).
    ExtReturn(u32, Option<String>),
    /// Latenzfeld (Entwurf, gilt mit Enter).
    ExtLatencyInput(String),
    ExtLatencySubmit(u32),
    /// Klick senden und die Rundreise messen.
    ExtMeasure(u32),
    /// Preset-Verwaltung rechts öffnen/schließen.
    TogglePresets,
    Preset(presets::PresetMsg),
}

/// Ein anderes Programm in einer Richtung (Knotenname, Anzeigename).
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub node: String,
    pub label: String,
}

/// Was das Fenster zeigt (Zustand liegt in der App).
pub struct FxView<'a> {
    pub strip_label: &'a str,
    pub strip: lm_protocol::StripId,
    pub slots: &'a [PluginSlot],
    /// Preset-Verwaltung rechts offen (statt Parameter/Auswahl).
    pub presets_open: bool,
    pub preset_menu: &'a presets::PresetMenu,
    pub presets: &'a [String],
    /// Zuletzt geladenes/gespeichertes Preset des Kanals (nur wenn es noch existiert).
    pub current_preset: Option<&'a str>,
    /// Im Effekt-Umschalter ausgeblendete Presets.
    pub presets_hidden: &'a [String],
    /// Ganze Kette in ihrer Reihenfolge (`StripState::chain`, vervollständigt).
    pub chain: Vec<ChainItem>,
    /// Gate, Compressor, EQ eingeschaltet.
    pub built_in_on: [bool; 3],
    pub bypass: bool,
    pub catalog: &'a [PluginInfo],
    pub selected: Option<u32>,
    /// Gezogenes Glied und die Zeile darunter (BUG-042).
    pub drag: Option<(ChainItem, Option<usize>)>,
    pub browsing: bool,
    pub search: &'a str,
    /// Formatfilter der Auswahl (None = alle).
    pub filter: Option<PluginFormat>,
    /// Eingeschaltete Plugin-Formate (⚙ Plugins).
    pub formats: &'a [PluginFormat],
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
    /// Programme mit Eingängen (Ziel eines externen Inserts) …
    pub program_inputs: Vec<Program>,
    /// … und mit Ausgängen (sein Rückweg).
    pub program_outputs: Vec<Program>,
    /// Die Messung des gewählten externen Inserts läuft.
    pub measuring: bool,
    /// Entwurf im Latenzfeld (None = Wert aus dem Slot).
    pub latency_draft: Option<&'a str>,
}

impl<'a> FxView<'a> {
    pub fn preset_ctx(&self) -> presets::Ctx<'a> {
        presets::Ctx { strip: self.strip, has_plugins: !self.slots.is_empty(), presets: self.presets, current: self.current_preset, hidden: self.presets_hidden }
    }
}

/// Anzeigename eines externen Inserts in der Kette.
pub fn external_name() -> String {
    format!("⇄ {}", tr!("External insert"))
}

/// Latenz als Text: „20,1 ms“.
pub fn latency_label(ms: f32) -> String {
    lm_i18n::decimal(format!("{ms:.1} ms"))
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
        lm_i18n::decimal(format!("{pct:.1} %"))
    } else {
        format!("{pct:.0} %")
    }
}

/// Zusatz im Titel eines Mono-Plugins.
pub fn mono_note(has_window: bool) -> &'static str {
    if has_window { tr!("Mono, once per channel (window: left)") } else { tr!("Mono, once per channel") }
}

/// Hinweis im Hauptfenster nach einem unsauberen Ende mit geladenen Plugins.
pub fn safe_mode_banner<'a, M: Clone + 'a>(ok: M) -> Element<'a, M> {
    container(
        row![
            text(tr!(
                "JAMMeeter ended unexpectedly – your own plugins (FX) are switched off. \
                 They can be switched on again one by one in the FX window."
            ))
            .size(11)
            .color(t().danger)
            .width(Length::Fill),
            button(label("OK").size(10)).padding(Padding::from([2, 10])).style(crate::theme::style::filled(enbtn(false))).on_press(ok),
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

/// Plugins, die in einen Kanal passen, zum Formatfilter und zur Suche
/// passen: jedes Wort der Suche kommt in Name, Klasse oder Hersteller vor
/// (Groß/klein egal).
pub fn matching<'a>(catalog: &'a [PluginInfo], search: &str, filter: Option<PluginFormat>) -> Vec<&'a PluginInfo> {
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    catalog
        .iter()
        .filter(|p| p.compatible)
        .filter(|p| filter.is_none_or(|f| p.format == f))
        .filter(|p| {
            let hay = format!("{} {} {}", p.name, p.class, p.author.as_deref().unwrap_or("")).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

// ---- Ansicht ----------------------------------------------------------------

pub fn view<'a>(v: FxView<'a>) -> Element<'a, FxPanelMsg> {
    let header = row![
        crate::theme::style::title(tr!("EFFECTS"), None),
        text(v.strip_label.to_string()).size(12).color(t().panel_text_2),
        space().width(Length::Fill),
        button(
            text(match v.current_preset {
                Some(name) => tr!("PRESET: {name}", name = name),
                None => tr!("PRESETS").to_string(),
            })
            .size(10)
            .wrapping(iced::widget::text::Wrapping::None),
        )
        .padding(Padding::from([4, 10]))
        .style(crate::theme::style::filled(enbtn(v.presets_open)))
        .on_press(FxPanelMsg::TogglePresets),
        text(if v.chain_latency_ms > 0.05 {
            tr!("Latency {latency} (SYNC compensates)", latency = latency_label(v.chain_latency_ms))
        } else {
            String::new()
        })
        .size(10)
        .color(t().panel_text_3),
        button(text(if v.bypass { "BYPASS" } else { tr!("ACTIVE") }).size(10))
            .padding(Padding::from([4, 10]))
            .style(crate::theme::style::filled(enbtn(!v.bypass)))
            .on_press(FxPanelMsg::ToggleBypass),
        button(label("×").size(12).color_maybe(crate::theme::style::label_color(t().panel_text_2)))
            .padding(Padding::from([2, 8]))
            .style(crate::theme::style::filled(enbtn(false)))
            .on_press(FxPanelMsg::Close),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut body = column![header].spacing(10);
    if let Some(err) = v.error {
        body = body.push(
            row![
                text(err.to_string()).size(11).color(t().danger).width(Length::Fill),
                button(label("OK").size(10)).padding(Padding::from([2, 8])).style(crate::theme::style::filled(enbtn(false))).on_press(FxPanelMsg::DismissError),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    let right: Element<'a, FxPanelMsg> = if v.presets_open {
        presets::view(v.preset_menu, &v.preset_ctx(), v.strip_label).map(FxPanelMsg::Preset)
    } else if v.browsing {
        browser(v.catalog, v.search, v.filter, v.formats)
    } else {
        match v.selected.and_then(|id| v.slots.iter().find(|s| s.slot_id == id)) {
            Some(slot) if slot.is_external() => external_view(slot, &v),
            Some(slot) => params_view(
                slot,
                v.formats,
                v.catalog.iter().find(|p| p.uri == slot.uri),
                v.param_search,
                v.ui_open.contains(&slot.slot_id),
                v.latency.iter().find(|(s, _)| *s == slot.slot_id).map(|(_, l)| *l).filter(|l| *l > 0.05),
            ),
            None => placeholder(if v.slots.is_empty() {
                tr!("No plugins yet. Insert one with “+ Plugin”.")
            } else {
                tr!("Click a plugin on the left to see its parameters.")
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

    container(crate::components::elbow::dialog(container(body).padding(12)))
        .width(Length::Fixed(PANEL_W))
        .height(Length::Fixed(PANEL_H))
        .style(panel_style)
        .into()
}

/// Beschriftung eines eingebauten Glieds.
pub fn built_in_name(item: ChainItem) -> &'static str {
    match item {
        ChainItem::Gate => "GATE",
        ChainItem::Comp => "COMP",
        _ => "EQ",
    }
}

/// Griff einer Zeile: hier beginnt das Ziehen (BUG-042).
fn grip<'a>(item: ChainItem) -> Element<'a, FxPanelMsg> {
    iced::widget::mouse_area(
        container(text("⠿").size(12).color(t().panel_text_3)).width(Length::Fixed(12.0)).center_x(Length::Fixed(12.0)),
    )
    .on_press(FxPanelMsg::DragStart(item))
    .interaction(iced::mouse::Interaction::Grab)
    .into()
}

/// Zeile `i` der Kette mit den Ablagelinien darüber und darunter (je 2 px,
/// ersetzen den Zeilenabstand). Beim Ziehen: die gezogene Zeile hervorgehoben,
/// die Linie zeigt, wo das Glied beim Loslassen landet.
fn drag_row<'a>(v: &FxView<'a>, i: usize, item: ChainItem, row: Element<'a, FxPanelMsg>) -> Element<'a, FxPanelMsg> {
    let line = |on: bool| {
        container(space().height(Length::Fixed(2.0))).width(Length::Fill).style(move |_t: &Theme| container::Style {
            background: on.then(|| iced::Background::Color(t().accent)),
            ..container::Style::default()
        })
    };
    let Some((dragged, target)) = v.drag else {
        return column![line(false), row, line(false)].into();
    };
    let from = v.chain.iter().position(|c| *c == dragged);
    let show = target == Some(i) && dragged != item;
    let (above, below) = (show && from.is_some_and(|f| i < f), show && from.is_some_and(|f| i > f));
    let lifted = dragged == item;
    let body = container(row).style(move |_t: &Theme| container::Style {
        background: lifted.then(|| iced::Background::Color(crate::theme::alpha(t().accent, 0.12))),
        ..container::Style::default()
    });
    iced::widget::mouse_area(column![line(above), body, line(below)])
        .on_enter(FxPanelMsg::DragOver(i))
        .on_exit(FxPanelMsg::DragLeave(i))
        .interaction(iced::mouse::Interaction::Grabbing)
        .into()
}

fn chain<'a>(v: &FxView<'a>) -> Element<'a, FxPanelMsg> {
    let n = v.chain.len();
    let mut list = column![];
    let small = |s: &'static str, msg: Option<FxPanelMsg>| {
        let b = button(text(s).size(10).center()).width(Length::Fixed(20.0)).padding(Padding::from([2, 0])).style(crate::theme::style::filled(enbtn(false)));
        match msg {
            Some(m) => b.on_press(m),
            None => b,
        }
    };
    let on_off = |on: bool, lit: bool, msg: FxPanelMsg| {
        button(text(if on { "ON" } else { "OFF" }).size(9).center())
            .width(Length::Fixed(32.0))
            .padding(Padding::from([3, 0]))
            .style(crate::theme::style::filled(enbtn(lit)))
            .on_press(msg)
    };
    for (i, &item) in v.chain.iter().enumerate() {
        let up = small("↑", (i > 0).then(|| FxPanelMsg::Move(item, i - 1)));
        let down = small("↓", (i + 1 < n).then(|| FxPanelMsg::Move(item, i + 1)));
        let ChainItem::Slot(id) = item else {
            // Eingebaut: fest, ohne ×; Klick öffnet EQ bzw. DYN.
            let k = ChainItem::BUILT_IN.iter().position(|b| *b == item).unwrap_or(0);
            let on = v.built_in_on[k];
            list = list.push(drag_row(v, i, item, 
                row![
                    grip(item),
                    on_off(on, on, FxPanelMsg::ToggleBuiltIn(item)),
                    button(
                        row![
                            crate::theme::label(built_in_name(item)).size(11).color(t().panel_text_1),
                            space().width(Length::Fill),
                            text(tr!("built in")).size(9).color(t().panel_text_3).wrapping(iced::widget::text::Wrapping::None),
                        ]
                        .width(Length::Fill)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding(Padding::from([3, 6]))
                    .style(row_button(false))
                    .on_press(FxPanelMsg::OpenBuiltIn(item)),
                    space().width(Length::Fixed(34.0)),
                    up,
                    down,
                    space().width(Length::Fixed(20.0)),
                ]
                .spacing(3)
                .align_y(Alignment::Center)
                .into(),
            ));
            continue;
        };
        let Some(slot) = v.slots.iter().find(|s| s.slot_id == id) else { continue };
        let selected = v.selected == Some(id) && !v.browsing && !v.presets_open;
        let name_color = if slot.missing {
            t().panel_text_3
        } else if selected {
            t().accent
        } else {
            t().panel_text_1
        };
        let label = match format_off(slot, v.formats) {
            _ if slot.is_external() => external_name(),
            Some(f) => tr!("{name} ({format} off)", name = slot.name, format = f.label()),
            None if slot.missing => tr!("{name} (missing)", name = slot.name),
            None => slot.name.clone(),
        };
        list = list.push(drag_row(v, i, item, 
            row![
                grip(item),
                on_off(slot.enabled, slot.enabled && !slot.missing, FxPanelMsg::Toggle(id)),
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
                    let load = v.load.iter().find(|(s, _)| *s == id).map(|(_, l)| *l).filter(|_| slot.enabled && !slot.missing && !slot.is_external());
                    let color = if load.is_some_and(|l| l > LOAD_WARN) { t().danger } else { t().panel_text_3 };
                    text(load.map(load_label).unwrap_or_default())
                        .size(9)
                        .color(color)
                        .width(Length::Fixed(34.0))
                        .align_x(iced::alignment::Horizontal::Right)
                },
                up,
                down,
                small("×", Some(FxPanelMsg::Remove(id))),
            ]
            .spacing(3)
            .align_y(Alignment::Center)
            .into(),
        ));
    }
    let add_label = if v.browsing { tr!("Close selection") } else { "+ Plugin" };
    let add = button(text(add_label).size(11).center().width(Length::Fill))
        .width(Length::Fill)
        .padding(Padding::from([5, 0]))
        .style(crate::theme::style::filled(enbtn(v.browsing)))
        .on_press(FxPanelMsg::Browse);
    let has_external = v.slots.iter().any(|s| s.is_external());
    let add_ext = button(text(tr!("+ External insert")).size(11).center().width(Length::Fill))
        .width(Length::Fill)
        .padding(Padding::from([5, 0]))
        .style(crate::theme::style::filled(enbtn(false)))
        .on_press_maybe((!has_external).then_some(FxPanelMsg::AddExternal));
    column![
        label(tr!("CHAIN (before the fader)")).size(9).color(t().panel_text_3),
        scrollable(list).height(Length::Fill),
        add,
        add_ext,
    ]
    .spacing(8)
    .into()
}

/// Das Format eines Slots, wenn es in den Einstellungen aus ist.
pub fn format_off(slot: &PluginSlot, formats: &[PluginFormat]) -> Option<PluginFormat> {
    if slot.is_external() {
        return None;
    }
    let f = PluginFormat::of_uri(&slot.uri);
    (!formats.contains(&f)).then_some(f)
}

fn browser<'a>(catalog: &'a [PluginInfo], search: &'a str, filter: Option<PluginFormat>, formats: &'a [PluginFormat]) -> Element<'a, FxPanelMsg> {
    let search_box = text_input(tr!("Search plugin (name, type, maker) …"), search).font(crate::theme::font_or_default())
        .id(SEARCH_ID)
        .on_input(FxPanelMsg::Search)
        .size(11)
        .padding(6);
    if formats.is_empty() {
        return column![search_box, placeholder(tr!("No plugin format is switched on (⚙ Plugins)."))].spacing(8).into();
    }
    if catalog.is_empty() {
        return column![search_box, placeholder(tr!("Loading the plugin list …"))].spacing(8).into();
    }
    // Mehrere Formate an: Filter und Formatkennung je Zeile.
    let several = formats.len() > 1;
    let filter = filter.filter(|f| formats.contains(f));
    let found = matching(catalog, search, filter);
    let count = text(tr!("{count} plugins", count = found.len())).size(9).color(t().panel_text_3);
    let head: Element<'a, FxPanelMsg> = if several {
        let chip = |name: &'static str, f: Option<PluginFormat>| {
            button(label(name).size(9))
                .padding(Padding::from([2, 8]))
                .style(crate::theme::style::filled(enbtn(filter == f)))
                .on_press(FxPanelMsg::Filter(f))
        };
        let mut chips = row![chip(tr!("ALL"), None)].spacing(4).align_y(Alignment::Center);
        for f in formats {
            chips = chips.push(chip(f.label(), Some(*f)));
        }
        row![count, space().width(Length::Fill), chips].align_y(Alignment::Center).into()
    } else {
        count.into()
    };
    let mut list = column![].spacing(2);
    for p in found {
        let mut sub = match &p.author {
            Some(a) => format!("{} · {a}", p.class),
            None => p.class.clone(),
        };
        if p.mono {
            sub = format!("Mono · {sub}");
        }
        let mut line = row![
            text(p.name.clone()).size(11).color(t().panel_text_1).width(Length::Fill),
            text(sub).size(9).color(t().panel_text_3),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if several {
            line = line.push(text(p.format.label()).size(8).color(t().panel_text_2).width(Length::Fixed(28.0)).align_x(iced::alignment::Horizontal::Right));
        }
        list = list.push(
            button(line)
            .width(Length::Fill)
            .padding(Padding::from([4, 6]))
            .style(row_button(false))
            .on_press(FxPanelMsg::Add(p.uri.clone())),
        );
    }
    let list = list.padding(Padding { right: 12.0, ..Padding::ZERO });
    column![search_box, head, scrollable(list).height(Length::Fill)].spacing(6).into()
}

fn params_view<'a>(
    slot: &'a PluginSlot,
    formats: &'a [PluginFormat],
    info: Option<&'a PluginInfo>,
    search: &'a str,
    ui_open: bool,
    latency_ms: Option<f32>,
) -> Element<'a, FxPanelMsg> {
    let id = slot.slot_id;
    let mut title = row![text(slot.name.clone()).size(12).color(t().panel_text_1)].spacing(6).align_y(Alignment::Center);
    // Mono-Plugin: läuft je Kanal einmal; das eigene Fenster zeigt den linken.
    if info.is_some_and(|i| i.mono) {
        title = title.push(text(mono_note(info.is_some_and(|i| i.ui))).size(9).color(t().panel_text_3));
    }
    if let Some(ms) = latency_ms {
        title = title.push(text(tr!("Latency {latency}", latency = latency_label(ms))).size(9).color(t().panel_text_3));
    }
    title = title.push(space().width(Length::Fill));
    // Eigene Oberfläche des Plugins (eigenes Fenster), wenn es eine hat.
    if info.is_some_and(|i| i.ui) && !slot.missing {
        title = title.push(
            button(label(tr!("PLUGIN WINDOW")).size(10))
                .padding(Padding::from([3, 10]))
                .style(crate::theme::style::filled(enbtn(ui_open)))
                .on_press(FxPanelMsg::ToggleUi(id)),
        );
    }
    let title = title.push(
        button(label("RESET").size(10)).padding(Padding::from([3, 10])).style(crate::theme::style::filled(enbtn(false))).on_press(FxPanelMsg::ResetPlugin(id)),
    );
    if let Some(f) = format_off(slot, formats) {
        return column![title, placeholder(match f {
            PluginFormat::Lv2 => tr!("LV2 plugins are switched off (⚙ Plugins). This one stays in the chain and passes the sound through unchanged."),
            PluginFormat::Clap => tr!("CLAP plugins are switched off (⚙ Plugins). This one stays in the chain and passes the sound through unchanged."),
        })]
        .spacing(8)
        .into();
    }
    let Some(info) = info else {
        return column![title, placeholder(tr!("This plugin is not installed. It stays in the chain and passes the sound through unchanged."))]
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
                    .style(crate::theme::style::filled(enbtn(on)))
                    .on_press(FxPanelMsg::SetParam(id, symbol, if on { 0.0 } else { 1.0 }))
                    .into()
            }
            ParamKind::Enum => {
                let choices: Vec<Choice> = p.choices.iter().map(|c| Choice { value: c.value, label: c.label.clone() }).collect();
                let current = choices.iter().find(|c| (c.value - value).abs() < 1e-3).cloned();
                pick_list(choices, current, move |c: Choice| FxPanelMsg::SetParam(id, symbol.clone(), c.value)).font(crate::theme::font_or_default())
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
                    .color(if changed { t().panel_text_1 } else { t().panel_text_2 })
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
                    .color(t().panel_text_2)
                    .width(Length::Fixed(80.0))
                    .align_x(iced::alignment::Horizontal::Right),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    let search_box = text_input(tr!("Search parameter …"), search).font(crate::theme::font_or_default()).on_input(FxPanelMsg::ParamSearch).size(11).padding(5);
    let count = text(tr!("{shown} of {total} parameters", shown = shown, total = info.params.len())).size(9).color(t().panel_text_3);
    column![title, search_box, count, scrollable(list.padding(Padding { right: 12.0, ..Padding::ZERO })).height(Length::Fill)]
        .spacing(6)
        .into()
}

/// Auswahl eines Programms für Send oder Rückweg: `None` = von Hand.
#[derive(Debug, Clone, PartialEq)]
struct ProgramChoice {
    node: Option<String>,
    label: String,
}

impl std::fmt::Display for ProgramChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// Einträge der Auswahl: „Von Hand“, die laufenden Programme und ein
/// gewähltes, das gerade nicht läuft.
fn program_choices(programs: &[Program], current: Option<&str>) -> (Vec<ProgramChoice>, ProgramChoice) {
    let by_hand = ProgramChoice { node: None, label: tr!("By hand (patchbay)").into() };
    let mut list = vec![by_hand.clone()];
    list.extend(programs.iter().map(|p| ProgramChoice { node: Some(p.node.clone()), label: p.label.clone() }));
    let selected = match current {
        None => by_hand,
        Some(node) => match list.iter().find(|c| c.node.as_deref() == Some(node)) {
            Some(c) => c.clone(),
            None => {
                let gone = ProgramChoice { node: Some(node.to_string()), label: tr!("{name} (not running)", name = node) };
                list.push(gone.clone());
                gone
            }
        },
    };
    (list, selected)
}

/// Rechte Seite eines externen Inserts: wohin, woher, Status, Latenz.
fn external_view<'a>(slot: &'a PluginSlot, v: &FxView<'a>) -> Element<'a, FxPanelMsg> {
    let id = slot.slot_id;
    let ext = slot.external.clone().unwrap_or_default();
    let title = row![text(external_name()).size(12).color(t().panel_text_1)].spacing(6).align_y(Alignment::Center);
    let intro = text(tr!(
        "Sends the signal to another program (a plugin host such as Carla) and plays what comes back. \
         Without a return the signal passes unchanged."
    ))
    .size(10)
    .color(t().panel_text_2);

    let pick = |programs: &[Program], current: Option<&str>, msg: fn(u32, Option<String>) -> FxPanelMsg| {
        let (list, selected) = program_choices(programs, current);
        pick_list(list, Some(selected), move |c: ProgramChoice| msg(id, c.node))
            .font(crate::theme::font_or_default())
            .text_size(10)
            .padding([3, 6])
            .width(Length::Fill)
    };
    let caption = |s: &'static str| text(s).size(10).color(t().panel_text_2).width(Length::Fixed(110.0));
    let send = row![caption(tr!("Send to")), pick(&v.program_inputs, ext.send_to.as_deref(), FxPanelMsg::ExtSend)]
        .spacing(8)
        .align_y(Alignment::Center);
    let ret = row![caption(tr!("Return from")), pick(&v.program_outputs, ext.return_from.as_deref(), FxPanelMsg::ExtReturn)]
        .spacing(8)
        .align_y(Alignment::Center);
    let status = if ext.connected {
        text(tr!("Return connected")).size(10).color(t().accent)
    } else {
        text(tr!("Return not connected – the signal passes unchanged")).size(10).color(t().panel_text_3)
    };

    let shown = match v.latency_draft {
        Some(d) => d.to_string(),
        None => lm_i18n::decimal(format!("{:.2}", ext.latency_ms)),
    };
    let latency = row![
        caption(tr!("Round trip")),
        text_input("0", &shown)
            .font(crate::theme::font_or_default())
            .on_input(FxPanelMsg::ExtLatencyInput)
            .on_submit(FxPanelMsg::ExtLatencySubmit(id))
            .size(11)
            .padding(4)
            .width(Length::Fixed(70.0)),
        text("ms").size(10).color(t().panel_text_2),
        button(label(if v.measuring { tr!("Measuring …") } else { tr!("MEASURE") }).size(10))
            .padding(Padding::from([3, 10]))
            .style(crate::theme::style::filled(enbtn(v.measuring)))
            .on_press_maybe((!v.measuring).then_some(FxPanelMsg::ExtMeasure(id))),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let note = text(tr!(
        "The round trip lasts at least one audio cycle (PipeWire quantum). SYNC delays the other channels by it. \
         MEASURE sends a click through the program and times its return."
    ))
    .size(9)
    .color(t().panel_text_3);

    column![title, intro, send, ret, status, latency, note].spacing(10).into()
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
    container(text(msg).size(11).color(t().panel_text_3))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
}

fn panel_style(_t: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(t().panel_bg)),
        border: Border { color: t().panel_border, width: crate::theme::s().border, radius: crate::theme::s().radius_dialog.into() },
        text_color: Some(t().panel_text_1),
        ..container::Style::default()
    }
}

fn divider(_t: &Theme) -> container::Style {
    container::Style { background: Some(Background::Color(t().panel_border)), ..container::Style::default() }
}

fn enbtn(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered);
        let disabled = matches!(status, button::Status::Disabled);
        button::Style {
            background: Some(Background::Color(if active {
                t().accent_glow
            } else if hovered {
                t().panel_hover
            } else {
                t().panel_surface
            })),
            text_color: if disabled {
                t().panel_border
            } else if active {
                t().accent_text
            } else {
                t().panel_text_2
            },
            border: Border { color: if active { t().accent } else { t().panel_border }, width: crate::theme::s().border, radius: crate::theme::s().radius_small.into() },
            ..button::Style::default()
        }
    }
}

fn row_button(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(if selected {
                t().accent_glow
            } else if hovered {
                t().panel_hover
            } else {
                t().panel_surface
            })),
            text_color: t().panel_text_1,
            border: Border { color: if selected { t().accent } else { t().panel_surface }, width: crate::theme::s().border, radius: crate::theme::s().radius_small.into() },
            ..button::Style::default()
        }
    }
}

fn slider_style(_theme: &Theme, status: slider::Status) -> slider::Style {
    use slider::{Handle, HandleShape, Rail, Style};
    let hover = !matches!(status, slider::Status::Active);
    Style {
        rail: Rail {
            backgrounds: (Background::Color(t().accent), Background::Color(t().panel_hover)),
            width: 3.0,
            border: Border { radius: 1.5.into(), ..Border::default() },
        },
        handle: Handle {
            shape: HandleShape::Rectangle { width: 7, border_radius: 1.5.into() },
            background: Background::Color(if hover { t().panel_text_1 } else { t().panel_text_2 }),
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
    fn latency_reads_in_ms() {
        // Tests laufen auf Englisch (Dezimalpunkt); Deutsch setzt ein Komma
        // (`lm_i18n::decimal`, dort getestet).
        assert_eq!(latency_label(20.0833), "20.1 ms");
        assert_eq!(latency_label(0.0), "0.0 ms");
    }

    #[test]
    fn load_reads_as_percent() {
        assert_eq!(load_label(0.0), "0.0 %");
        assert_eq!(load_label(0.0042), "0.4 %");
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
            format: lm_protocol::PluginFormat::Lv2,
        };
        let cat = vec![mk("Gate Stereo", "Gate Plugin", true), mk("Room", "Reverb Plugin", true), mk("SC Gate", "Gate Plugin", false)];
        assert_eq!(matching(&cat, "", None).len(), 2);
        assert_eq!(matching(&cat, "reverb", None)[0].name, "Room");
        assert_eq!(matching(&cat, "GATE", None).len(), 1, "incompatible variant hidden");
        assert_eq!(matching(&cat, "lsp", None).len(), 2, "author matches");
        assert_eq!(matching(&cat, "  gate   st ", None)[0].name, "Gate Stereo", "every word, in any field");
        assert!(matching(&cat, "gate reverb", None).is_empty());
    }

    #[test]
    fn browser_filters_by_format() {
        let mk = |name: &str, format: PluginFormat| PluginInfo {
            uri: match format {
                PluginFormat::Lv2 => format!("urn:{name}"),
                PluginFormat::Clap => format!("clap:{name}"),
            },
            name: name.into(),
            author: None,
            class: "Plugin".into(),
            compatible: true,
            reason: None,
            params: Vec::new(),
            reports_latency: false,
            ui: false,
            mono: false,
            format,
        };
        let cat = vec![mk("Comp", PluginFormat::Lv2), mk("Verb", PluginFormat::Clap), mk("Clip", PluginFormat::Clap)];
        assert_eq!(matching(&cat, "", None).len(), 3);
        assert_eq!(matching(&cat, "", Some(PluginFormat::Lv2)).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Comp"]);
        assert_eq!(matching(&cat, "c", Some(PluginFormat::Clap)).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Clip"]);
        let slot = |uri: &str| PluginSlot {
            slot_id: 1,
            uri: uri.into(),
            name: "X".into(),
            enabled: true,
            params: Default::default(),
            missing: true,
            state: None,
            external: None,
        };
        assert_eq!(format_off(&slot("clap:x"), &[PluginFormat::Lv2]), Some(PluginFormat::Clap));
        assert_eq!(format_off(&slot("urn:x"), &[PluginFormat::Lv2]), None);
    }
}
