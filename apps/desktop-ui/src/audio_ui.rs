//! Audio workspace: console strips (faders, mute, pan, names) for the
//! Behringer X32/M32 family, modelled by `cablepath-audio`. This slice edits
//! the strips locally; the network link to a console at an IP address is the
//! next slice and is labelled as such on the page. Nothing is sent anywhere.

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
                    <p class="muted" data-testid="audio-link-state">
                        {tr("Hors ligne : la liaison r\u{e9}seau avec la console n\u{2019}est pas encore branch\u{e9}e. Les faders se r\u{e9}glent ici seulement.")}
                    </p>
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
                <div class="strips" data-testid="audio-strips">
                    {move || strip_ids().into_iter().map(|n| {
                            let k = kind.get();
                            let get = move || bank.with(|b| b.of(k).nth(n - 1).cloned());
                            let name = move || get().map(|s| s.name).unwrap_or_default();
                            let lvl = move || get().map(|s| s.fader).unwrap_or(0.0);
                            let on = move || get().is_some_and(|s| s.on);
                            let pan = move || get().map(|s| s.pan).unwrap_or(0.5);
                            let has_pan = !matches!(k, Kind::Dca | Kind::Main);
                            view! {
                                <div class="strip" class:selected=move || sel.get() == n
                                    data-testid=format!("strip-{}-{n}", k.code())
                                    on:click=move |_| sel.set(n)>
                                    <div class="strip-name">{name}</div>
                                    {has_pan.then(|| view! {
                                        <input type="range" class="pan" min="0" max="1000"
                                            prop:value=move || to_slider(pan())
                                            on:input=move |e| { bank.update(|b| { b.set_pan(k, n, from_slider(&event_target_value(&e))); }); } />
                                    })}
                                    <input type="range" class="fader" min="0" max="1000"
                                        data-testid=format!("fader-{}-{n}", k.code())
                                        prop:value=move || to_slider(lvl())
                                        on:input=move |e| { bank.update(|b| { b.set_fader(k, n, from_slider(&event_target_value(&e))); }); } />
                                    <div class="strip-db">{move || fader::label(lvl())}</div>
                                    <button class="strip-mute" class:muted-on=move || !on()
                                        data-testid=format!("mute-{}-{n}", k.code())
                                        aria-pressed=move || (!on()).to_string()
                                        on:click=move |_| { let m = on(); bank.update(|b| { b.set_muted(k, n, m); }); }>
                                        {tr("Mute")}</button>
                                    <div class="strip-num">{n}</div>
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
