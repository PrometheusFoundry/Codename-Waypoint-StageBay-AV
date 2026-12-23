//! Audio page: what the two views draw for a fresh X32 bank (server-side render).
use cablepath_audio::{Bank, Kind};
use cablepath_desktop_ui::audio_proc_ui::Processing;
use cablepath_desktop_ui::audio_ui::{AudioWorkspace, Ctx, Layer, ProcTab, View};
use leptos::prelude::*;

fn ctx(sel: (Kind, usize), tab: ProcTab, edit: impl FnOnce(&mut Bank)) -> Ctx {
    let mut bank = Bank::x32();
    edit(&mut bank);
    Ctx {
        bank: RwSignal::new(bank),
        sel: RwSignal::new(sel),
        layer: RwSignal::new(Layer::of(sel.0, sel.1)),
        view: RwSignal::new(View::Processing),
        tab: RwSignal::new(tab),
        fine: RwSignal::new(false),
        mute_on: RwSignal::new(true),
        send_to: RwSignal::new(None),
        linked: RwSignal::new(false),
        link_err: RwSignal::new(None),
        dirty: RwSignal::new(0),
    }
}

fn count(h: &str, needle: &str) -> usize {
    h.matches(needle).count()
}

#[test]
fn the_mixer_shows_a_layer_of_sixteen_strips_and_the_main_fader() {
    let h = view! { <AudioWorkspace /> }.to_html();
    // 16 channels plus the main strip, each with its own fader.
    assert_eq!(count(&h, "data-testid=\"strip-ch-"), 16, "{h}");
    assert!(h.contains("data-testid=\"strip-main-1\""));
    assert_eq!(count(&h, "data-testid=\"fader-"), 17);
    // Layer buttons, Fine, Mute Enable, and the six send buttons on the rail.
    for id in [
        "audio-layer-ch1",
        "audio-layer-ch2",
        "audio-layer-aux",
        "audio-layer-mix",
        "audio-layer-mtxmain",
        "audio-layer-dca",
        "audio-fine",
        "audio-mute-enable",
        "audio-send-1",
        "audio-send-6",
    ] {
        assert!(h.contains(&format!("data-testid=\"{id}\"")), "{id}");
    }
    // Per strip: phantom, gate, EQ, comp flags and three curves; a channel has a gain.
    assert!(h.contains("data-testid=\"flag-phantom-ch-1\""));
    assert!(h.contains("data-testid=\"flag-gate_on-ch-16\""));
    assert!(h.contains("data-testid=\"gain-ch-1\""));
    assert!(h.contains("data-c=\"4\""));
    // Off at every start, and nothing says connected.
    assert!(h.contains("Hors ligne"));
}

#[test]
fn a_channel_has_all_three_tabs_and_a_bus_has_no_gate() {
    let ch = view! { <Processing ctx=ctx((Kind::Ch, 3), ProcTab::Gate, |_| {}) /> }.to_html();
    for t in ["gate", "eq", "comp"] {
        assert!(
            ch.contains(&format!("data-testid=\"audio-tab-{t}\"")),
            "{t}"
        );
    }
    assert!(ch.contains("data-testid=\"gate-graph\""));
    assert!(ch.contains("data-testid=\"audio-sends\""));
    assert_eq!(count(&ch, "data-testid=\"send-"), 16);

    let bus = view! { <Processing ctx=ctx((Kind::Bus, 1), ProcTab::Gate, |_| {}) /> }.to_html();
    assert!(!bus.contains("data-testid=\"audio-tab-gate\""));
    // A bus asked for the gate tab lands on the EQ.
    assert!(bus.contains("data-testid=\"eq-graph\""));
    assert!(!bus.contains("data-testid=\"audio-sends\""));
}

#[test]
fn the_eq_view_draws_four_handles_and_a_boost_moves_one() {
    let h = view! { <Processing ctx=ctx((Kind::Ch, 1), ProcTab::Eq, |b| {
        b.set_param(Kind::Ch, 1, "eq_on", 1.0).unwrap();
        b.set_param(Kind::Ch, 1, "eq.2.g", 6.0).unwrap();
        b.set_param(Kind::Ch, 1, "eq.2.f", 1000.0).unwrap();
    }) /> }
    .to_html();
    for b in 1..=4 {
        assert!(h.contains(&format!("data-testid=\"eq-handle-{b}\"")), "{b}");
        assert!(h.contains(&format!("data-testid=\"eq-band-{b}\"")));
    }
    // Band 2 sits at 1 kHz: 56.6 percent across; +6 dB of 18: a third above the middle.
    assert!(h.contains("--x:56.6"), "{h}");
    assert!(h.contains("--y:33.3"), "{h}");
}

#[test]
fn a_dca_has_no_processing_and_says_so() {
    let h = view! { <Processing ctx=ctx((Kind::Dca, 2), ProcTab::Eq, |_| {}) /> }.to_html();
    assert!(!h.contains("data-testid=\"eq-graph\"") && !h.contains("audio-tab-"));
    assert!(h.contains("pas de traitement"));
}
