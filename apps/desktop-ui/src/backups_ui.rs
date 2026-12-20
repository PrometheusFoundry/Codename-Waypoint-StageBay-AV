//! Réglages card "Sauvegardes du projet" (spec §13). One button saves a
//! consistent copy of the open project in its `backups/` folder; every
//! backup is listed with the result of a read-only check. "Restaurer"
//! writes a checked backup into a NEW project folder (never over the open
//! project or an existing folder). Nothing is deleted here.

use crate::i18n::tr;
use cablepath_app_dto::{ArchiveDto, BackupDto, RestoreDto};
use leptos::prelude::*;

/// "1,2 Mo" style size (decimal units, as the file manager shows).
pub fn size_label(bytes: u64) -> String {
    match bytes {
        b if b >= 1_000_000 => {
            format!("{:.1} {}", b as f64 / 1_000_000.0, tr("Mo")).replace('.', ",")
        }
        b if b >= 1_000 => format!("{:.0} {}", b as f64 / 1_000.0, tr("ko")),
        b => format!("{b} {}", tr("o")),
    }
}

/// Backups newest first (file names carry a sortable stamp).
pub fn newest_first(mut list: Vec<BackupDto>) -> Vec<BackupDto> {
    list.sort_by(|a, b| b.file_name.cmp(&a.file_name));
    list
}

#[component]
pub fn BackupsCard(
    /// A saved project is open.
    open: Signal<bool>,
    /// Backups as last read (empty before the first read).
    backups: RwSignal<Vec<BackupDto>>,
    error: RwSignal<Option<String>>,
    busy: RwSignal<bool>,
    on_backup: Callback<()>,
    /// File name of the backup chosen for restoring.
    restore: RwSignal<Option<String>>,
    /// Destination typed for the restore (`...\Nom.cablepath`).
    dest: RwSignal<String>,
    restored: RwSignal<Option<RestoreDto>>,
    /// (file name, destination).
    on_restore: Callback<(String, String)>,
    /// Where to write the archive (empty: the project's `archives/` folder).
    archive_dest: RwSignal<String>,
    archived: RwSignal<Option<ArchiveDto>>,
    on_archive: Callback<String>,
) -> impl IntoView {
    let rows = move || {
        newest_first(backups.get())
            .into_iter()
            .map(|b| {
                let name = b.file_name.clone();
                let can_restore = b.ok;
                let state = match (&b.ok, &b.problem) {
                    (true, _) => view! { <span class="chip ok">{tr("v\u{e9}rifi\u{e9}e")}</span> }.into_any(),
                    (false, p) => view! { <span class="chip warn" role="note">{p.clone().unwrap_or_else(|| "illisible".into())}</span> }.into_any(),
                };
                view! {
                    <tr data-testid="backup-row" data-ok=b.ok.to_string()>
                        <td class="mono" title=b.path.clone()>{b.file_name.clone()}</td>
                        <td>{size_label(b.bytes)}</td>
                        <td>{b.schema_version.map(|v| format!("{} {v}", tr("sch\u{e9}ma"))).unwrap_or_default()}</td>
                        <td>{state}</td>
                        <td>{can_restore.then(|| {
                            let n = name.clone();
                            view! {
                                <button type="button" class="btn compact" data-testid="backup-restore"
                                    on:click=move |_| { restored.set(None); restore.set(Some(n.clone())) }>{tr("Restaurer\u{2026}")}</button>
                            }
                        })}</td>
                    </tr>
                }
            })
            .collect_view()
    };
    view! {
        <section class="card" aria-label=tr("Sauvegardes du projet") data-testid="backups-card">
            <h3>{tr("Sauvegardes du projet")}</h3>
            <p class="muted small">
                {tr("Chaque modification est d\u{e9}j\u{e0} enregistr\u{e9}e. Une sauvegarde est une copie coh\u{e9}rente du projet (base de donn\u{e9}es, sans les originaux) dans le dossier backups/ du projet : elle n'est jamais remplac\u{e9}e ni supprim\u{e9}e par l'application. La base seule est copi\u{e9}e ; les copies des originaux restent dans sources/ du projet et suivent une restauration.")}
            </p>
            {move || (!open.get()).then(|| view! { <p class="muted" data-testid="backups-closed">{tr("Ouvrez un projet enregistr\u{e9} pour le sauvegarder.")}</p> })}
            {move || error.get().map(|e| view! { <p class="chip warn" role="alert" data-testid="backup-error">{e}</p> })}
            <div class="row">
                <button type="button" class="btn primary" data-testid="backup-create"
                    disabled=move || !open.get() || busy.get()
                    on:click=move |_| on_backup.run(())>{tr("Sauvegarder maintenant")}</button>
            </div>
            {move || restore.get().map(|file| {
                let f = file.clone();
                view! {
                    <div class="chip" role="group" aria-label=tr("Restaurer une sauvegarde") data-testid="backup-restore-form">
                        <span class="grow">
                            {tr("Restaurer ")}<span class="mono">{file}</span>{tr(" dans un nouveau projet (le projet ouvert ne change pas) : ")}
                            <input type="text" class="mono" data-testid="backup-dest" spellcheck="false"
                                placeholder=tr("Chemin absolu du nouveau projet, se terminant par .cablepath")
                                prop:value=move || dest.get()
                                on:input=move |ev| dest.set(event_target_value(&ev)) />
                        </span>
                        <button type="button" class="btn primary compact" data-testid="backup-restore-go"
                            disabled=move || busy.get() || dest.with(|d| d.trim().is_empty())
                            on:click=move |_| on_restore.run((f.clone(), dest.get_untracked()))>{tr("Restaurer")}</button>
                        <button type="button" class="btn compact" data-testid="backup-restore-cancel"
                            on:click=move |_| restore.set(None)>{tr("Annuler")}</button>
                    </div>
                }
            })}
            {move || restored.get().map(|r| {
                let extra = match (r.copied_files, r.bad_copies) {
                    (n, 0) => format!("{n} {}", tr("copie(s) d'original reprise(s).")),
                    (_, n) => format!("{n} {}", tr("copie(s) d'original manquante(s) ou modifi\u{e9}e(s) : l'ouverture les signalera.")),
                };
                view! { <p class="chip ok" role="status" data-testid="backup-restored">{tr("Projet restaur\u{e9} : ")}<span class="mono">{r.path}</span>". "{extra}{tr(" Ouvrez-le depuis Projets.")}</p> }
            })}
            <div class="row" data-testid="archive-row">
                <input type="text" class="mono grow" data-testid="archive-dest" spellcheck="false"
                    placeholder=tr("Archive .zip : vide = dossier archives/ du projet, ou chemin absolu d'un nouveau fichier .zip")
                    prop:value=move || archive_dest.get()
                    on:input=move |ev| archive_dest.set(event_target_value(&ev)) />
                <button type="button" class="btn" data-testid="archive-create"
                    disabled=move || !open.get() || busy.get()
                    title=tr("Base de donn\u{e9}es, originaux copi\u{e9}s, exports et manifeste SHA-256, relus avant d'\u{ea}tre accept\u{e9}s")
                    on:click=move |_| { archived.set(None); on_archive.run(archive_dest.get_untracked()) }>{tr("Archiver le projet")}</button>
            </div>
            {move || archived.get().map(|a| view! {
                <p class="chip ok" role="status" data-testid="archive-done">
                    {tr("Archive v\u{e9}rifi\u{e9}e : ")}<span class="mono">{a.path}</span>" ("{a.files}{tr(" fichiers, ")}{size_label(a.bytes)}")."
                </p>
            })}
            {move || (open.get() && backups.with(Vec::is_empty)).then(|| view! { <p class="muted small" data-testid="backups-empty">{tr("Aucune sauvegarde pour l'instant.")}</p> })}
            {move || (!backups.with(Vec::is_empty)).then(|| view! {
                <table class="table" data-testid="backups-table">
                    <thead><tr><th>{tr("Fichier")}</th><th>{tr("Taille")}</th><th>{tr("Version")}</th><th>{tr("V\u{e9}rification")}</th><th></th></tr></thead>
                    <tbody>{rows()}</tbody>
                </table>
            })}
        </section>
    }
}

/// The stateful card: reads the backups when a project opens and runs
/// "Sauvegarder maintenant" (desktop app only; otherwise nothing happens).
#[component]
pub fn BackupsSection(open: Signal<bool>) -> impl IntoView {
    let backups: RwSignal<Vec<BackupDto>> = RwSignal::new(Vec::new());
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let busy = RwSignal::new(false);
    let restore: RwSignal<Option<String>> = RwSignal::new(None);
    let dest = RwSignal::new(String::new());
    let restored: RwSignal<Option<RestoreDto>> = RwSignal::new(None);
    let archive_dest = RwSignal::new(String::new());
    let archived: RwSignal<Option<ArchiveDto>> = RwSignal::new(None);
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        Effect::new(move |_| {
            if open.get() {
                leptos::task::spawn_local(async move {
                    match crate::api::ws_list_backups().await {
                        Ok(l) => {
                            backups.set(l);
                            error.set(None);
                        }
                        Err(e) => error.set(Some(e)),
                    }
                });
            } else {
                backups.set(Vec::new());
            }
        });
    }
    let on_backup = Callback::new(move |()| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        {
            busy.set(true);
            leptos::task::spawn_local(async move {
                match crate::api::ws_create_backup().await {
                    Ok(l) => {
                        backups.set(l);
                        error.set(None);
                    }
                    Err(e) => error.set(Some(e)),
                }
                busy.set(false);
            });
        }
    });
    let on_restore = Callback::new(move |(file, to): (String, String)| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        {
            busy.set(true);
            leptos::task::spawn_local(async move {
                match crate::api::ws_restore_backup(&file, to.trim()).await {
                    Ok(r) => {
                        restored.set(Some(r));
                        restore.set(None);
                        dest.set(String::new());
                        error.set(None);
                    }
                    Err(e) => error.set(Some(e)),
                }
                busy.set(false);
            });
        }
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        let _ = (file, to);
    });
    let on_archive = Callback::new(move |to: String| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        {
            busy.set(true);
            leptos::task::spawn_local(async move {
                let to = to.trim().to_string();
                let target = (!to.is_empty()).then_some(to.as_str());
                match crate::api::ws_create_archive(target).await {
                    Ok(a) => {
                        archived.set(Some(a));
                        error.set(None);
                    }
                    Err(e) => error.set(Some(e)),
                }
                busy.set(false);
            });
        }
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        let _ = to;
    });
    view! {
        <BackupsCard open=open backups=backups error=error busy=busy on_backup=on_backup
            restore=restore dest=dest restored=restored on_restore=on_restore
            archive_dest=archive_dest archived=archived on_archive=on_archive />
    }
}
