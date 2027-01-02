//! Slides (ADR-0018 phase 2): bring a folder of slide pictures into the one cue
//! list, one cue per slide, and write each slide's speaker notes. The rules are
//! `cablepath_showctl::slides`. Nothing here fires a cue.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{CueDto, CueListDto, showcontrol};
use cablepath_showctl::slides::{Slide, deck_from_files};
use leptos::prelude::*;

/// The slide of a cue; `None` for other kinds or unreadable settings.
pub fn slide_of(c: &CueDto) -> Option<Slide> {
    (c.kind == "slide")
        .then(|| showcontrol::slide_cue(&c.payload).ok())
        .flatten()
}

/// What the list's Target column shows.
pub fn target(c: &CueDto) -> String {
    slide_of(c)
        .map(|s| s.file.rsplit(['/', '\\']).next().unwrap_or("").to_string())
        .unwrap_or_default()
}

/// The folder's own name, used as the deck's name.
pub fn deck_name(dir: &str) -> String {
    dir.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .to_string()
}

/// Add one `slide` cue per picture at the end of the list, in reading order.
/// Returns how many were added; the list is untouched when the folder is refused.
pub fn add_deck(l: &mut CueListDto, dir: &str, files: &[String]) -> Result<usize, String> {
    let deck = deck_name(dir);
    let slides = deck_from_files(&deck, files)?;
    let n = slides.len();
    for s in slides {
        let id = crate::media_server_ui::insert_cue(l, "slide", None);
        if let Some(c) = l.cues.iter_mut().find(|c| c.id == id) {
            c.name = format!("{deck} {}", s.number);
            c.payload = showcontrol::slide_payload(&s);
        }
    }
    Ok(n)
}

/// Whether the path given is a PDF or PowerPoint rather than a folder.
pub fn is_document(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    [".pdf", ".pptx", ".ppt", ".ppsx", ".pps", ".pptm"]
        .iter()
        .any(|e| p.ends_with(e))
}

/// Give the slides of these files their notes; `notes` follows `files`.
pub fn apply_notes(l: &mut CueListDto, files: &[String], notes: &[String]) {
    for c in &mut l.cues {
        let Some(s) = slide_of(c) else { continue };
        let note = files.iter().position(|f| *f == s.file).and_then(|i| notes.get(i));
        if let Some(n) = note.filter(|n| !n.is_empty()) {
            // The importer already keeps notes within the limit.
            let _ = set_notes(c, n);
        }
    }
}

/// The message that shows a slide in the media player. All slides of an output
/// share one player id, so a slide takes the place of the one showing.
pub fn player_message(c: &CueDto) -> Option<serde_json::Value> {
    let s = slide_of(c)?;
    Some(serde_json::json!({
        "op": "run",
        "id": s.player_id(),
        "cue": s.player_cue(&c.name, c.duration_ms),
    }))
}

/// The armed slides of the list, in order: what the speaker remote walks through.
pub fn slide_refs(l: &CueListDto) -> Vec<cablepath_liveops::remote::SlideRef> {
    l.cues
        .iter()
        .filter(|c| c.armed)
        .filter_map(|c| {
            slide_of(c).map(|s| cablepath_liveops::remote::SlideRef {
                id: c.id,
                name: c.name.clone(),
                notes: s.notes,
                file: s.file,
            })
        })
        .collect()
}

/// The speaker remote's switch, with the address and code while it is on.
#[component]
pub fn RemotePanel(ctl: ProjectCtl) -> impl IntoView {
    let runner = ctl.runner;
    view! {
        <section class="lo-remote" data-testid="liveops-remote" aria-label=tr("T\u{e9}l\u{e9}commande de l\u{2019}orateur")>
            <div class="pane-head"><h2>{tr("T\u{e9}l\u{e9}commande de l\u{2019}orateur")}</h2></div>
            <p class="muted">{tr("Une page sur le r\u{e9}seau local montre les notes et passe \u{e0} la diapo suivante ou pr\u{e9}c\u{e9}dente. Elle est \u{e9}teinte \u{e0} chaque d\u{e9}marrage. La connexion n\u{2019}est pas chiffr\u{e9}e : utilisez un r\u{e9}seau de confiance.")}</p>
            <label class="check"><input type="checkbox" data-testid="remote-on"
                prop:checked=move || runner.remote.with(Option::is_some)
                on:change=move |ev| runner.set_remote(event_target_checked(&ev)) />
                " "{tr("Activer la t\u{e9}l\u{e9}commande")}</label>
            {move || runner.remote.get().map(|(url, code)| {
                let qr = cablepath_liveops::remote::qr_svg(&url).unwrap_or_default();
                let copy_url = url.clone();
                view! {
                    <p class="remote-status" data-testid="remote-status" role="status">
                        <strong>{tr("La t\u{e9}l\u{e9}commande est allum\u{e9}e.")}</strong></p>
                    <ol class="remote-steps">
                        <li>{tr("Branchez le t\u{e9}l\u{e9}phone sur le m\u{ea}me Wi-Fi que cet ordinateur.")}</li>
                        <li>{tr("Scannez ce code avec l\u{2019}appareil photo : le code d\u{2019}acc\u{e8}s est d\u{e9}j\u{e0} dedans.")}</li>
                    </ol>
                    <div class="remote-qr" data-testid="remote-qr" inner_html=qr
                        style:width="240px" style:height="240px" style:background="#fff"></div>
                    <p data-testid="remote-url">{tr("Adresse \u{e0} ouvrir sur le t\u{e9}l\u{e9}phone :")}" "<span class="mono">{url}</span>
                        " "<button class="btn" data-testid="remote-copy"
                            on:click=move |_| crate::ctx_menu::copy_text(&copy_url)>{tr("Copier l\u{2019}adresse")}</button></p>
                    <p data-testid="remote-code">{tr("Code :")}" "<strong class="mono">{code}</strong></p>
                    <RemoteDevices ctl=ctl />
                    <FirewallHelp ctl=ctl />
                }
            })}
            {move || runner.net_error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
        </section>
    }
}

/// Notes of one slide cue, in the cue inspector.
#[component]
pub fn SlideFields(
    ctl: ProjectCtl,
    current: Memo<Option<CueDto>>,
    error: RwSignal<Option<String>>,
) -> impl IntoView {
    view! {
        <div class="side-form qw-form" data-testid="slide-fields">
            <label>{tr("Notes de l\u{2019}orateur")}
                <textarea class="field" rows="8" data-testid="slide-notes"
                    prop:value=move || current.with(|c| c.as_ref().and_then(slide_of).map(|s| s.notes).unwrap_or_default())
                    on:change=move |ev| {
                        let text = event_target_value(&ev);
                        if let Some(id) = current.with(|c| c.as_ref().map(|c| c.id)) {
                            crate::media_server_ui::commit(ctl, id, error, |c| set_notes(c, &text));
                        }
                    }></textarea></label>
            <p class="muted">{tr("Les notes restent dans StageBay : elles ne sont jamais envoy\u{e9}es \u{e0} la sortie.")}</p>
        </div>
    }
}

/// Change a slide cue's notes. Refused text leaves the cue alone.
pub fn set_notes(c: &mut CueDto, text: &str) -> Result<(), String> {
    let mut s = showcontrol::slide_cue(&c.payload)?;
    s.notes = text.to_string();
    if s.notes.chars().count() > cablepath_showctl::slides::MAX_NOTES {
        return Err("notes trop longues".into());
    }
    c.payload = showcontrol::slide_payload(&s);
    Ok(())
}

/// The Slides section of Live Operations: import a folder, then read the deck
/// with its notes.
#[component]
pub fn SlidesPanel(ctl: ProjectCtl) -> impl IntoView {
    let list = ctl.cue_list;
    let folder = RwSignal::new(String::new());
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let busy = RwSignal::new(false);
    let import = move |_| {
        let dir = folder.get_untracked().trim().to_string();
        if dir.is_empty() {
            return;
        }
        busy.set(true);
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            // A document is turned into pictures first; a folder holds them.
            let found = if is_document(&dir) {
                crate::api::ws_slide_document(&dir).await
            } else {
                crate::api::ws_slide_folder(&dir)
                    .await
                    .map(|files| (dir.clone(), files, Vec::new()))
            };
            match found {
                Ok((deck, files, notes)) => {
                    let mut l = list.get_untracked();
                    match add_deck(&mut l, &deck, &files) {
                        Ok(_) => {
                            apply_notes(&mut l, &files, &notes);
                            error.set(None);
                            folder.set(String::new());
                            ctl.on_set_cue_list.run(l);
                        }
                        Err(e) => error.set(Some(e)),
                    }
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        {
            let _ = dir;
            busy.set(false);
        }
    };
    let browse = move |kind: &'static str| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            match crate::api::pick_path(kind).await {
                Ok(Some(p)) => folder.set(p),
                Ok(None) => {}
                Err(e) => error.set(Some(e)),
            }
        });
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        let _ = kind;
    };
    let rows = move || {
        list.with(|l| {
            l.cues
                .iter()
                .filter_map(|c| slide_of(c).map(|s| (c.clone(), s)))
                .map(|(c, s)| {
                    view! {
                        <tr data-testid="slide-row">
                            <td class="num mono">{c.number.clone()}</td>
                            <td>{c.name.clone()}</td>
                            <td class="mono">{target(&c)}</td>
                            <td data-testid="slide-row-notes">{s.notes}</td>
                        </tr>
                    }
                })
                .collect_view()
        })
    };
    view! {
        <section class="lo-slides" data-testid="liveops-slides" aria-label=tr("Diapos")>
            <div class="pane-head"><h2>{tr("Diapos")}</h2></div>
            <p class="muted">{tr("Choisissez un PDF, un PowerPoint ou un dossier d\u{2019}images (PNG ou JPG). Les PowerPoint demandent PowerPoint sous Windows.")}</p>
            <div class="side-form">
                <label>{tr("Dossier ou fichier")}<input class="field mono" type="text" data-testid="slides-folder"
                    prop:value=move || folder.get() on:input=move |ev| folder.set(event_target_value(&ev)) /></label>
                <button type="button" class="btn" data-testid="slides-browse" on:click=move |_| browse("slides")>{tr("Parcourir\u{2026}")}</button>
                <button type="button" class="btn" data-testid="slides-browse-file" on:click=move |_| browse("slides-file")>{tr("Choisir un fichier\u{2026}")}</button>
                <button type="button" class="btn" data-testid="slides-import" prop:disabled=move || busy.get() on:click=import>{tr("Importer les diapos")}</button>
            </div>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="slides-error">{e}</p> })}
            {move || list.with(|l| !l.cues.iter().any(|c| c.kind == "slide")).then(|| view! { <p class="muted" data-testid="slides-empty">{tr("Aucune diapo dans ce spectacle.")}</p> })}
            <table class="table" data-testid="slides-table">
                <thead><tr>
                    <th class="num">{tr("Q")}</th><th>{tr("Nom")}</th><th>{tr("Cible")}</th><th>{tr("Notes de l\u{2019}orateur")}</th>
                </tr></thead>
                <tbody>{rows}</tbody>
            </table>
        </section>
    }
}

/// The Windows Firewall step: shows whether the rule is in place and lets the
/// operator add or remove it with a click. Nothing changes without the click;
/// Windows then shows its own administrator prompt.
#[component]
fn FirewallHelp(ctl: ProjectCtl) -> impl IntoView {
    // "allowed", "missing", "unsupported" or "" while unknown.
    let status = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let runner = ctl.runner;
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    leptos::task::spawn_local(async move {
        if let Ok(s) = crate::api::remote_firewall_status().await {
            status.set(s);
        }
    });
    let change = move |add: bool| {
        busy.set(true);
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            match crate::api::remote_firewall_set(add).await {
                Ok(s) => status.set(s),
                Err(e) => runner.net_error.set(Some(e)),
            }
            busy.set(false);
        });
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        {
            let _ = (add, runner);
            busy.set(false);
        }
    };
    view! {
        <div class="remote-firewall" data-testid="remote-firewall">
            {move || match status.get().as_str() {
                "allowed" => view! {
                    <p data-testid="firewall-allowed">{tr("Pare-feu : la r\u{e8}gle est en place (r\u{e9}seau local seulement).")}</p>
                    <button class="btn" data-testid="firewall-remove" prop:disabled=move || busy.get()
                        on:click=move |_| change(false)>{tr("Retirer la r\u{e8}gle du pare-feu")}</button>
                }.into_any(),
                "missing" => view! {
                    <p class="muted">{tr("Le t\u{e9}l\u{e9}phone ne se connecte pas ? Le pare-feu de Windows bloque peut-\u{ea}tre la page. Ce bouton ajoute une r\u{e8}gle pour ce programme, r\u{e9}seau local seulement. Windows demandera votre permission.")}</p>
                    <button class="btn" data-testid="firewall-add" prop:disabled=move || busy.get()
                        on:click=move |_| change(true)>{tr("Autoriser dans le pare-feu")}</button>
                }.into_any(),
                _ => ().into_any(),
            }}
        </div>
    }
}

/// Who is connected to the remote, who is asking to, and the switch to let
/// devices in without asking. A device with the right code waits here until the
/// operator answers.
#[component]
fn RemoteDevices(ctl: ProjectCtl) -> impl IntoView {
    let runner = ctl.runner;
    view! {
        <div class="remote-devices" data-testid="remote-devices">
            {move || {
                let all = runner.remote_devices.get();
                if all.is_empty() {
                    view! {
                        <p class="remote-wait" data-testid="remote-waiting" role="status">
                            <span class="spinner" aria-hidden="true"></span>
                            {tr("En attente d\u{2019}un appareil\u{2026} Scannez le code avec le t\u{e9}l\u{e9}phone.")}
                        </p>
                    }.into_any()
                } else {
                    all.into_iter().map(|d| {
                        let ip = d.ip.clone();
                        let (allow_ip, refuse_ip) = (ip.clone(), ip.clone());
                        let who = format!("{} ({})", d.label, d.ip);
                        match d.verdict.as_str() {
                            "pending" => view! {
                                <div class="remote-ask" data-testid="remote-ask" role="alert">
                                    <p><span class="spinner" aria-hidden="true"></span>
                                        <strong>{who}</strong>" "{tr("veut se connecter \u{e0} la t\u{e9}l\u{e9}commande.")}</p>
                                    <button class="btn" data-testid="remote-allow"
                                        on:click=move |_| runner.decide_device(allow_ip.clone(), true)>{tr("Autoriser")}</button>
                                    " "
                                    <button class="btn" data-testid="remote-refuse"
                                        on:click=move |_| runner.decide_device(refuse_ip.clone(), false)>{tr("Refuser")}</button>
                                </div>
                            }.into_any(),
                            "allowed" => {
                                let live = d.seen_ago <= 5;
                                view! {
                                    <p data-testid="remote-device">
                                        <strong>{who}</strong>" \u{b7} "
                                        {if live { tr("connect\u{e9}") } else { tr("plus de signal") }}
                                        " "
                                        <button class="btn" data-testid="remote-cut"
                                            on:click=move |_| runner.decide_device(refuse_ip.clone(), false)>{tr("Couper l\u{2019}acc\u{e8}s")}</button>
                                    </p>
                                }.into_any()
                            }
                            _ => view! {
                                <p class="muted" data-testid="remote-device">
                                    {who}" \u{b7} "{tr("refus\u{e9}")}" "
                                    <button class="btn" on:click=move |_| runner.decide_device(allow_ip.clone(), true)>{tr("Autoriser")}</button>
                                </p>
                            }.into_any(),
                        }
                    }).collect_view().into_any()
                }
            }}
            <label class="check"><input type="checkbox" data-testid="remote-auto"
                prop:checked=move || runner.remote_auto.get()
                on:change=move |ev| runner.set_remote_auto(event_target_checked(&ev)) />
                " "{tr("Laisser entrer les appareils sans demander")}</label>
        </div>
    }
}
