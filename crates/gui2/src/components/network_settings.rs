//! Netzwerk-Audio (VBAN) im Einstellungsdialog (⚙), docs/PlanNetzwerkAudio.md
//! Phase 3: Hauptschalter, Sender pro Bus, Empfänger pro Port, eintreffende
//! Streams, Hinweise.
//!
//! Textfelder (Streamname, Adresse, Port) sind Entwürfe: Tippen ändert nur
//! den Entwurf, Enter übernimmt ihn (`EngineCommand::UpdateVbanSend` /
//! `UpdateVbanReceiver`). Sonst würde jeder Tastendruck einer halben Adresse
//! einen Fehler oder ein Neuladen des Moduls auslösen. Auswahllisten und
//! Schalter wirken sofort.

use crate::theme::t;
use std::collections::HashMap;
use std::fmt;

use iced::widget::{button, checkbox, column, pick_list, row, text_input, toggler, Space};
use iced::{Alignment, Border, Element, Length, Padding, Theme};
use lm_protocol::{BusId, EngineCommand, NetworkConfig, NetworkStatus, VbanFormat, VbanReceiver, VbanSend};
use crate::theme::{label, text};
use lm_i18n::tr;

/// Puffer (ms), die zur Wahl stehen (Phase 0: so spät kommt der Ton an).
pub const LATENCIES: [u32; 10] = [10, 20, 30, 50, 80, 100, 150, 200, 300, 500];

/// Ein Textfeld eines Senders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    Name,
    Host,
    Port,
}

#[derive(Debug, Clone)]
pub enum NetMsg {
    Enable(bool),
    AddSend(BusId),
    SendBus(u32, BusId),
    SendFormat(u32, VbanFormat),
    SendEnabled(u32, bool),
    SendText(u32, Field, String),
    SendSubmit(u32),
    RemoveSend(u32),
    AddReceiver,
    RecvPort(u32, String),
    RecvSubmit(u32),
    RecvLatency(u32, u32),
    RecvEnabled(u32, bool),
    RecvGuard(u32, bool),
    RemoveReceiver(u32),
    DismissError,
}

/// Entwürfe der Textfelder (nur in der GUI, bis Enter).
#[derive(Debug, Default, Clone)]
pub struct Drafts {
    send: HashMap<(u32, Field), String>,
    recv_port: HashMap<u32, String>,
}

impl Drafts {
    /// Entwürfe von Einträgen, die es nicht mehr gibt, verwerfen.
    pub fn retain(&mut self, net: &NetworkConfig) {
        self.send.retain(|(id, _), _| net.sends.iter().any(|s| s.id == *id));
        self.recv_port.retain(|id, _| net.receivers.iter().any(|r| r.id == *id));
    }
}

/// Ergebnis einer Nachricht: Befehl an die Engine, oder ein Fehler, den die
/// GUI selbst erkennt (z. B. Port keine Zahl).
pub type Outcome = Result<Option<EngineCommand>, String>;

/// Nachricht anwenden. `DismissError` und das Öffnen erledigt `App`.
pub fn update(drafts: &mut Drafts, enabled: bool, net: &NetworkConfig, msg: NetMsg) -> Outcome {
    let send = |id: u32| net.sends.iter().find(|s| s.id == id).cloned();
    let receiver = |id: u32| net.receivers.iter().find(|r| r.id == id).cloned();
    let update_send = |s: VbanSend| Ok(Some(EngineCommand::UpdateVbanSend { send: s }));
    let update_recv = |r: VbanReceiver| Ok(Some(EngineCommand::UpdateVbanReceiver { receiver: r }));
    match msg {
        NetMsg::Enable(on) => Ok((on != enabled).then_some(EngineCommand::SetNetworkEnabled { on })),
        NetMsg::AddSend(bus) => Ok(Some(EngineCommand::AddVbanSend { bus })),
        NetMsg::SendBus(id, bus) => send(id).map_or(Ok(None), |s| update_send(VbanSend { bus, ..s })),
        NetMsg::SendFormat(id, format) => send(id).map_or(Ok(None), |s| update_send(VbanSend { format, ..s })),
        NetMsg::SendEnabled(id, enabled) => send(id).map_or(Ok(None), |s| update_send(VbanSend { enabled, ..s })),
        NetMsg::SendText(id, field, value) => {
            drafts.send.insert((id, field), value);
            Ok(None)
        }
        NetMsg::SendSubmit(id) => {
            let Some(mut s) = send(id) else { return Ok(None) };
            if let Some(name) = drafts.send.remove(&(id, Field::Name)) {
                s.stream_name = name;
            }
            if let Some(host) = drafts.send.remove(&(id, Field::Host)) {
                s.host = host;
            }
            if let Some(port) = drafts.send.remove(&(id, Field::Port)) {
                s.port = parse_port(&port)?;
            }
            update_send(s)
        }
        NetMsg::RemoveSend(id) => {
            drafts.send.retain(|(i, _), _| *i != id);
            Ok(Some(EngineCommand::RemoveVbanSend { id }))
        }
        NetMsg::AddReceiver => Ok(Some(EngineCommand::AddVbanReceiver)),
        NetMsg::RecvPort(id, value) => {
            drafts.recv_port.insert(id, value);
            Ok(None)
        }
        NetMsg::RecvSubmit(id) => {
            let Some(r) = receiver(id) else { return Ok(None) };
            let Some(port) = drafts.recv_port.remove(&id) else { return Ok(None) };
            update_recv(VbanReceiver { port: parse_port(&port)?, ..r })
        }
        NetMsg::RecvLatency(id, latency_ms) => receiver(id).map_or(Ok(None), |r| update_recv(VbanReceiver { latency_ms, ..r })),
        NetMsg::RecvEnabled(id, enabled) => receiver(id).map_or(Ok(None), |r| update_recv(VbanReceiver { enabled, ..r })),
        NetMsg::RecvGuard(id, format_guard) => receiver(id).map_or(Ok(None), |r| update_recv(VbanReceiver { format_guard, ..r })),
        NetMsg::RemoveReceiver(id) => {
            drafts.recv_port.remove(&id);
            Ok(Some(EngineCommand::RemoveVbanReceiver { id }))
        }
        NetMsg::DismissError => Ok(None),
    }
}

fn parse_port(text: &str) -> Result<u16, String> {
    match text.trim().parse::<u16>() {
        Ok(p) if p > 0 => Ok(p),
        _ => Err(tr!("“{text}” is not a port (1–65535).", text = text.trim())),
    }
}

/// Ein Bus in der Auswahlliste eines Senders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusChoice {
    pub id: BusId,
    pub label: String,
}

impl fmt::Display for BusChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.id, self.label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FormatChoice(VbanFormat);

impl FormatChoice {
    const ALL: [FormatChoice; 3] = [FormatChoice(VbanFormat::S16), FormatChoice(VbanFormat::S24), FormatChoice(VbanFormat::F32)];
}

/// Anzeigename eines Formats (Auswahlliste, Titelleiste).
pub fn format_label(f: VbanFormat) -> &'static str {
    match f {
        VbanFormat::S16 => "16 bit",
        VbanFormat::S24 => "24 bit",
        VbanFormat::F32 => "32 float",
    }
}

impl fmt::Display for FormatChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(format_label(self.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Latency(u32);

impl fmt::Display for Latency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ms", self.0)
    }
}

/// Ein eintreffender Stream (Gerät mit `vban:`-Schlüssel).
#[derive(Debug, Clone)]
pub struct Incoming {
    pub label: String,
    pub channels: u32,
    /// Namen der Kanäle, die ihn gewählt haben.
    pub used_by: Vec<String>,
}

pub struct NetView<'a> {
    pub enabled: bool,
    pub net: &'a NetworkConfig,
    pub status: &'a NetworkStatus,
    pub buses: Vec<BusChoice>,
    pub incoming: Vec<Incoming>,
    pub error: Option<&'a str>,
    pub drafts: &'a Drafts,
}

pub fn view(v: NetView<'_>) -> Element<'_, NetMsg> {
    let header = row![
        label(tr!("NETWORK AUDIO (VBAN)")).size(12),
        Space::new().width(Length::Fill),
        toggler(v.enabled).size(16).on_toggle(NetMsg::Enable),
    ]
    .align_y(Alignment::Center);

    let mut content = column![
        header,
        text(tr!(
            "Sends buses to other computers and receives their streams (VBAN, compatible with Voicemeeter). \
             Unencrypted: only for your own network. The firewall must let UDP through on the ports used."
        ))
        .size(11)
        .color(t().panel_text_2),
    ]
    .spacing(8);

    // Hinweise stehen immer im Baum (leer, wenn nichts zu sagen ist): iced
    // merkt sich den Eingabefokus über die Position im Widget-Baum, und eine
    // neu erscheinende Zeile schob ihn sonst in ein anderes Textfeld.
    let off = if v.enabled { String::new() } else { tr!("Off: nothing is loaded and no port is open.").to_string() };
    let foreign = if v.status.foreign_receiver {
        tr!("Another program also receives VBAN. Only one receiver per port gets the packets.").to_string()
    } else {
        String::new()
    };
    let error: Element<'_, NetMsg> = match v.error {
        Some(error) => row![
            text(error.to_string()).size(11).color(t().error).width(Length::Fill),
            small_button("OK", false).on_press(NetMsg::DismissError),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into(),
        None => Space::new().height(0).into(),
    };
    content = content.push(
        column![note(off, t().panel_text_3), note(foreign, t().warn), error].spacing(2),
    );

    // ---- senders ----
    content = content.push(section(tr!("SEND")));
    if v.net.sends.is_empty() {
        content = content.push(label(tr!("No bus sends yet.")).size(11).color(t().panel_text_3));
    }
    for s in &v.net.sends {
        content = content.push(send_row(&v, s));
    }
    let free_bus = v.buses.first().map(|b| b.id);
    content = content.push(row![
        Space::new().width(Length::Fill),
        small_button(tr!("+ SEND"), false).on_press_maybe(free_bus.map(NetMsg::AddSend)),
    ]);

    // ---- receivers ----
    content = content.push(section(tr!("RECEIVE")));
    for r in &v.net.receivers {
        content = content.push(receiver_row(&v, r));
    }
    content = content.push(row![Space::new().width(Length::Fill), small_button(tr!("+ RECEIVER"), false).on_press(NetMsg::AddReceiver)]);

    content = content.push(section(tr!("INCOMING STREAMS")));
    if v.incoming.is_empty() {
        content = content.push(
            text(if v.enabled && !v.status.active_receivers.is_empty() {
                tr!("None at the moment.")
            } else {
                tr!("Appear here while a receiver runs.")
            })
            .size(11)
            .color(t().panel_text_3),
        );
    } else {
        for s in &v.incoming {
            let used = if s.used_by.is_empty() {
                tr!("choose it as the device of a hardware strip").to_string()
            } else {
                format!("in {}", s.used_by.join(", "))
            };
            content = content.push(
                row![
                    text(s.label.clone()).size(12).width(Length::Fill),
                    text(tr!("{count} ch · {used}", count = s.channels, used = used)).size(11).color(t().panel_text_2),
                ]
                .spacing(8),
            );
        }
    }

    content.width(Length::Fill).into()
}

fn send_row<'a>(v: &NetView<'a>, s: &'a VbanSend) -> Element<'a, NetMsg> {
    let id = s.id;
    let draft = |field: Field, current: String| v.drafts.send.get(&(id, field)).cloned().unwrap_or(current);
    let dirty = [Field::Name, Field::Host, Field::Port].iter().any(|f| v.drafts.send.contains_key(&(id, *f)));
    let active = v.status.active_sends.contains(&id);
    let bus = v.buses.iter().find(|b| b.id == s.bus).cloned();
    let field = |placeholder: &str, field: Field, current: String, width: f32| {
        let changed = v.drafts.send.contains_key(&(id, field));
        text_input(placeholder, &draft(field, current)).font(crate::theme::font_or_default())
            .on_input(move |t| NetMsg::SendText(id, field, t))
            .on_submit(NetMsg::SendSubmit(id))
            .size(12)
            .padding(Padding::from([3, 5]))
            .width(Length::Fixed(width))
            .style(move |t: &Theme, st| input_style(t, st, changed))
    };
    let state = if !v.enabled || !s.enabled {
        (tr!("off"), t().panel_text_3)
    } else if active {
        (tr!("sending"), t().accent)
    } else if s.host.is_empty() {
        (tr!("needs an address"), t().warn)
    } else {
        (tr!("not running"), t().error)
    };
    column![
        row![
            pick_list(v.buses.clone(), bus, move |b: BusChoice| NetMsg::SendBus(id, b.id)).font(crate::theme::font_or_default()).text_size(12).width(Length::Fixed(120.0)),
            field(tr!("Stream name"), Field::Name, s.stream_name.clone(), 110.0),
            label("→").size(12).color(t().panel_text_3),
            field(tr!("IP address"), Field::Host, s.host.clone(), 120.0),
            label(":").size(12).color(t().panel_text_3),
            field("Port", Field::Port, s.port.to_string(), 52.0),
            small_button("×", false).on_press(NetMsg::RemoveSend(id)),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
        row![
            pick_list(FormatChoice::ALL, Some(FormatChoice(s.format)), move |f: FormatChoice| NetMsg::SendFormat(id, f.0)).font(crate::theme::font_or_default())
                .text_size(11)
                .width(Length::Fixed(90.0)),
            checkbox(s.enabled).font(crate::theme::font_or_default()).label(tr!("on")).text_size(11).on_toggle(move |on| NetMsg::SendEnabled(id, on)),
            Space::new().width(Length::Fill),
            text(if dirty { tr!("Enter applies") } else { "" }).size(10).color(t().accent),
            text(state.0).size(11).color(state.1),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(4)
    .into()
}

fn receiver_row<'a>(v: &NetView<'a>, r: &'a VbanReceiver) -> Element<'a, NetMsg> {
    let id = r.id;
    let changed = v.drafts.recv_port.contains_key(&id);
    let port = v.drafts.recv_port.get(&id).cloned().unwrap_or_else(|| r.port.to_string());
    let active = v.status.active_receivers.contains(&id);
    let mut latencies: Vec<Latency> = LATENCIES.iter().copied().map(Latency).collect();
    if !LATENCIES.contains(&r.latency_ms) {
        latencies.push(Latency(r.latency_ms));
        latencies.sort_by_key(|l| l.0);
    }
    let state = if !v.enabled || !r.enabled {
        (tr!("off"), t().panel_text_3)
    } else if active {
        (tr!("listening"), t().accent)
    } else {
        (tr!("not running"), t().error)
    };
    let line = row![
        label(tr!("UDP port")).size(12),
        text_input("6980", &port).font(crate::theme::font_or_default())
            .on_input(move |t| NetMsg::RecvPort(id, t))
            .on_submit(NetMsg::RecvSubmit(id))
            .size(12)
            .padding(Padding::from([3, 5]))
            .width(Length::Fixed(60.0))
            .style(move |t: &Theme, st| input_style(t, st, changed)),
        label(tr!("buffer")).size(12),
        pick_list(latencies, Some(Latency(r.latency_ms)), move |l: Latency| NetMsg::RecvLatency(id, l.0)).font(crate::theme::font_or_default())
            .text_size(12)
            .width(Length::Fixed(80.0)),
        checkbox(r.enabled).font(crate::theme::font_or_default()).label(tr!("on")).text_size(11).on_toggle(move |on| NetMsg::RecvEnabled(id, on)),
        Space::new().width(Length::Fill),
        text(state.0).size(11).color(state.1),
        small_button("×", false).on_press(NetMsg::RemoveReceiver(id)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    let guard = checkbox(r.format_guard)
        .font(crate::theme::font_or_default())
        .label(tr!("Catch format changes (restarts a stream when its sender switches 16/24 bit/float)"))
        .text_size(11)
        .on_toggle(move |on| NetMsg::RecvGuard(id, on));
    column![line, guard].spacing(4).into()
}

/// Hinweiszeile; leer = kein Platz (aber ein Element, siehe `view`).
fn note(message: String, color: iced::Color) -> Element<'static, NetMsg> {
    if message.is_empty() {
        Space::new().height(0).into()
    } else {
        text(message).size(11).color(color).into()
    }
}

fn section(label: &str) -> Element<'_, NetMsg> {
    text(label).size(10).color(t().panel_text_3).into()
}

fn small_button(label: &str, accent: bool) -> button::Button<'_, NetMsg> {
    button(text(label).size(10)).padding(Padding::from([3, 8])).style(crate::theme::style::filled(panel_button(accent)))
}


fn input_style(theme: &Theme, status: text_input::Status, changed: bool) -> text_input::Style {
    let mut s = text_input::default(theme, status);
    s.background = iced::Background::Color(t().panel_surface);
    s.border = Border { color: if changed { t().accent } else { t().panel_border }, width: crate::theme::s().border, radius: crate::theme::s().radius_small.into() };
    s.value = t().panel_text_1;
    s
}

pub(crate) fn panel_button(accent: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let hovered = matches!(status, button::Status::Hovered);
        let disabled = matches!(status, button::Status::Disabled);
        button::Style {
            background: Some(iced::Background::Color(if hovered { t().panel_hover } else { t().panel_surface })),
            text_color: if disabled {
                t().panel_text_3
            } else if accent {
                t().accent
            } else {
                t().panel_text_2
            },
            border: Border { color: if accent && !disabled { t().accent } else { t().panel_border }, width: crate::theme::s().border, radius: crate::theme::s().radius_small.into() },
            ..button::Style::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net() -> NetworkConfig {
        let mut n = NetworkConfig::default();
        n.sends.push(VbanSend { host: "192.168.1.20".into(), ..n.new_send(BusId::A1) });
        n
    }

    #[test]
    fn typing_only_drafts_and_enter_sends_the_whole_entry() {
        let (mut d, n) = (Drafts::default(), net());
        assert!(matches!(update(&mut d, true, &n, NetMsg::SendText(1, Field::Host, "192.168.".into())), Ok(None)));
        assert!(matches!(update(&mut d, true, &n, NetMsg::SendText(1, Field::Name, "Studio".into())), Ok(None)));
        let Ok(Some(EngineCommand::UpdateVbanSend { send })) = update(&mut d, true, &n, NetMsg::SendSubmit(1)) else { panic!() };
        assert_eq!((send.host.as_str(), send.stream_name.as_str(), send.port), ("192.168.", "Studio", 6980), "the engine checks the address");
        assert!(d.send.is_empty(), "drafts are consumed");
    }

    #[test]
    fn a_port_that_is_no_number_stays_in_the_gui() {
        let (mut d, n) = (Drafts::default(), net());
        update(&mut d, true, &n, NetMsg::SendText(1, Field::Port, "69x0".into())).unwrap();
        assert!(update(&mut d, true, &n, NetMsg::SendSubmit(1)).is_err());
        update(&mut d, true, &n, NetMsg::RecvPort(1, "0".into())).unwrap();
        assert!(update(&mut d, true, &n, NetMsg::RecvSubmit(1)).is_err());
        update(&mut d, true, &n, NetMsg::RecvPort(1, " 6990 ".into())).unwrap();
        let Ok(Some(EngineCommand::UpdateVbanReceiver { receiver })) = update(&mut d, true, &n, NetMsg::RecvSubmit(1)) else { panic!() };
        assert_eq!(receiver.port, 6990);
    }

    #[test]
    fn switches_and_lists_act_at_once() {
        let (mut d, n) = (Drafts::default(), net());
        assert!(matches!(update(&mut d, true, &n, NetMsg::Enable(true)), Ok(None)), "already on");
        assert!(matches!(update(&mut d, true, &n, NetMsg::Enable(false)), Ok(Some(EngineCommand::SetNetworkEnabled { on: false }))));
        let Ok(Some(EngineCommand::UpdateVbanSend { send })) = update(&mut d, true, &n, NetMsg::SendFormat(1, VbanFormat::S24)) else { panic!() };
        assert_eq!(send.format, VbanFormat::S24);
        let Ok(Some(EngineCommand::UpdateVbanReceiver { receiver })) = update(&mut d, true, &n, NetMsg::RecvLatency(1, 20)) else { panic!() };
        assert_eq!(receiver.latency_ms, 20);
        let Ok(Some(EngineCommand::UpdateVbanReceiver { receiver })) = update(&mut d, true, &n, NetMsg::RecvGuard(1, true)) else { panic!() };
        assert!(receiver.format_guard, "the option travels in UpdateVbanReceiver");
        assert!(matches!(update(&mut d, true, &n, NetMsg::SendBus(9, BusId::B1)), Ok(None)), "unknown sender");
    }

    #[test]
    fn drafts_of_removed_entries_go() {
        let (mut d, mut n) = (Drafts::default(), net());
        update(&mut d, true, &n, NetMsg::SendText(1, Field::Host, "10.0.0.9".into())).unwrap();
        update(&mut d, true, &n, NetMsg::RecvPort(1, "7000".into())).unwrap();
        n.sends.clear();
        n.receivers.clear();
        d.retain(&n);
        assert!(d.send.is_empty() && d.recv_port.is_empty());
    }
}
