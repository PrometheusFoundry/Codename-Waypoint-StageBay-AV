//! Audio workspace, laid out like a touring mixer app: a Mixer view of channel
//! strips (colour tags, gain, +48 / phase / gate / EQ / compressor flags, three
//! small curves, mute, solo, pan, fader) with layer buttons, Fine and Mute Enable on
//! the right, and a Processing view (EQ graph with Gate / PEQ / Compressor tabs,
//! a row of strips, sends) in `audio_proc_ui`. The model is `cablepath-audio`; a
//! switch (off at every start) links it to an X32/M32-family console at a local IPv4
//! address over OSC (`app-core::audiolink`). Offline, nothing is sent.

use crate::audio_curves as curves;
use crate::audio_fader::Fader;
use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_audio::scene::Scene;
use cablepath_audio::{Bank, Kind, Strip, fader};
use leptos::prelude::*;

/// Page label of a strip family.
pub fn kind_label(k: Kind) -> &'static str {
    match k {
        Kind::Ch => tr("Canaux"),
        Kind::AuxIn => tr("Aux in"),
        Kind::Bus => tr("Bus"),
        Kind::Mtx => tr("Matrices"),
        Kind::Main => tr("Principal"),
        Kind::Dca => tr("DCA"),
    }
}

/// Fader position 0..=1000 (slider) from the console's 0.0..=1.0.
pub fn to_slider(level: f32) -> u32 {
    (level.clamp(0.0, 1.0) * 1000.0).round() as u32
}

pub fn from_slider(v: &str) -> f32 {
    v.parse::<f32>()
        .map(|x| (x / 1000.0).clamp(0.0, 1.0))
        .unwrap_or(0.0)
}

/// Slider position of a pan typed as `L20`, `C`, `R35` or a number from -100 to 100.
pub fn parse_pan(t: &str) -> Option<f32> {
    let t = t.trim().to_uppercase();
    let v = if t == "C" {
        0.0
    } else if let Some(x) = t.strip_prefix(['L', 'G']) {
        -x.trim().parse::<f32>().ok()?
    } else if let Some(x) = t.strip_prefix(['R', 'D']) {
        x.trim().parse::<f32>().ok()?
    } else {
        t.parse::<f32>().ok()?
    };
    (v.is_finite() && v.abs() <= 100.0).then_some((v / 100.0 + 1.0) / 2.0)
}

/// A pan as a console writes it: `L20`, `C`, `R35`.
pub fn pan_label(p: f32) -> String {
    let v = ((p.clamp(0.0, 1.0) * 2.0 - 1.0) * 100.0).round() as i32;
    match v {
        0 => "C".into(),
        v if v < 0 => format!("L{}", -v),
        v => format!("R{v}"),
    }
}

/// A level typed in dB (`-6`, `-6,5`, `-inf`).
pub fn parse_db(t: &str) -> Option<f32> {
    let t = t.trim().to_lowercase().replace(',', ".");
    let t = t.trim_end_matches("db").trim();
    if t == "-inf" || t == "inf" {
        return Some(0.0);
    }
    let v = t.parse::<f32>().ok()?;
    v.is_finite().then(|| fader::db_to_level(v))
}

/// A strip's number as printed under it: `Ch 1`, `Bus 3`, `ST`, `DCA 2`.
pub fn short_label(k: Kind, n: usize) -> String {
    match k {
        Kind::Ch => format!("Ch {n}"),
        Kind::AuxIn => format!("Aux {n}"),
        Kind::Bus => format!("Mix {n}"),
        Kind::Mtx => format!("Mtx {n}"),
        Kind::Main => if n <= 1 { "ST" } else { "M/C" }.into(),
        Kind::Dca => format!("DCA {n}"),
    }
}

/// The layer buttons: which strips fill the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Ch1,
    Ch2,
    Aux,
    Mix,
    MtxMain,
    Dca,
}

impl Layer {
    pub const ALL: [Layer; 6] = [
        Layer::Ch1,
        Layer::Ch2,
        Layer::Aux,
        Layer::Mix,
        Layer::MtxMain,
        Layer::Dca,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Layer::Ch1 => "ch1",
            Layer::Ch2 => "ch2",
            Layer::Aux => "aux",
            Layer::Mix => "mix",
            Layer::MtxMain => "mtxmain",
            Layer::Dca => "dca",
        }
    }

    pub fn strips(self) -> Vec<(Kind, usize)> {
        let of = |k: Kind, r: std::ops::RangeInclusive<usize>| r.map(move |n| (k, n));
        match self {
            Layer::Ch1 => of(Kind::Ch, 1..=16).collect(),
            Layer::Ch2 => of(Kind::Ch, 17..=32).collect(),
            Layer::Aux => of(Kind::AuxIn, 1..=8).collect(),
            Layer::Mix => of(Kind::Bus, 1..=16).collect(),
            Layer::MtxMain => of(Kind::Mtx, 1..=6).chain(of(Kind::Main, 1..=2)).collect(),
            Layer::Dca => of(Kind::Dca, 1..=8).collect(),
        }
    }

    /// The layer a strip lives on.
    pub fn of(k: Kind, n: usize) -> Layer {
        match k {
            Kind::Ch if n <= 16 => Layer::Ch1,
            Kind::Ch => Layer::Ch2,
            Kind::AuxIn => Layer::Aux,
            Kind::Bus => Layer::Mix,
            Kind::Mtx | Kind::Main => Layer::MtxMain,
            Kind::Dca => Layer::Dca,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Mixer,
    Processing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcTab {
    Gate,
    Eq,
    Comp,
}

/// Buses the Mix 1-3 and IEM 1-3 buttons put on the faders.
pub const SEND_BUTTONS: [(&str, usize); 6] = [
    ("Mix 1", 1),
    ("Mix 2", 2),
    ("Mix 3", 3),
    ("IEM 1", 4),
    ("IEM 2", 5),
    ("IEM 3", 6),
];

/// The page while another one shows: the strips are not saved in the project, but changing
/// pages must not lose them.
#[derive(Clone)]
struct Kept {
    bank: Bank,
    sel: (Kind, usize),
    layer: Layer,
    view: View,
    tab: ProcTab,
    fine: bool,
    mute_on: bool,
    send_to: Option<usize>,
    host: String,
}

thread_local! {
    static KEPT: std::cell::RefCell<Option<Kept>> = const { std::cell::RefCell::new(None) };
}

/// Everything the two views share. Signals only, so it is `Copy`.
#[derive(Clone, Copy)]
pub struct Ctx {
    pub bank: RwSignal<Bank>,
    pub sel: RwSignal<(Kind, usize)>,
    pub layer: RwSignal<Layer>,
    pub view: RwSignal<View>,
    pub tab: RwSignal<ProcTab>,
    pub fine: RwSignal<bool>,
    /// Mute Enable: when off, the mute buttons are locked against stray taps.
    pub mute_on: RwSignal<bool>,
    /// Faders show the sends to this bus (1-based) instead of the channel levels.
    pub send_to: RwSignal<Option<usize>>,
    pub linked: RwSignal<bool>,
    pub link_err: RwSignal<Option<String>>,
    /// Bumped by every edit the user makes (not by what the console reports): the project save follows it.
    pub dirty: RwSignal<u64>,
}

impl Ctx {
    pub fn strip(&self, k: Kind, n: usize) -> Option<Strip> {
        self.bank.with(|b| b.of(k).nth(n - 1).cloned())
    }

    /// One processing value of a strip, natural units.
    pub fn param(&self, k: Kind, n: usize, what: &str) -> f32 {
        self.bank.with(|b| {
            b.of(k)
                .nth(n - 1)
                .and_then(|s| s.proc.get(what))
                .unwrap_or(0.0)
        })
    }

    /// Note a user edit: the strips are saved with the project shortly after.
    pub fn touch(&self) {
        self.dirty.update(|d| *d += 1);
    }

    pub fn flag(&self, k: Kind, n: usize, what: &str) -> bool {
        self.param(k, n, what) >= 0.5
    }

    fn send(&self, k: Kind, n: usize, what: &str, v: f32) {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        if self.linked.get_untracked() {
            let (what, link_err) = (what.to_string(), self.link_err);
            leptos::task::spawn_local(async move {
                if let Err(e) = crate::api::audio_set(k.code(), n, &what, v).await {
                    link_err.set(Some(e));
                }
            });
        }
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        let _ = (k, n, what, v);
    }

    pub fn set_fader(&self, k: Kind, n: usize, v: f32) {
        self.bank.update(|b| {
            b.set_fader(k, n, v);
        });
        self.send(k, n, "fader", v);
        self.touch();
    }

    pub fn set_pan(&self, k: Kind, n: usize, v: f32) {
        self.bank.update(|b| {
            b.set_pan(k, n, v);
        });
        self.send(k, n, "pan", v);
        self.touch();
    }

    pub fn set_muted(&self, k: Kind, n: usize, m: bool) {
        self.bank.update(|b| {
            b.set_muted(k, n, m);
        });
        self.send(k, n, "on", if m { 0.0 } else { 1.0 });
        self.touch();
    }

    /// Processing value (see `cablepath_audio::Proc`); phantom and solo stay local.
    pub fn set_param(&self, k: Kind, n: usize, what: &str, v: f32) {
        let mut ok = false;
        self.bank
            .update(|b| ok = b.set_param(k, n, what, v).is_ok());
        if ok {
            // Send what was kept, not what was asked: clamped like the console will.
            let kept = self.param(k, n, what);
            self.send(k, n, what, kept);
            // Solo is a live state, not part of the saved strips.
            if what != "solo" {
                self.touch();
            }
        }
    }

    /// What the fader of this strip shows and moves: its send to the chosen bus, or its level.
    pub fn level(&self, k: Kind, n: usize) -> f32 {
        match self.send_to.get() {
            Some(bus) if k.has_sends() => self.param(k, n, &format!("send.{bus}")),
            _ => self.strip(k, n).map_or(0.0, |s| s.fader),
        }
    }

    pub fn set_level(&self, k: Kind, n: usize, v: f32) {
        match self.send_to.get_untracked() {
            Some(bus) if k.has_sends() => self.set_param(k, n, &format!("send.{bus}"), v),
            _ => self.set_fader(k, n, v),
        }
    }

    pub fn open(&self, k: Kind, n: usize, tab: ProcTab) {
        self.sel.set((k, n));
        self.tab.set(tab);
        self.view.set(View::Processing);
    }
}

/// A flag button (`+48`, `EQ`...): lit when the value is on.
pub fn flag_button(
    ctx: Ctx,
    k: Kind,
    n: usize,
    what: &'static str,
    label: &'static str,
    title: &'static str,
) -> impl IntoView {
    view! {
        <button type="button" class="au-flag" data-what=what
            data-testid=format!("flag-{what}-{}-{n}", k.code())
            title=title
            aria-pressed=move || ctx.flag(k, n, what).to_string()
            on:click=move |e| {
                e.stop_propagation();
                let on = ctx.flag(k, n, what);
                ctx.set_param(k, n, what, if on { 0.0 } else { 1.0 });
            }>{label}</button>
    }
}

#[component]
fn MixerStrip(ctx: Ctx, k: Kind, n: usize, #[prop(default = true)] scale: bool) -> impl IntoView {
    let name = move || ctx.strip(k, n).map(|s| s.name).unwrap_or_default();
    let color = move || ctx.param(k, n, "color") as u8;
    let on = move || ctx.strip(k, n).is_some_and(|s| s.on);
    let pan = move || ctx.strip(k, n).map_or(0.5, |s| s.pan);
    let has_pan = !matches!(k, Kind::Dca | Kind::Main);
    let sends_mode = move || ctx.send_to.get().is_some() && k.has_sends();
    let level = Signal::derive(move || ctx.level(k, n));
    view! {
        <div class="au-strip" class:au-sel=move || ctx.sel.get() == (k, n)
            data-c=move || color().to_string()
            data-kind=k.code() data-testid=format!("strip-{}-{n}", k.code())
            on:pointerdown=move |_| ctx.sel.set((k, n))
            on:focusin=move |_| ctx.sel.set((k, n))>
            <div class="au-tag au-top" title=name>{short_label(k, n)}</div>
            <div class="au-gain">
                {k.has_preamp().then(|| view! {
                    <span class="au-gain-val">{move || format!("{:.1} dB", ctx.param(k, n, "gain"))}</span>
                    <input type="range" min="-18" max="18" step="0.5" class="au-gain-in"
                        aria-label=move || format!("{} {}", tr("Gain"), name())
                        data-testid=format!("gain-{}-{n}", k.code())
                        prop:value=move || ctx.param(k, n, "gain").to_string()
                        on:dblclick=move |_| ctx.set_param(k, n, "gain", 0.0)
                        on:input=move |e| { if let Ok(v) = event_target_value(&e).parse::<f32>() { ctx.set_param(k, n, "gain", v); } } />
                })}
            </div>
            <div class="au-flags">
                {k.has_preamp().then(|| flag_button(ctx, k, n, "phantom", "+48", "+48 V"))}
                {k.has_preamp().then(|| flag_button(ctx, k, n, "phase", "\u{d8}", "Phase"))}
                {k.has_gate().then(|| flag_button(ctx, k, n, "gate_on", "G", "Gate"))}
                {k.has_eq().then(|| flag_button(ctx, k, n, "eq_on", "EQ", "EQ"))}
                {k.has_dyn().then(|| flag_button(ctx, k, n, "dyn_on", "C", "Comp"))}
            </div>
            <div class="au-curves">
                {(!k.has_gate()).then(|| view! { <div class="au-curve au-gap" aria-hidden="true"></div> })}
                {k.has_gate().then(|| view! {
                    <button type="button" class="au-curve" class:au-off=move || !ctx.flag(k, n, "gate_on")
                        aria-label=tr("Gate") title=tr("Gate")
                        on:click=move |_| ctx.open(k, n, ProcTab::Gate)>
                        <svg viewBox="0 0 80 40" preserveAspectRatio="none" aria-hidden="true">
                            <path d=move || {
                                let g = ctx.strip(k, n).map(|s| s.proc.gate).unwrap_or(cablepath_audio::Proc::default().gate);
                                curves::gate_path(&g, 80.0, 40.0)
                            } />
                        </svg>
                    </button>
                })}
                {k.has_eq().then(|| view! {
                    <button type="button" class="au-curve" class:au-off=move || !(ctx.flag(k, n, "eq_on") || ctx.flag(k, n, "hpf_on"))
                        aria-label="EQ" title="EQ"
                        on:click=move |_| ctx.open(k, n, ProcTab::Eq)>
                        <svg viewBox="0 0 80 40" preserveAspectRatio="none" aria-hidden="true">
                            <path d=move || ctx.strip(k, n).map(|s| curves::eq_path(&s.proc, 80.0, 40.0)).unwrap_or_default() />
                        </svg>
                    </button>
                })}
                {k.has_dyn().then(|| view! {
                    <button type="button" class="au-curve" class:au-off=move || !ctx.flag(k, n, "dyn_on")
                        aria-label=tr("Compresseur") title=tr("Compresseur")
                        on:click=move |_| ctx.open(k, n, ProcTab::Comp)>
                        <svg viewBox="0 0 80 40" preserveAspectRatio="none" aria-hidden="true">
                            <path d=move || {
                                let d = ctx.strip(k, n).map(|s| s.proc.dynamics).unwrap_or(cablepath_audio::Proc::default().dynamics);
                                curves::dyn_path(&d, 80.0, 40.0)
                            } />
                        </svg>
                    </button>
                })}
            </div>
            <div class="au-tag au-name" data-testid=format!("name-{}-{n}", k.code()) title=name>{name}</div>
            <button type="button" class="au-mute" class:au-muted=move || !on()
                data-testid=format!("mute-{}-{n}", k.code())
                disabled=move || !ctx.mute_on.get()
                aria-pressed=move || (!on()).to_string()
                on:click=move |_| ctx.set_muted(k, n, on())>{tr("Mute")}</button>
            <button type="button" class="au-solo" data-testid=format!("solo-{}-{n}", k.code())
                aria-pressed=move || ctx.flag(k, n, "solo").to_string()
                on:click=move |_| { let s = ctx.flag(k, n, "solo"); ctx.set_param(k, n, "solo", if s { 0.0 } else { 1.0 }); }>{tr("Solo")}</button>
            <div class="au-panrow">
                {has_pan.then(|| view! {
                    <input type="range" class="au-pan" min="0" max="1000"
                        aria-label=move || format!("{} {}", tr("Pan"), name())
                        title=tr("Double-cliquer pour recentrer")
                        data-testid=format!("pan-{}-{n}", k.code())
                        prop:value=move || to_slider(pan())
                        on:dblclick=move |_| ctx.set_pan(k, n, 0.5)
                        on:input=move |e| ctx.set_pan(k, n, from_slider(&event_target_value(&e))) />
                    <span class="au-pan-val">{move || pan_label(pan())}</span>
                })}
            </div>
            <Fader level=level on_set=Callback::new(move |v| ctx.set_level(k, n, v))
                fine=ctx.fine scale=scale
                label=Signal::derive(move || format!("{} {}", tr("Niveau"), name()))
                testid=format!("fader-{}-{n}", k.code()) />
            <div class="au-db" class:au-send=sends_mode>{move || fader::label(level.get())}</div>
            <div class="au-num">{short_label(k, n)}</div>
        </div>
    }
}

#[component]
fn Mixer(ctx: Ctx) -> impl IntoView {
    view! {
        <div class="au-mixer">
            <div class="au-strips" data-testid="audio-strips">
                {move || {
                    let layer = ctx.layer.get();
                    layer.strips().into_iter().enumerate()
                        .map(|(i, (k, n))| view! { <MixerStrip ctx=ctx k=k n=n scale=i == 0 /> })
                        .collect_view()
                }}
                // The main fader is always at hand, as on the console.
                {move || (ctx.layer.get() != Layer::MtxMain).then(|| view! {
                    <div class="au-main"><MixerStrip ctx=ctx k=Kind::Main n=1 /></div>
                })}
            </div>
            <div class="au-rail">
                <div class="au-col">
                    <button type="button" class="au-rb au-fine" data-testid="audio-fine"
                        aria-pressed=move || ctx.fine.get().to_string()
                        title=tr("Fin : les faders bougent quatre fois moins que le pointeur.")
                        on:click=move |_| ctx.fine.update(|f| *f = !*f)>{tr("Fin")}</button>
                    <button type="button" class="au-rb au-mute-en" data-testid="audio-mute-enable"
                        aria-pressed=move || ctx.mute_on.get().to_string()
                        title=tr("Quand c\u{2019}est coup\u{e9}, les boutons Mute ne r\u{e9}pondent plus.")
                        on:click=move |_| ctx.mute_on.update(|f| *f = !*f)>{tr("Mute actif")}</button>
                    {SEND_BUTTONS.into_iter().map(|(label, bus)| view! {
                        <button type="button" class="au-rb" data-testid=format!("audio-send-{bus}")
                            aria-pressed=move || (ctx.send_to.get() == Some(bus)).to_string()
                            title=move || format!("{} {bus}", tr("Envois vers le bus"))
                            on:click=move |_| ctx.send_to.update(|s| *s = if *s == Some(bus) { None } else { Some(bus) })>{label}</button>
                    }).collect_view()}
                </div>
                <div class="au-col">
                    {Layer::ALL.into_iter().map(|l| {
                        let label = match l {
                            Layer::Ch1 => "Ch 1-16".to_string(),
                            Layer::Ch2 => "Ch 17-32".to_string(),
                            Layer::Aux => tr("Aux in").to_string(),
                            Layer::Mix => "Mix".to_string(),
                            Layer::MtxMain => format!("{}/{}", "Mtx", tr("Principal")),
                            Layer::Dca => "DCA".to_string(),
                        };
                        view! {
                            <button type="button" class="au-rb au-layer" data-testid=format!("audio-layer-{}", l.code())
                                aria-pressed=move || (ctx.layer.get() == l).to_string()
                                on:click=move |_| {
                                    ctx.layer.set(l);
                                    let first = l.strips()[0];
                                    ctx.sel.set(first);
                                }>{label}</button>
                        }
                    }).collect_view()}
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn AudioWorkspace(#[prop(into, default = None)] ctl: Option<ProjectCtl>) -> impl IntoView {
    let kept = KEPT.with(|k| k.borrow().clone()).unwrap_or(Kept {
        bank: Bank::x32(),
        sel: (Kind::Ch, 1),
        layer: Layer::Ch1,
        view: View::Mixer,
        tab: ProcTab::Eq,
        fine: false,
        mute_on: true,
        send_to: None,
        host: "192.168.1.100".into(),
    });
    let host = RwSignal::new(kept.host);
    let ctx = Ctx {
        bank: RwSignal::new(kept.bank),
        sel: RwSignal::new(kept.sel),
        layer: RwSignal::new(kept.layer),
        view: RwSignal::new(kept.view),
        tab: RwSignal::new(kept.tab),
        fine: RwSignal::new(kept.fine),
        mute_on: RwSignal::new(kept.mute_on),
        send_to: RwSignal::new(kept.send_to),
        // The link is a switch, OFF at every start; nothing leaves the machine until it is on.
        linked: RwSignal::new(false),
        link_err: RwSignal::new(None),
        dirty: RwSignal::new(0),
    };
    on_cleanup(move || {
        let now = Kept {
            bank: ctx.bank.get_untracked(),
            sel: ctx.sel.get_untracked(),
            layer: ctx.layer.get_untracked(),
            view: ctx.view.get_untracked(),
            tab: ctx.tab.get_untracked(),
            fine: ctx.fine.get_untracked(),
            mute_on: ctx.mute_on.get_untracked(),
            send_to: ctx.send_to.get_untracked(),
            host: host.get_untracked(),
        };
        KEPT.with(|k| *k.borrow_mut() = Some(now));
    });
    // Saved with the project: what the project holds is loaded into the strips, and what the
    // user edits is written back a moment after the last edit.
    let last = StoredValue::new(None::<String>);
    let save = move || {
        if let Some(ctl) = ctl {
            let scene = ctx.bank.with(|b| b.scene());
            let json = (!scene.is_empty()).then(|| scene.to_json());
            last.set_value(json.clone());
            ctl.on_set_audio_strips.run(json);
        }
    };
    if let Some(ctl) = ctl {
        Effect::new(move |_| {
            let doc = ctl.audio_strips.get();
            if doc == last.get_value() {
                return;
            }
            last.set_value(doc.clone());
            match doc.as_deref().map(Scene::parse) {
                Some(Ok(s)) => ctx.bank.set(Bank::from_scene(&s)),
                Some(Err(e)) => ctx.link_err.set(Some(e)),
                None => ctx.bank.set(Bank::x32()),
            }
        });
        let pending = StoredValue::new(false);
        #[cfg(target_arch = "wasm32")]
        {
            let generation = StoredValue::new(0u64);
            Effect::new(move |first: Option<()>| {
                ctx.dirty.track();
                if first.is_none() {
                    return;
                }
                pending.set_value(true);
                generation.update_value(|g| *g += 1);
                let mine = generation.get_value();
                set_timeout(
                    move || {
                        if generation.try_get_value() == Some(mine) && pending.get_value() {
                            pending.set_value(false);
                            save();
                        }
                    },
                    std::time::Duration::from_millis(500),
                );
            });
        }
        // Leaving the page inside the wait must not lose the last edit.
        on_cleanup(move || {
            if pending.try_get_value() == Some(true) {
                save();
            }
        });
    }
    let heard = RwSignal::new(0u64);
    let (linked, link_err, bank) = (ctx.linked, ctx.link_err, ctx.bank);
    let toggle = move |_| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        {
            if linked.get_untracked() {
                linked.set(false);
                leptos::task::spawn_local(async move {
                    let _ = crate::api::audio_disconnect().await;
                });
            } else {
                let h = host.get_untracked();
                link_err.set(None);
                leptos::task::spawn_local(async move {
                    match crate::api::audio_connect(h.trim(), 10023).await {
                        Ok(_) => linked.set(true),
                        Err(e) => link_err.set(Some(e)),
                    }
                });
            }
        }
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        link_err.set(Some(
            tr("Liaison console : disponible dans l\u{2019}application de bureau.").into(),
        ));
    };
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        // The link stays up while another page shows: say so again when this one opens.
        leptos::task::spawn_local(async move {
            if let Ok(s) = crate::api::audio_snapshot().await
                && s.connected
            {
                linked.try_set(true);
            }
        });
        let h = set_interval_with_handle(
            move || {
                if !linked.get_untracked() {
                    return;
                }
                leptos::task::spawn_local(async move {
                    match crate::api::audio_snapshot().await {
                        Ok(s) if s.connected => {
                            heard.set(s.heard);
                            bank.update(|b| {
                                for x in &s.strips {
                                    if let Some(k) =
                                        Kind::ALL.into_iter().find(|k| k.code() == x.kind)
                                        && let Some(t) =
                                            b.strips.iter_mut().find(|t| t.kind == k && t.n == x.n)
                                    {
                                        t.name = x.name.clone();
                                        t.fader = x.fader;
                                        t.on = x.on;
                                        t.pan = x.pan;
                                        for (key, v) in &x.params {
                                            // Phantom and solo are ours: the console never sends them.
                                            if key != "phantom" && key != "solo" {
                                                t.proc.put(key, *v);
                                            }
                                        }
                                    }
                                }
                            });
                        }
                        Ok(_) => linked.set(false),
                        Err(e) => link_err.set(Some(e)),
                    }
                });
            },
            std::time::Duration::from_millis(250),
        );
        on_cleanup(move || {
            if let Ok(h) = h {
                h.clear();
            }
        });
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    let _ = (bank, heard);

    view! {
        <div class="au-ws" data-testid="section-audio">
            <div class="split-bar au-bar">
                <div class="cw-tabs" role="group" aria-label=tr("Vue")>
                    <button type="button" class="cw-tab" data-testid="audio-view-mixer"
                        aria-pressed=move || (ctx.view.get() == View::Mixer).to_string()
                        on:click=move |_| ctx.view.set(View::Mixer)>{tr("Mixeur")}</button>
                    <button type="button" class="cw-tab" data-testid="audio-view-processing"
                        aria-pressed=move || (ctx.view.get() == View::Processing).to_string()
                        on:click=move |_| ctx.view.set(View::Processing)>{tr("Traitement")}</button>
                </div>
                <span class="au-barspace"></span>
                <span class="audio-link">
                    <span class="chip" class:ok=move || linked.get() data-testid="audio-link-state"
                        title=move || if linked.get() {
                            format!("{} {}", tr("Connect\u{e9} \u{e0} la console. Messages re\u{e7}us :"), heard.get())
                        } else {
                            tr("Hors ligne : rien n\u{2019}est envoy\u{e9}. Active la liaison pour piloter la console \u{e0} cette adresse IP (r\u{e9}seau local seulement).").to_string()
                        }>
                        {move || if linked.get() { tr("Console connect\u{e9}e") } else { tr("Hors ligne") }}
                    </span>
                    <span class="muted">{"X32 / M32"}</span>
                    <input class="field" data-testid="audio-host" aria-label=tr("Adresse IP") title=tr("Adresse IP")
                        prop:value=move || host.get() disabled=move || linked.get()
                        on:input=move |e| host.set(event_target_value(&e)) />
                    <button type="button" class="btn" data-testid="audio-link-toggle"
                        aria-pressed=move || linked.get().to_string()
                        on:click=toggle>
                        {move || if linked.get() { tr("Se d\u{e9}connecter") } else { tr("Se connecter") }}
                    </button>
                </span>
            </div>
            {move || ctl.and_then(|c| c.audio_strips_error.get()).map(|e| view! { <p role="alert" class="blockers" data-testid="audio-save-error">{e}</p> })}
            {move || link_err.get().map(|e| view! { <p role="alert" class="blockers" data-testid="audio-link-error">{e}</p> })}
            {move || match ctx.view.get() {
                View::Mixer => view! { <Mixer ctx=ctx /> }.into_any(),
                View::Processing => view! { <crate::audio_proc_ui::Processing ctx=ctx /> }.into_any(),
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_round_trips() {
        assert_eq!(to_slider(0.75), 750);
        assert_eq!(from_slider("750"), 0.75);
        assert_eq!(from_slider("junk"), 0.0);
        assert_eq!(from_slider("5000"), 1.0);
    }

    #[test]
    fn a_typed_level_is_read_in_db_and_nonsense_is_refused() {
        assert_eq!(parse_db("0"), Some(0.75));
        assert_eq!(parse_db(" -10,0 dB "), Some(0.5));
        assert_eq!(parse_db("-inf"), Some(0.0));
        assert_eq!(parse_db("+10"), Some(1.0));
        assert_eq!(parse_db("loud"), None);
        assert_eq!(parse_db("nan"), None);
    }

    #[test]
    fn a_pan_reads_back_as_it_is_written() {
        for t in ["L100", "L20", "C", "R35", "R100"] {
            assert_eq!(pan_label(parse_pan(t).unwrap()), t);
        }
        assert_eq!(parse_pan("-20").map(pan_label).as_deref(), Some("L20"));
        assert_eq!(parse_pan("R120"), None);
        assert_eq!(parse_pan("left"), None);
    }

    #[test]
    fn layers_cover_every_strip_once_and_know_their_own() {
        let mut seen = Vec::new();
        for l in Layer::ALL {
            for (k, n) in l.strips() {
                assert_eq!(Layer::of(k, n), l, "{k:?} {n}");
                seen.push((k.code(), n));
            }
        }
        let total: usize = Kind::ALL.into_iter().map(Kind::count).sum();
        assert_eq!(seen.len(), total);
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), total);
        assert_eq!(Layer::Ch1.strips().len(), 16);
    }

    #[test]
    fn send_buttons_name_distinct_buses() {
        let mut buses: Vec<usize> = SEND_BUTTONS.iter().map(|(_, b)| *b).collect();
        buses.dedup();
        assert_eq!(buses.len(), 6);
        assert!(buses.iter().all(|b| (1..=16).contains(b)));
    }
}
