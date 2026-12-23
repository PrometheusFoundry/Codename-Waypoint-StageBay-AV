//! Audio Processing view: the strip chosen in the Mixer, drawn large. An EQ graph
//! with draggable band handles, gate and compressor transfer graphs (tabs on the
//! left), numeric fields under the graph, the strip's sends on the right, and a
//! row of the layer's strips below to pick another channel or ride its fader.

use crate::audio_curves as curves;
use crate::audio_fader::Fader;
use crate::audio_ui::{
    Ctx, Layer, ProcTab, flag_button, from_slider, kind_label, pan_label, short_label, to_slider,
};
use crate::i18n::tr;
use cablepath_audio::{BandKind, Kind, proc::RATIOS};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

/// The tab to show: the asked one when this strip has it, else the first it has.
pub fn effective_tab(k: Kind, want: ProcTab) -> Option<ProcTab> {
    let has = |t| match t {
        ProcTab::Gate => k.has_gate(),
        ProcTab::Eq => k.has_eq(),
        ProcTab::Comp => k.has_dyn(),
    };
    [want, ProcTab::Eq, ProcTab::Comp, ProcTab::Gate]
        .into_iter()
        .find(|t| has(*t))
}

const BAND_KINDS: [(BandKind, &str); 6] = [
    (BandKind::LowCut, "Lcut"),
    (BandKind::LowShelf, "Lshv"),
    (BandKind::Peq, "PEQ"),
    (BandKind::Veq, "VEQ"),
    (BandKind::HighShelf, "Hshv"),
    (BandKind::HighCut, "Hcut"),
];

/// Pointer position in the graph box as fractions 0..=1 of its width and height.
fn svg_fraction(e: &leptos::ev::PointerEvent) -> Option<(f32, f32)> {
    let t = e
        .current_target()?
        .dyn_into::<leptos::web_sys::Element>()
        .ok()?;
    let svg = t.closest(".au-graph-wrap").ok().flatten()?;
    let r = svg.get_bounding_client_rect();
    if r.width() < 1.0 || r.height() < 1.0 {
        return None;
    }
    Some((
        ((f64::from(e.client_x()) - r.left()) / r.width()) as f32,
        ((f64::from(e.client_y()) - r.top()) / r.height()) as f32,
    ))
}

/// A numeric field that commits on change and shows the kept value again after.
fn num_field(
    ctx: Ctx,
    k: Kind,
    n: usize,
    what: String,
    step: &'static str,
    label: String,
) -> impl IntoView {
    let w2 = what.clone();
    let w3 = what.clone();
    view! {
        <input type="number" class="field au-num-in" step=step aria-label=label
            data-testid=format!("p-{what}")
            prop:value=move || { let v = ctx.param(k, n, &w2); if v.abs() >= 100.0 { format!("{v:.0}") } else { format!("{v:.1}") } }
            on:change=move |e| {
                let t = event_target_value(&e).replace(',', ".");
                match t.trim().parse::<f32>() {
                    Ok(v) if v.is_finite() => ctx.set_param(k, n, &w3, v),
                    // Not a number: show the real value again.
                    _ => ctx.bank.update(|_| {}),
                }
            } />
    }
}

fn toggle(ctx: Ctx, k: Kind, n: usize, what: &'static str, label: &'static str) -> impl IntoView {
    view! {
        <button type="button" class="btn au-tg" data-testid=format!("p-{what}")
            aria-pressed=move || ctx.flag(k, n, what).to_string()
            on:click=move |_| { let on = ctx.flag(k, n, what); ctx.set_param(k, n, what, if on { 0.0 } else { 1.0 }); }>{label}</button>
    }
}

#[component]
fn EqPanel(ctx: Ctx, k: Kind, n: usize) -> impl IntoView {
    let drag = RwSignal::new(None::<usize>);
    let grid_x = [100.0f32, 1000.0, 10000.0];
    let grid_y = [-12.0f32, -6.0, 0.0, 6.0, 12.0];
    view! {
        <div class="au-graph-wrap">
            <svg class="au-graph" data-testid="eq-graph" viewBox="0 0 1000 400" preserveAspectRatio="none"
                role="img" aria-label=tr("Courbe de l\u{2019}\u{e9}galiseur")>
                {grid_x.into_iter().map(|hz| view! {
                    <line class="au-grid" x1=curves::hz_to_x(hz) * 1000.0 x2=curves::hz_to_x(hz) * 1000.0 y1="0" y2="400" />
                }).collect_view()}
                {grid_y.into_iter().map(|db| view! {
                    <line class="au-grid" class:au-zero=db == 0.0 x1="0" x2="1000" y1=curves::db_to_y(db) * 400.0 y2=curves::db_to_y(db) * 400.0 />
                }).collect_view()}
                <path class="au-line" class:au-off=move || !(ctx.flag(k, n, "eq_on") || ctx.flag(k, n, "hpf_on"))
                    d=move || ctx.strip(k, n).map(|s| curves::eq_path(&s.proc, 1000.0, 400.0)).unwrap_or_default() />
            </svg>
            {(1..=4usize).map(|b| {
                let key = move |f: &str| format!("eq.{b}.{f}");
                view! {
                    <span class="au-handle" role="slider" tabindex="0" data-band=b
                        aria-label=format!("{} {b}", tr("Bande"))
                        data-testid=format!("eq-handle-{b}")
                        class:au-on=move || ctx.flag(k, n, "eq_on")
                        style:--x=move || format!("{}%", curves::hz_to_x(ctx.param(k, n, &key("f"))) * 100.0)
                        style:--y=move || format!("{}%", curves::db_to_y(ctx.param(k, n, &key("g"))) * 100.0)
                        on:pointerdown=move |e| {
                            e.stop_propagation();
                            if let Some(t) = e.current_target().and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok()) {
                                let _ = t.set_pointer_capture(e.pointer_id());
                            }
                            drag.set(Some(b));
                        }
                        on:pointermove=move |e| {
                            if drag.get_untracked() != Some(b) { return; }
                            if let Some((x, y)) = svg_fraction(&e) {
                                if !ctx.flag(k, n, "eq_on") { ctx.set_param(k, n, "eq_on", 1.0); }
                                ctx.set_param(k, n, &key("f"), curves::x_to_hz(x));
                                let cut = matches!(
                                    cablepath_audio::BandKind::from_index(ctx.param(k, n, &key("type")) as u8),
                                    BandKind::LowCut | BandKind::HighCut);
                                if !cut { ctx.set_param(k, n, &key("g"), curves::y_to_db(y)); }
                            }
                        }
                        on:pointerup=move |_| drag.set(None)
                        on:pointercancel=move |_| drag.set(None)
                        on:dblclick=move |_| ctx.set_param(k, n, &key("g"), 0.0)
                        on:wheel=move |e| {
                            e.prevent_default();
                            let q = ctx.param(k, n, &key("q"));
                            let f = if e.delta_y() < 0.0 { 1.12 } else { 1.0 / 1.12 };
                            ctx.set_param(k, n, &key("q"), q * f);
                        }>{b}</span>
                }
            }).collect_view()}
            <div class="au-axis" aria-hidden="true">
                {[("100", 100.0f32), ("1k", 1000.0), ("10k", 10000.0)].into_iter().map(|(t, hz)| view! {
                    <span style:left=format!("{}%", curves::hz_to_x(hz) * 100.0)>{t}</span>
                }).collect_view()}
            </div>
        </div>
        <div class="au-params">
            <div class="au-prow-head">
                {toggle(ctx, k, n, "eq_on", "EQ")}
                {k.has_preamp().then(|| view! {
                    {toggle(ctx, k, n, "hpf_on", "HPF")}
                    <label class="au-lbl">{tr("Coupe-bas")} {num_field(ctx, k, n, "hpf".into(), "1", tr("Coupe-bas").into())} <span class="muted">"Hz"</span></label>
                })}
            </div>
            <div class="au-bands">
                {(1..=4usize).map(|b| view! {
                    <div class="au-band" data-testid=format!("eq-band-{b}")>
                        <div class="au-band-head">{b}
                            <select class="field" aria-label=format!("{} {b}", tr("Type"))
                                data-testid=format!("p-eq.{b}.type")
                                prop:value=move || (ctx.param(k, n, &format!("eq.{b}.type")) as u8).to_string()
                                on:change=move |e| { if let Ok(v) = event_target_value(&e).parse::<f32>() { ctx.set_param(k, n, &format!("eq.{b}.type"), v); } }>
                                {BAND_KINDS.into_iter().map(|(bk, t)| view! { <option value=bk.index().to_string()>{t}</option> }).collect_view()}
                            </select>
                        </div>
                        <label class="au-lbl">{tr("Fr\u{e9}q.")} {num_field(ctx, k, n, format!("eq.{b}.f"), "1", format!("{} {b}", tr("Fr\u{e9}quence")))}<span class="muted">"Hz"</span></label>
                        <label class="au-lbl">{tr("Gain")} {num_field(ctx, k, n, format!("eq.{b}.g"), "0.5", format!("{} {b}", tr("Gain")))}<span class="muted">"dB"</span></label>
                        <label class="au-lbl">"Q" {num_field(ctx, k, n, format!("eq.{b}.q"), "0.1", format!("Q {b}"))}<span class="muted"></span></label>
                    </div>
                }).collect_view()}
            </div>
        </div>
    }
}

#[component]
fn XferPanel(ctx: Ctx, k: Kind, n: usize, gate: bool) -> impl IntoView {
    let on_key = if gate { "gate_on" } else { "dyn_on" };
    let thr_key = if gate { "gate_thr" } else { "dyn_thr" };
    let (lo, hi) = if gate { (-80.0, 0.0) } else { (-60.0, 0.0) };
    let d = move || {
        let s = ctx.strip(k, n);
        if gate {
            s.map(|s| curves::gate_path(&s.proc.gate, 400.0, 400.0))
        } else {
            s.map(|s| curves::dyn_path(&s.proc.dynamics, 400.0, 400.0))
        }
        .unwrap_or_default()
    };
    view! {
        <div class="au-graph-wrap au-xfer">
            <svg class="au-graph" data-testid=if gate { "gate-graph" } else { "comp-graph" } viewBox="0 0 400 400" preserveAspectRatio="none"
                role="img" aria-label=if gate { tr("Courbe du gate") } else { tr("Courbe du compresseur") }>
                {[-60.0f32, -40.0, -20.0].into_iter().map(|db| view! {
                    <line class="au-grid" x1=(db + 80.0) / 80.0 * 400.0 x2=(db + 80.0) / 80.0 * 400.0 y1="0" y2="400" />
                    <line class="au-grid" y1=(1.0 - (db + 80.0) / 80.0) * 400.0 y2=(1.0 - (db + 80.0) / 80.0) * 400.0 x1="0" x2="400" />
                }).collect_view()}
                <line class="au-grid au-zero" x1="0" y1="400" x2="400" y2="0" />
                <line class="au-thr" y1="0" y2="400"
                    x1=move || curves::thr_x(ctx.param(k, n, thr_key), 400.0)
                    x2=move || curves::thr_x(ctx.param(k, n, thr_key), 400.0) />
                <path class="au-line" class:au-off=move || !ctx.flag(k, n, on_key) d=d />
            </svg>
        </div>
        <div class="au-params">
            <div class="au-prow-head">
                {toggle(ctx, k, n, on_key, if gate { "Gate" } else { "Comp" })}
            </div>
            <label class="au-lbl au-wide">{tr("Seuil")}
                <input type="range" min=lo max=hi step="0.5" data-testid=format!("p-{thr_key}-range")
                    prop:value=move || ctx.param(k, n, thr_key).to_string()
                    on:input=move |e| { if let Ok(v) = event_target_value(&e).parse::<f32>() { ctx.set_param(k, n, thr_key, v); } } />
                {num_field(ctx, k, n, thr_key.into(), "0.5", tr("Seuil").into())}<span class="muted">"dB"</span>
            </label>
            {(!gate).then(|| view! {
                <label class="au-lbl au-wide">{tr("Ratio")}
                    <select class="field" data-testid="p-dyn_ratio"
                        prop:value=move || RATIOS.iter().position(|r| (*r - ctx.param(k, n, "dyn_ratio")).abs() < 0.01).unwrap_or(5).to_string()
                        on:change=move |e| { if let Ok(i) = event_target_value(&e).parse::<usize>() { ctx.set_param(k, n, "dyn_ratio", RATIOS[i.min(11)]); } }>
                        {RATIOS.into_iter().enumerate().map(|(i, r)| view! { <option value=i.to_string()>{format!("{r}:1")}</option> }).collect_view()}
                    </select>
                </label>
            })}
        </div>
    }
}

#[component]
fn Header(ctx: Ctx, k: Kind, n: usize) -> impl IntoView {
    let name = move || ctx.strip(k, n).map(|s| s.name).unwrap_or_default();
    view! {
        <div class="au-phead" data-c=move || (ctx.param(k, n, "color") as u8).to_string()>
            <span class="au-tag au-ptag">{short_label(k, n)}</span>
            <input class="field au-pname" data-testid="audio-name" aria-label=tr("Nom")
                // A linked console keeps its own names; ours would be replaced at once.
                disabled=move || ctx.linked.get()
                title=move || if ctx.linked.get() { tr("Le nom vient de la console.") } else { "" }
                prop:value=name
                on:input=move |e| { let v = event_target_value(&e);
                    ctx.bank.update(|b| { if let Some(s) = b.strips.iter_mut().find(|s| s.kind == k && s.n == n) { s.name = v; } });
                    ctx.touch(); } />
            <span class="au-swatches" role="group" aria-label=tr("Couleur")>
                {(0u8..8).map(|c| view! {
                    <button type="button" class="au-sw" data-c=c.to_string() data-testid=format!("color-{c}")
                        aria-label=format!("{} {c}", tr("Couleur"))
                        aria-pressed=move || ((ctx.param(k, n, "color") as u8) % 8 == c).to_string()
                        on:click=move |_| ctx.set_param(k, n, "color", f32::from(c))></button>
                }).collect_view()}
            </span>
            {k.has_preamp().then(|| view! {
                <span class="au-pre">
                    <span class="au-gain-val">{move || format!("{:.1} dB", ctx.param(k, n, "gain"))}</span>
                    <input type="range" min="-18" max="18" step="0.5" aria-label=tr("Gain")
                        data-testid="p-gain-range"
                        prop:value=move || ctx.param(k, n, "gain").to_string()
                        on:dblclick=move |_| ctx.set_param(k, n, "gain", 0.0)
                        on:input=move |e| { if let Ok(v) = event_target_value(&e).parse::<f32>() { ctx.set_param(k, n, "gain", v); } } />
                    {flag_button(ctx, k, n, "phantom", "+48", "+48 V")}
                    {flag_button(ctx, k, n, "phase", "\u{d8}", "Phase")}
                </span>
            })}
        </div>
    }
}

#[component]
fn Sends(ctx: Ctx, k: Kind, n: usize) -> impl IntoView {
    view! {
        <div class="au-sends" data-testid="audio-sends">
            {(1..=16usize).map(|bus| {
                let key = format!("send.{bus}");
                let (k1, k2, k3) = (key.clone(), key.clone(), key);
                let bus_name = move || ctx.strip(Kind::Bus, bus).map(|s| s.name).unwrap_or_default();
                view! {
                    <div class="au-send">
                        <span class="au-send-name" title=bus_name>{bus_name}</span>
                        <input type="range" min="0" max="1000" aria-label=move || format!("{} {}", tr("Envoi vers"), bus_name())
                            data-testid=format!("send-{bus}")
                            prop:value=move || to_slider(ctx.param(k, n, &k1))
                            on:dblclick=move |_| ctx.set_param(k, n, &k3, cablepath_audio::fader::db_to_level(0.0))
                            on:input=move |e| ctx.set_param(k, n, &k2, from_slider(&event_target_value(&e))) />
                        <span class="au-send-db">{move || cablepath_audio::fader::label(ctx.param(k, n, &format!("send.{bus}")))}</span>
                    </div>
                }
            }).collect_view()}
        </div>
    }
}

#[component]
fn MiniStrip(ctx: Ctx, k: Kind, n: usize, #[prop(default = true)] scale: bool) -> impl IntoView {
    let name = move || ctx.strip(k, n).map(|s| s.name).unwrap_or_default();
    let on = move || ctx.strip(k, n).is_some_and(|s| s.on);
    let level = Signal::derive(move || ctx.strip(k, n).map_or(0.0, |s| s.fader));
    view! {
        <div class="au-mini" class:au-sel=move || ctx.sel.get() == (k, n)
            data-c=move || (ctx.param(k, n, "color") as u8).to_string()
            data-testid=format!("mini-{}-{n}", k.code())
            on:pointerdown=move |_| ctx.sel.set((k, n))>
            <div class="au-tag au-name" title=name>{name}</div>
            <button type="button" class="au-mute" class:au-muted=move || !on()
                disabled=move || !ctx.mute_on.get()
                aria-pressed=move || (!on()).to_string()
                on:click=move |_| ctx.set_muted(k, n, on())>{tr("Mute")}</button>
            <Fader level=level on_set=Callback::new(move |v| ctx.set_fader(k, n, v))
                fine=ctx.fine scale=scale
                label=Signal::derive(move || format!("{} {}", tr("Niveau"), name())) />
            <div class="au-db">{move || cablepath_audio::fader::label(level.get())}</div>
            <div class="au-num">{short_label(k, n)}</div>
            {(!matches!(k, Kind::Dca | Kind::Main)).then(|| view! { <span class="au-pan-val">{move || pan_label(ctx.strip(k, n).map_or(0.5, |s| s.pan))}</span> })}
        </div>
    }
}

#[component]
pub fn Processing(ctx: Ctx) -> impl IntoView {
    view! {
        <div class="au-proc" data-testid="audio-processing">
            <div class="au-pmain">
                {move || {
                    let (k, n) = ctx.sel.get();
                    let tab = effective_tab(k, ctx.tab.get());
                    view! {
                        <Header ctx=ctx k=k n=n />
                        {match tab {
                            None => view! { <p class="muted au-empty">{tr("Cette tranche n\u{2019}a pas de traitement : nom, couleur, niveau et mute seulement.")}</p> }.into_any(),
                            Some(t) => view! {
                                <div class="cw-tabs au-ptabs" role="group" aria-label=tr("Traitement")>
                                    {[(ProcTab::Gate, tr("Gate"), k.has_gate()), (ProcTab::Eq, "PEQ", k.has_eq()), (ProcTab::Comp, tr("Compresseur"), k.has_dyn())]
                                        .into_iter().filter(|(_, _, has)| *has).map(|(pt, label, _)| view! {
                                            <button type="button" class="cw-tab" data-testid=format!("audio-tab-{}", match pt { ProcTab::Gate => "gate", ProcTab::Eq => "eq", ProcTab::Comp => "comp" })
                                                aria-pressed=(pt == t).to_string()
                                                on:click=move |_| ctx.tab.set(pt)>{label}</button>
                                        }).collect_view()}
                                </div>
                                <div class="au-pbody">
                                    {match t {
                                        ProcTab::Eq => view! { <EqPanel ctx=ctx k=k n=n /> }.into_any(),
                                        ProcTab::Gate => view! { <XferPanel ctx=ctx k=k n=n gate=true /> }.into_any(),
                                        ProcTab::Comp => view! { <XferPanel ctx=ctx k=k n=n gate=false /> }.into_any(),
                                    }}
                                </div>
                            }.into_any(),
                        }}
                    }
                }}
            </div>
            <div class="au-side">
                <div class="pane-head"><h2>{move || { let (k, _) = ctx.sel.get(); if k.has_sends() { tr("Envois") } else { kind_label(k) } }}</h2></div>
                {move || {
                    let (k, n) = ctx.sel.get();
                    if k.has_sends() {
                        view! { <Sends ctx=ctx k=k n=n /> }.into_any()
                    } else {
                        view! { <p class="muted au-empty">{tr("Les envois sont sur les canaux et les entr\u{e9}es aux.")}</p> }.into_any()
                    }
                }}
            </div>
            <div class="au-prow">
                <div class="seg-control au-layers">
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
                            <button type="button" data-testid=format!("proc-layer-{}", l.code())
                                aria-pressed=move || (ctx.layer.get() == l).to_string()
                                on:click=move |_| { ctx.layer.set(l); ctx.sel.set(l.strips()[0]); }>{label}</button>
                        }
                    }).collect_view()}
                </div>
                <div class="au-minis">
                    {move || ctx.layer.get().strips().into_iter().enumerate()
                        .map(|(i, (k, n))| view! { <MiniStrip ctx=ctx k=k n=n scale=i == 0 /> }).collect_view()}
                    {move || (ctx.layer.get() != Layer::MtxMain).then(|| view! {
                        <div class="au-main"><MiniStrip ctx=ctx k=Kind::Main n=1 /></div>
                    })}
                </div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_falls_back_to_a_tab_it_has() {
        assert_eq!(effective_tab(Kind::Ch, ProcTab::Gate), Some(ProcTab::Gate));
        assert_eq!(effective_tab(Kind::Bus, ProcTab::Gate), Some(ProcTab::Eq));
        assert_eq!(effective_tab(Kind::AuxIn, ProcTab::Comp), Some(ProcTab::Eq));
        assert_eq!(effective_tab(Kind::Dca, ProcTab::Eq), None);
    }
}
