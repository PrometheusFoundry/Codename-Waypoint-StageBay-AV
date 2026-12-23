//! Audio workspace: console strips (faders, mute, pan, names) for the
//! Behringer X32/M32 family, modelled by `cablepath-audio`. This slice edits
//! the strips locally, and a switch (off at every start) links them to a console
//! at a local IPv4 address over OSC (`app-core::audiolink`). Offline, nothing is sent.

use crate::i18n::tr;
use cablepath_audio::{Bank, Kind, fader};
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

#[component]
pub fn AudioWorkspace() -> impl IntoView {
    let bank = RwSignal::new(Bank::x32());
    let kind = RwSignal::new(Kind::Ch);
    let sel = RwSignal::new(1usize);
    let host = RwSignal::new(String::from("192.168.1.100"));
    // The link is a switch, OFF at every start; nothing leaves the machine until it is on.
    let linked = RwSignal::new(false);
    let link_err = RwSignal::<Option<String>>::new(None);
    let heard = RwSignal::new(0u64);
    let send = move |k: Kind, n: usize, what: &'static str, v: f32| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        if linked.get_untracked() {
            leptos::task::spawn_local(async move {
                if let Err(e) = crate::api::audio_set(k.code(), n, what, v).await {
                    link_err.set(Some(e));
                }
            });
        }
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        let _ = (k, n, what, v);
    };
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
    let strip_ids = move || -> Vec<usize> { (1..=kind.get().count()).collect() };

    view! {
        <div class="concept-ws audio-ws" data-testid="section-audio">
            <div class="cw-pane cw-left">
                <div class="pane-head">{tr("Console")}</div>
                <div class="concept-rows">
                    <label class="field">{tr("Famille")}
                        <select data-testid="audio-model"><option>{"X32 / M32"}</option></select>
                    </label>
                    <label class="field">{tr("Adresse IP")}
                        <input data-testid="audio-host" prop:value=move || host.get()
                            on:input=move |e| host.set(event_target_value(&e)) />
                    </label>
                    <label class="field">
                        <span>{tr("Liaison r\u{e9}seau (r\u{e9}seau local)")}</span>
                        <button type="button" class="btn" data-testid="audio-link-toggle"
                            aria-pressed=move || linked.get().to_string()
                            on:click=toggle>
                            {move || if linked.get() { tr("Se d\u{e9}connecter") } else { tr("Se connecter") }}
                        </button>
                    </label>
                    <p class="muted" data-testid="audio-link-state">
                        {move || if linked.get() {
                            format!("{} {}", tr("Connect\u{e9} \u{e0} la console. Messages re\u{e7}us :"), heard.get())
                        } else {
                            tr("Hors ligne : rien n\u{2019}est envoy\u{e9}. Active la liaison pour piloter la console \u{e0} cette adresse IP (r\u{e9}seau local seulement).").to_string()
                        }}
                    </p>
                    {move || link_err.get().map(|e| view! { <p class="muted" data-testid="audio-link-error">{e}</p> })}
                </div>
            </div>
            <div class="cw-pane audio-centre">
                <div class="pane-head">{tr("Tranches de console")}</div>
                <div class="cw-tabs" role="tablist">
                    {Kind::ALL.into_iter().map(|k| view! {
                        <button class="cw-tab" role="tab" aria-pressed=move || (kind.get() == k).to_string()
                            data-testid=format!("audio-kind-{}", k.code())
                            on:click=move |_| { kind.set(k); sel.set(1); }>{kind_label(k)}</button>
                    }).collect_view()}
                </div>
                <div class="mx-strips" data-testid="audio-strips">
                    {move || strip_ids().into_iter().map(|n| {
                            let k = kind.get();
                            let get = move || bank.with(|b| b.of(k).nth(n - 1).cloned());
                            let name = move || get().map(|s| s.name).unwrap_or_default();
                            let lvl = move || get().map(|s| s.fader).unwrap_or(0.0);
                            let on = move || get().is_some_and(|s| s.on);
                            let pan = move || get().map(|s| s.pan).unwrap_or(0.5);
                            let has_pan = !matches!(k, Kind::Dca | Kind::Main);
                            view! {
                                <div class="mx-strip" class:mx-selected=move || sel.get() == n
                                    data-testid=format!("strip-{}-{n}", k.code())
                                    on:click=move |_| sel.set(n)>
                                    <div class="mx-name">{name}</div>
                                    {has_pan.then(|| view! {
                                        <input type="range" class="pan" min="0" max="1000"
                                            prop:value=move || to_slider(pan())
                                            on:input=move |e| { let v = from_slider(&event_target_value(&e)); bank.update(|b| { b.set_pan(k, n, v); }); send(k, n, "pan", v); } />
                                    })}
                                    <input type="range" class="fader" min="0" max="1000"
                                        data-testid=format!("fader-{}-{n}", k.code())
                                        prop:value=move || to_slider(lvl())
                                        on:input=move |e| { let v = from_slider(&event_target_value(&e)); bank.update(|b| { b.set_fader(k, n, v); }); send(k, n, "fader", v); } />
                                    <div class="mx-db">{move || fader::label(lvl())}</div>
                                    <button class="mx-mute" class:mx-muted=move || !on()
                                        data-testid=format!("mute-{}-{n}", k.code())
                                        aria-pressed=move || (!on()).to_string()
                                        on:click=move |_| { let m = on(); bank.update(|b| { b.set_muted(k, n, m); }); send(k, n, "on", if m { 0.0 } else { 1.0 }); }>
                                        {tr("Mute")}</button>
                                    <div class="mx-num">{n}</div>
                                </div>
                            }
                    }).collect_view()}
                </div>
            </div>
            <div class="cw-pane cw-right">
                <div class="pane-head">{tr("Inspecteur")}</div>
                <div class="concept-rows">
                    <label class="field">{tr("Nom")}
                        <input data-testid="audio-name"
                            prop:value=move || { let (k, n) = (kind.get(), sel.get()); bank.with(|b| b.of(k).nth(n - 1).map(|s| s.name.clone()).unwrap_or_default()) }
                            on:input=move |e| { let (k, n, v) = (kind.get(), sel.get(), event_target_value(&e));
                                bank.update(|b| { if let Some(s) = b.strips.iter_mut().find(|s| s.kind == k && s.n == n) { s.name = v; } }); } />
                    </label>
                    <p class="muted">{tr("\u{c9}galiseur, dynamique, envois : \u{e0} venir.")}</p>
                </div>
            </div>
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
}
