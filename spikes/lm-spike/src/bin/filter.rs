//! Phase 0 (a)+(b): ein `pw_filter`-Node mit Mono-F32-Ports plus virtuelle Geräte als
//! `support.null-audio-sink`-Adapter im eigenen Kontext.
//!
//! - `lm.spike.sink`   Audio/Sink (Apps spielen hinein), Monitor-Ports an
//! - `lm.spike.mic`    Audio/Source/Virtual (virtuelles Mikrofon)
//! - `lm.spike.engine` pw_filter, Ports `strip.1.FL/FR` (in), `bus.b1.FL/FR` (out);
//!   Durchleitung mit −6 dB, Peak je Eingang wird jede Sekunde ausgegeben.
//! Nach 3 s wird zur Laufzeit ein zweites Eingangspaar `strip.2.FL/FR` hinzugefügt
//! (Risiko „Port-Änderungen am laufenden pw_filter“ aus dem Plan).
//!
//! Links werden von außen mit `pw-link` gesetzt (der LinkManager kommt in Phase 1).
//! Aufruf (privater Daemon): `scripts/with-test-daemon.sh <target>/release/filter <sekunden>`

use std::ffi::{c_void, CString};
use std::ptr;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::Duration;

use pipewire as pw;
use pipewire::main_loop::MainLoopRc;
use pipewire::properties::properties;
use pw::sys as pws;
use libspa::sys as spa;

const MAX_PORTS: usize = 8;
const GAIN: f32 = 0.5; // −6,02 dB

/// Zustand, den der RT-Callback liest. Port-Zeiger werden nur im Hauptthread
/// geschrieben; der Zähler wird mit Release veröffentlicht, nachdem der Zeiger steht.
struct Shared {
    filter: *mut pws::pw_filter,
    inputs: [*mut c_void; MAX_PORTS],
    n_inputs: AtomicUsize,
    outputs: [*mut c_void; 2],
    /// Peak je Eingang als f32-Bits (max seit letztem Auslesen).
    peaks: [AtomicU32; MAX_PORTS],
    cycles: AtomicUsize,
    quantum: AtomicUsize,
}

unsafe extern "C" fn on_process(data: *mut c_void, position: *mut spa::spa_io_position) {
    let s = &*(data as *const Shared);
    let n = if position.is_null() {
        0
    } else {
        (*position).clock.duration as u32
    };
    s.cycles.fetch_add(1, Ordering::Relaxed);
    s.quantum.store(n as usize, Ordering::Relaxed);

    let outs = [
        pws::pw_filter_get_dsp_buffer(s.outputs[0], n) as *mut f32,
        pws::pw_filter_get_dsp_buffer(s.outputs[1], n) as *mut f32,
    ];
    for o in outs {
        if !o.is_null() {
            ptr::write_bytes(o, 0, n as usize);
        }
    }

    let count = s.n_inputs.load(Ordering::Acquire).min(MAX_PORTS);
    for i in 0..count {
        let inp = pws::pw_filter_get_dsp_buffer(s.inputs[i], n) as *const f32;
        if inp.is_null() {
            continue;
        }
        let inp = std::slice::from_raw_parts(inp, n as usize);
        let mut peak = 0.0f32;
        for &v in inp {
            peak = peak.max(v.abs());
        }
        let old = f32::from_bits(s.peaks[i].load(Ordering::Relaxed));
        if peak > old {
            s.peaks[i].store(peak.to_bits(), Ordering::Relaxed);
        }
        // Gerade Eingänge → FL, ungerade → FR (Summe aller Strips auf den Bus).
        let o = outs[i % 2];
        if !o.is_null() {
            let o = std::slice::from_raw_parts_mut(o, n as usize);
            for (d, &v) in o.iter_mut().zip(inp) {
                *d += v * GAIN;
            }
        }
    }
}

unsafe extern "C" fn on_state_changed(
    _data: *mut c_void,
    old: pws::pw_filter_state,
    state: pws::pw_filter_state,
    error: *const std::os::raw::c_char,
) {
    let name = |s| std::ffi::CStr::from_ptr(pws::pw_filter_state_as_string(s)).to_string_lossy();
    let err = if error.is_null() {
        String::new()
    } else {
        format!(" ({})", std::ffi::CStr::from_ptr(error).to_string_lossy())
    };
    println!("filter: {} → {}{err}", name(old), name(state));
}

unsafe fn add_port(
    filter: *mut pws::pw_filter,
    direction: spa::spa_direction,
    name: &str,
    channel: &str,
) -> *mut c_void {
    let props = properties! {
        "format.dsp" => "32 bit float mono audio",
        "port.name" => name,
        "audio.channel" => channel,
    };
    let p = pws::pw_filter_add_port(
        filter,
        direction,
        pws::pw_filter_port_flags_PW_FILTER_PORT_FLAG_MAP_BUFFERS,
        0,
        props.into_raw(),
        ptr::null_mut(),
        0,
    );
    assert!(!p.is_null(), "pw_filter_add_port({name}) fehlgeschlagen");
    p
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let seconds: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(8);
    pw::init();
    let mainloop = MainLoopRc::new(None)?;
    let context = pw::context::ContextRc::new(&mainloop, None)?;
    let core = context.connect_rc(None)?;

    // (b) Virtuelle Geräte. auto-port-config: Ports ohne Session-Manager, Monitor für
    // den Sink (davon liest die Engine), wie beim Meter-Tap unabhängig von WirePlumber.
    let sink = core.create_object::<pw::node::Node>(
        "adapter",
        &properties! {
            "factory.name" => "support.null-audio-sink",
            "node.name" => "lm.spike.sink",
            "node.description" => "LM Spike Sink",
            "media.class" => "Audio/Sink",
            "audio.position" => "[ FL FR ]",
            "object.linger" => "false",
            "state.restore-props" => "false",
            "adapter.auto-port-config" =>
                "{ mode = dsp monitor = true control = false position = preserve }",
        },
    )?;
    let mic = core.create_object::<pw::node::Node>(
        "adapter",
        &properties! {
            "factory.name" => "support.null-audio-sink",
            "node.name" => "lm.spike.mic",
            "node.description" => "LM Spike Mic",
            "media.class" => "Audio/Source/Virtual",
            "audio.position" => "[ FL FR ]",
            "object.linger" => "false",
            "state.restore-props" => "false",
            // monitor = true: ohne Monitor-Ports hat die Quelle keine Ausgänge,
            // aus denen Apps aufnehmen könnten (Phase-0-Befund).
            "adapter.auto-port-config" =>
                "{ mode = dsp monitor = true control = false position = preserve }",
        },
    )?;

    // (a) pw_filter.
    let shared = Box::into_raw(Box::new(Shared {
        filter: ptr::null_mut(),
        inputs: [ptr::null_mut(); MAX_PORTS],
        n_inputs: AtomicUsize::new(0),
        outputs: [ptr::null_mut(); 2],
        peaks: Default::default(),
        cycles: AtomicUsize::new(0),
        quantum: AtomicUsize::new(0),
    }));
    let events = Box::new(pws::pw_filter_events {
        version: pws::PW_VERSION_FILTER_EVENTS,
        destroy: None,
        state_changed: Some(on_state_changed),
        io_changed: None,
        param_changed: None,
        add_buffer: None,
        remove_buffer: None,
        process: Some(on_process),
        drained: None,
        command: None,
    });
    let mut hook: Box<spa::spa_hook> = Box::new(unsafe { std::mem::zeroed() });

    let name = CString::new("lm.spike.engine")?;
    unsafe {
        let props = properties! {
            "node.name" => "lm.spike.engine",
            "node.description" => "LinuxMeeter Engine (Spike)",
            "media.type" => "Audio",
            "media.category" => "Filter",
            "media.role" => "DSP",
            "node.autoconnect" => "false",
            "node.always-process" => "true",
            "state.restore-props" => "false",
        };
        let filter = pws::pw_filter_new(core.as_raw_ptr(), name.as_ptr(), props.into_raw());
        assert!(!filter.is_null(), "pw_filter_new fehlgeschlagen");
        (*shared).filter = filter;
        pws::pw_filter_add_listener(filter, hook.as_mut(), events.as_ref(), shared.cast());

        (*shared).inputs[0] = add_port(filter, spa::SPA_DIRECTION_INPUT, "strip.1.FL", "FL");
        (*shared).inputs[1] = add_port(filter, spa::SPA_DIRECTION_INPUT, "strip.1.FR", "FR");
        (*shared).n_inputs.store(2, Ordering::Release);
        (*shared).outputs[0] = add_port(filter, spa::SPA_DIRECTION_OUTPUT, "bus.b1.FL", "FL");
        (*shared).outputs[1] = add_port(filter, spa::SPA_DIRECTION_OUTPUT, "bus.b1.FR", "FR");

        let rc = pws::pw_filter_connect(
            filter,
            pws::pw_filter_flags_PW_FILTER_FLAG_RT_PROCESS,
            ptr::null_mut(),
            0,
        );
        assert!(rc >= 0, "pw_filter_connect: {rc}");
    }

    // Sekündlicher Bericht; nach 3 s zweites Eingangspaar zur Laufzeit hinzufügen.
    let tick = Rc::new(std::cell::Cell::new(0u64));
    let ml = mainloop.clone();
    let t2 = tick.clone();
    let shared_addr = shared as usize;
    let timer = mainloop.loop_().add_timer(move |_| {
        let s = unsafe { &mut *(shared_addr as *mut Shared) };
        let n = t2.get() + 1;
        t2.set(n);
        let count = s.n_inputs.load(Ordering::Acquire);
        let peaks: Vec<String> = (0..count)
            .map(|i| {
                let p = f32::from_bits(s.peaks[i].swap(0, Ordering::Relaxed));
                format!("{:.2}", 20.0 * p.max(1e-9).log10())
            })
            .collect();
        println!(
            "t={n}s Zyklen={} Quantum={} Eingangs-Peaks dBFS {peaks:?}",
            s.cycles.swap(0, Ordering::Relaxed),
            s.quantum.load(Ordering::Relaxed)
        );
        if n == 3 {
            unsafe {
                s.inputs[2] = add_port(s.filter, spa::SPA_DIRECTION_INPUT, "strip.2.FL", "FL");
                s.inputs[3] = add_port(s.filter, spa::SPA_DIRECTION_INPUT, "strip.2.FR", "FR");
            }
            s.n_inputs.store(4, Ordering::Release);
            println!("strip.2.FL/FR zur Laufzeit hinzugefügt");
        }
        if n >= seconds {
            ml.quit();
        }
    });
    timer
        .update_timer(Some(Duration::from_secs(1)), Some(Duration::from_secs(1)))
        .into_result()?;

    mainloop.run();

    unsafe {
        pws::pw_filter_destroy((*shared).filter);
        drop(Box::from_raw(shared));
    }
    drop((sink, mic, hook, events));
    println!("beendet");
    Ok(())
}
