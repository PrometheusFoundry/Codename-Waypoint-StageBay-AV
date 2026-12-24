//! The media servers panel of the Cues page (ADR-0014, slice S): add and edit
//! Resolume, Smode, Art-Net and OSC servers, switch each on or off (every one
//! is off at every start, local network only), see its light, browse its
//! clips, columns and timelines and put an action into a cue. The list
//! editing is in `server_ui`; the network calls go through the desktop shell.

use crate::i18n::tr;
use crate::icons;
use crate::project_ui::ProjectCtl;
use crate::server_ui::{add_item, check_server, item_for, new_server, remove_server};
use cablepath_app_dto::{BrowseElementDto, CueListDto, ServerDto, ServerStatusDto};
use cablepath_showctl::servers::{Action, ServerKind};
use leptos::prelude::*;

const KINDS: [ServerKind; 6] = [
    ServerKind::Resolume,
    ServerKind::Smode,
    ServerKind::SmodeOsc,
    ServerKind::ArtNet,
    ServerKind::Osc,
    ServerKind::Simulation,
];

fn kind_name(id: &str) -> &'static str {
    match id {
        "resolume" => "Resolume",
        "smode" => "Smode",
        "smode_osc" => "Smode OSC",
        "artnet" => "Art-Net",
        "osc" => "OSC",
        "simulation" => tr("Simulation"),
        _ => tr("Inconnu"),
    }
}

#[component]
pub fn ServersPanel(ctl: ProjectCtl) -> impl IntoView {
    let list = ctl.cue_list;
    let run = ctl.runner;
    let save = move |l: CueListDto| ctl.on_set_cue_list.run(l);
    let kind = RwSignal::new("resolume".to_string());
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let status: RwSignal<Vec<ServerStatusDto>> = RwSignal::new(Vec::new());
    // The server being browsed, and what it answered.
    let browsing: RwSignal<Option<String>> = RwSignal::new(None);
    let found: RwSignal<Vec<BrowseElementDto>> = RwSignal::new(Vec::new());

    let add = move |_| {
        let Some(k) = ServerKind::from_id(&kind.get_untracked()) else {
            return;
        };
        let mut l = list.get_untracked();
        let s = new_server(&l, k);
        l.servers.push(s);
        error.set(None);
        save(l);
    };
    // A field of a server changed: check it, then save the whole list.
    let edit = move |id: String, f: Box<dyn Fn(&mut ServerDto)>| {
        let mut l = list.get_untracked();
        let Some(s) = l.servers.iter_mut().find(|s| s.id == id) else {
            return;
        };
        let before = s.clone();
        f(s);
        if let Err(e) = check_server(s) {
            *s = before;
            error.set(Some(e));
            return;
        }
        error.set(None);
        save(l);
    };
    let refresh = move |s: ServerDto| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            let r = crate::api::server_status(&s).await;
            status.update(|v| {
                v.retain(|x| x.id != s.id);
                match r {
                    Ok(st) => v.push(st),
                    Err(e) => error.set(Some(e)),
                }
            });
        });
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        let _ = (s, status);
    };
    let toggle = move |s: ServerDto, on: bool| {
        run.set_server_on(&s.id, on);
        if on {
            // The light follows once the shell has switched it.
            #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
            set_timeout(move || refresh(s), std::time::Duration::from_millis(300));
        } else {
            status.update(|v| v.retain(|x| x.id != s.id));
        }
    };
    let browse = move |s: ServerDto| {
        browsing.set(Some(s.id.clone()));
        found.set(Vec::new());
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            match crate::api::server_browse(&s).await {
                Ok(v) => {
                    error.set(None);
                    found.set(v);
                }
                Err(e) => error.set(Some(e)),
            }
        });
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        let _ = s;
    };
    let put = move |server: String, e: BrowseElementDto, action: Action| {
        let mut l = list.get_untracked();
        let d = e.duration_s;
        add_item(&mut l, None, item_for(&server, &e, action), d);
        save(l);
    };
    let rows = move || {
        let l = list.get();
        l.servers
            .iter()
            .map(|s| {
                let id = s.id.clone();
                let is_on = {
                    let id = id.clone();
                    Signal::derive(move || run.servers_on.with(|v| v.contains(&id)))
                };
                let light = {
                    let id = id.clone();
                    Signal::derive(move || status.with(|v| v.iter().find(|x| x.id == id).cloned()))
                };
                let net = s.kind != "simulation";
                let (s_toggle, s_browse, s_refresh) = (s.clone(), s.clone(), s.clone());
                let field = move |label: &'static str,
                                  testid: &'static str,
                                  value: String,
                                  f: fn(&mut ServerDto, &str)| {
                    let id = id.clone();
                    view! {
                        <label>{label}<input class="field mono" type="text" data-testid=testid prop:value=value
                            on:change=move |ev| { let v = event_target_value(&ev); edit(id.clone(), Box::new(move |s| f(s, &v))); } /></label>
                    }
                };
                let sid = s.id.clone();
                view! {
                    <div class="server" data-testid="server-row">
                        <div class="server-head">
                            <span class="server-light" data-testid="server-light"
                                data-state=move || match light.get().and_then(|l| l.online) { Some(true) => "ok", Some(false) => "bad", None => "idle" }
                                title=move || light.get().map(|l| l.message).unwrap_or_default()></span>
                            <strong>{s.name.clone()}</strong>
                            <span class="muted small">{kind_name(&s.kind)}</span>
                            <label class="desk-switch" title=tr("Allume ce serveur : rien n'est envoy\u{e9} tant qu'il est coup\u{e9}.")>
                                <input type="checkbox" data-testid="server-on" aria-label=format!("{} {}", tr("Serveur allum\u{e9}"), s.name)
                                    prop:checked=is_on on:change=move |ev| toggle(s_toggle.clone(), event_target_checked(&ev)) />
                                <span>{tr("Allum\u{e9}")}</span>
                            </label>
                            <button type="button" class="row-x" aria-label=format!("{} {}", tr("Supprimer"), s.name) disabled=move || ctl.busy.get() on:click=move |_| {
                                let mut l = list.get_untracked();
                                run.set_server_on(&sid, false);
                                remove_server(&mut l, &sid);
                                save(l);
                            }>{icons::close()}</button>
                        </div>
                        <div class="side-form">
                            {field(tr("Nom"), "server-name", s.name.clone(), |s, v| s.name = v.trim().to_string())}
                            {net.then(|| field(tr("Adresse IP"), "server-host", s.host.clone(), |s, v| s.host = v.trim().to_string()))}
                            {net.then(|| field(tr("Port"), "server-port", s.port.to_string(), |s, v| s.port = v.trim().parse().unwrap_or(-1)))}
                            {(s.kind == "artnet").then(|| field(tr("Univers"), "server-universe", s.universe.to_string(), |s, v| s.universe = v.trim().parse().unwrap_or(-1)))}
                        </div>
                        <div class="server-acts">
                            <button type="button" class="btn" data-testid="server-check" disabled=move || !is_on.get() on:click=move |_| refresh(s_refresh.clone())>{tr("V\u{e9}rifier")}</button>
                            <button type="button" class="btn" data-testid="server-browse" disabled=move || !is_on.get() on:click=move |_| browse(s_browse.clone())>{tr("Parcourir")}</button>
                        </div>
                    </div>
                }
            })
            .collect_view()
    };
    let elements = move || {
        let Some(server) = browsing.get() else {
            return ().into_any();
        };
        let items = found.get();
        if items.is_empty() {
            return view! { <p class="muted small" data-testid="browse-empty">{tr("Aucun \u{e9}l\u{e9}ment : allumez le serveur puis parcourez.")}</p> }.into_any();
        }
        view! {
            <ul class="browse" data-testid="browse-list">
                {items.into_iter().map(|e| {
                    let (a, b, srv_a, srv_b) = (e.clone(), e.clone(), server.clone(), server.clone());
                    view! {
                        <li>
                            <span>{e.element.label.clone()}</span>
                            <span class="muted small">{e.element.parent.clone()}</span>
                            <button type="button" class="btn" data-testid="browse-on" on:click=move |_| put(srv_a.clone(), a.clone(), Action::On)>{tr("ON")}</button>
                            <button type="button" class="btn" data-testid="browse-off" on:click=move |_| put(srv_b.clone(), b.clone(), Action::Off)>{tr("OFF")}</button>
                        </li>
                    }
                }).collect_view()}
            </ul>
        }
        .into_any()
    };
    view! {
        <section data-testid="servers-panel">
            <h3>{tr("Serveurs")}</h3>
            <p class="muted small" data-testid="servers-off-note">{tr("Chaque serveur est coup\u{e9} \u{e0} chaque d\u{e9}marrage. R\u{e9}seau local seulement.")}</p>
            {rows}
            <div class="side-form">
                <select class="field" data-testid="server-kind" aria-label=tr("Type de serveur") on:change=move |ev| kind.set(event_target_value(&ev))>
                    {KINDS.map(|k| view! { <option value=k.id()>{kind_name(k.id())}</option> })}
                </select>
                <button type="button" class="btn" data-testid="server-add" disabled=move || ctl.busy.get() on:click=add>{tr("Ajouter un serveur")}</button>
            </div>
            <div class="side-form">
                <button type="button" class="btn ghost" data-testid="smode-bridge-copy"
                    on:click=move |_| crate::ctx_menu::copy_text(cablepath_showctl::servers::smode::BRIDGE_SCRIPT)>{tr("Copier le script du pont Smode")}</button>
                <p class="muted small">{tr("Pour les \u{e9}ditions de Smode sans serveur HTTP : collez-le dans un \u{e9}l\u{e9}ment Python Script de Smode (Launch Mode : At Every Update), puis ajoutez un serveur HTTP 127.0.0.1, port 8081.")}</p>
            </div>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="server-error">{e}</p> })}
            {elements}
        </section>
    }
}
