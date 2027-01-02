//! DMX on the network (ADR-0019): what Art-Net and sACN senders are putting
//! out, and which Art-Net nodes answer. Read only. OFF until switched on here.

use crate::i18n::tr;
use crate::i18n_msg::tr_msg;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{DmxStatusDto, DmxUniverseDto, FixtureDto};
use leptos::prelude::*;
use std::collections::BTreeMap;

fn proto_key(p: &str) -> String {
    p.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// Names of the patched fixtures on each channel (1 to 512) of one universe,
/// as `Fixture \u{b7} attribute`. Only fixtures whose protocol and universe
/// match; two fixtures on one channel are both named, joined by ` + `. The
/// fixture host is not compared: a name says what the *patch* expects there.
pub fn channel_names(
    fixtures: &[FixtureDto],
    protocol: &str,
    universe: u16,
) -> BTreeMap<usize, String> {
    let key = proto_key(protocol);
    let mut out: BTreeMap<usize, String> = BTreeMap::new();
    for f in fixtures {
        if proto_key(&f.protocol) != key || f.universe != i64::from(universe) || f.address < 1 {
            continue;
        }
        for (i, attr) in f.attrs.iter().enumerate() {
            let ch = f.address as usize + i;
            if ch > 512 {
                break;
            }
            let label = if attr.is_empty() {
                f.name.clone()
            } else {
                format!("{} \u{b7} {}", f.name, attr)
            };
            out.entry(ch)
                .and_modify(|e| {
                    e.push_str(" + ");
                    e.push_str(&label);
                })
                .or_insert(label);
        }
    }
    out
}

/// Channels above zero, as `channel:level` (channel numbers start at 1).
pub fn lit_channels(levels: &[u8]) -> Vec<(usize, u8)> {
    levels
        .iter()
        .enumerate()
        .filter(|(_, v)| **v > 0)
        .map(|(i, v)| (i + 1, *v))
        .collect()
}

/// The first lit channels of a universe, with how many more there are.
pub fn lit_text(levels: &[u8]) -> String {
    lit_text_named(levels, &BTreeMap::new())
}

/// Like `lit_text`, with the patched fixture name after each channel that has one.
pub fn lit_text_named(levels: &[u8], names: &BTreeMap<usize, String>) -> String {
    let lit = lit_channels(levels);
    if lit.is_empty() {
        return tr("tout \u{e0} z\u{e9}ro").to_owned();
    }
    let mut out: Vec<String> = lit
        .iter()
        .take(24)
        .map(|(c, v)| match names.get(c) {
            Some(n) => format!("{c}:{v} ({n})"),
            None => format!("{c}:{v}"),
        })
        .collect();
    if lit.len() > 24 {
        out.push(format!("+{}", lit.len() - 24));
    }
    out.join("  ")
}

/// Universe numbers that two or more senders are driving at once.
pub fn contested(list: &[DmxUniverseDto]) -> Vec<(String, u16)> {
    let mut out = Vec::new();
    for (i, a) in list.iter().enumerate() {
        let key = (a.protocol.clone(), a.universe);
        if list[..i]
            .iter()
            .any(|b| b.protocol == a.protocol && b.universe == a.universe)
            && !out.contains(&key)
        {
            out.push(key);
        }
    }
    out
}

#[component]
pub fn DmxList(
    status: RwSignal<DmxStatusDto>,
    /// The open project, to name the patched fixtures beside the channels.
    #[prop(optional_no_strip)]
    ctl: Option<ProjectCtl>,
) -> impl IntoView {
    view! {
        {move || {
            let st = status.get();
            let fixtures = ctl.map(|c| c.cue_list.get().fixtures).unwrap_or_default();
            if !st.on {
                return view! { <p data-testid="dmx-off">{tr("L\u{2019}\u{e9}coute est \u{e9}teinte : rien n\u{2019}est envoy\u{e9} sur le r\u{e9}seau.")}</p> }.into_any();
            }
            let both = contested(&st.universes);
            view! {
                {st.notes.iter().map(|n| view! { <p role="alert" class="blockers foot">{tr_msg(n)}</p> }).collect_view()}
                {both.into_iter().map(|(p, u)| view! {
                    <p role="alert" class="blockers foot" data-testid="dmx-contested">{format!("{p} {u} : ")}{tr("plusieurs \u{e9}metteurs en m\u{ea}me temps")}</p>
                }).collect_view()}
                <table class="table">
                    <thead><tr>
                        <th>{tr("Protocole")}</th><th>{tr("Univers")}</th><th>{tr("\u{c9}metteur")}</th>
                        <th>{tr("Priorit\u{e9}")}</th><th>{tr("Canaux allum\u{e9}s (canal:niveau)")}</th>
                    </tr></thead>
                    <tbody>
                        {st.universes.iter().map(|u| view! {
                            <tr data-testid="dmx-row">
                                <td>{u.protocol.clone()}</td>
                                <td>{u.universe}</td>
                                <td>{format!("{} {}", u.from, u.source)}</td>
                                <td>{u.priority.map(|p| p.to_string()).unwrap_or_default()}</td>
                                <td data-testid="dmx-lit">{lit_text_named(&u.levels, &channel_names(&fixtures, &u.protocol, u.universe))}</td>
                            </tr>
                        }).collect_view()}
                    </tbody>
                </table>
                {st.universes.is_empty().then(|| view! { <p data-testid="dmx-none">{tr("Aucun univers entendu pour l\u{2019}instant.")}</p> })}
                <h3>{tr("N\u{153}uds Art-Net")}</h3>
                <ul data-testid="dmx-nodes">
                    {st.nodes.iter().map(|n| view! { <li>{format!("{} \u{b7} {} \u{b7} {}", n.address, n.short_name, n.long_name)}</li> }).collect_view()}
                </ul>
                {st.nodes.is_empty().then(|| view! { <p class="muted">{tr("Aucun n\u{153}ud n\u{2019}a r\u{e9}pondu.")}</p> })}
            }.into_any()
        }}
    }
}

#[component]
pub fn DmxMonitorSection(#[prop(optional_no_strip)] ctl: Option<ProjectCtl>) -> impl IntoView {
    let status = RwSignal::new(DmxStatusDto::default());
    let card = RwSignal::new(String::new());
    let first = RwSignal::new("1".to_owned());
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let refresh = move || {
            leptos::task::spawn_local(async move {
                match crate::api::dmx_watch_status().await {
                    Ok(s) => {
                        let _ = status.try_set(s);
                    }
                    Err(e) => {
                        let _ = error.try_set(Some(e));
                    }
                }
            });
        };
        refresh();
        if let Ok(h) = set_interval_with_handle(refresh, std::time::Duration::from_millis(500)) {
            on_cleanup(move || h.clear());
        }
    }
    let on_switch = move |_| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            let result = if status.get_untracked().on {
                crate::api::dmx_watch_stop()
                    .await
                    .map(|()| DmxStatusDto::default())
            } else {
                // Not a number: the core refuses 0 and says why.
                let n = first.get_untracked().trim().parse().unwrap_or(0);
                crate::api::dmx_watch_start(&card.get_untracked(), n).await
            };
            match result {
                Ok(s) => {
                    status.set(s);
                    error.set(None);
                }
                Err(e) => error.set(Some(e)),
            }
        });
    };
    view! {
        <div class="page" data-testid="section-dmxmon">
            <div class="pane-head"><h2>{tr("DMX sur le r\u{e9}seau (Art-Net et sACN)")}</h2></div>
            <p>
                <label>{tr("Carte r\u{e9}seau (adresse IPv4, facultatif)")}" "
                    <input class="field" data-testid="dmx-card" placeholder="2.0.0.10"
                        prop:value=move || card.get() prop:disabled=move || status.get().on
                        on:input=move |ev| card.set(event_target_value(&ev)) />
                </label>" "
                <label>{tr("Premier univers sACN (16 suivis)")}" "
                    <input class="field" type="number" min="1" max="63999" data-testid="dmx-first"
                        prop:value=move || first.get() prop:disabled=move || status.get().on
                        on:input=move |ev| first.set(event_target_value(&ev)) />
                </label>" "
                <button type="button" class="btn" data-testid="dmx-switch" on:click=on_switch>
                    {move || if status.get().on { tr("Arr\u{ea}ter l\u{2019}\u{e9}coute") } else { tr("\u{c9}couter le r\u{e9}seau") }}
                </button>
            </p>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers foot" data-testid="dmx-error">{tr_msg(&e)}</p> })}
            <DmxList status=status ctl=ctl />
            <p class="muted">{tr("Lecture seule : StageBay demande aux n\u{153}uds Art-Net de se pr\u{e9}senter (ArtPoll) et n\u{2019}envoie aucun niveau.")}</p>
        </div>
    }
}
