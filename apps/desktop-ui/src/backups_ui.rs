//! Réglages card "Sauvegardes du projet" (spec §13). One button saves a
//! consistent copy of the open project in its `backups/` folder; every
//! backup is listed with the result of a read-only check. Nothing is
//! restored or deleted here: a backup is a safe copy to keep.

use cablepath_app_dto::BackupDto;
use leptos::prelude::*;

/// "1,2 Mo" style size (decimal units, as the file manager shows).
pub fn size_label(bytes: u64) -> String {
    match bytes {
        b if b >= 1_000_000 => format!("{:.1} Mo", b as f64 / 1_000_000.0).replace('.', ","),
        b if b >= 1_000 => format!("{:.0} ko", b as f64 / 1_000.0),
        b => format!("{b} o"),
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
) -> impl IntoView {
    let rows = move || {
        newest_first(backups.get())
            .into_iter()
            .map(|b| {
                let state = match (&b.ok, &b.problem) {
                    (true, _) => view! { <span class="chip ok">"v\u{e9}rifi\u{e9}e"</span> }.into_any(),
                    (false, p) => view! { <span class="chip warn" role="note">{p.clone().unwrap_or_else(|| "illisible".into())}</span> }.into_any(),
                };
                view! {
                    <tr data-testid="backup-row" data-ok=b.ok.to_string()>
                        <td class="mono" title=b.path.clone()>{b.file_name.clone()}</td>
                        <td>{size_label(b.bytes)}</td>
                        <td>{b.schema_version.map(|v| format!("sch\u{e9}ma {v}")).unwrap_or_default()}</td>
                        <td>{state}</td>
                    </tr>
                }
            })
            .collect_view()
    };
    view! {
        <section class="card" aria-label="Sauvegardes du projet" data-testid="backups-card">
            <h3>"Sauvegardes du projet"</h3>
            <p class="muted small">
                "Chaque modification est d\u{e9}j\u{e0} enregistr\u{e9}e. Une sauvegarde est une copie coh\u{e9}rente du projet (base de donn\u{e9}es, sans les originaux) dans le dossier backups/ du projet : elle n'est jamais remplac\u{e9}e ni supprim\u{e9}e par l'application. La restauration n'est pas encore disponible : copiez le fichier au besoin."
            </p>
            {move || (!open.get()).then(|| view! { <p class="muted" data-testid="backups-closed">"Ouvrez un projet enregistr\u{e9} pour le sauvegarder."</p> })}
            {move || error.get().map(|e| view! { <p class="chip warn" role="alert" data-testid="backup-error">{e}</p> })}
            <div class="row">
                <button type="button" class="btn primary" data-testid="backup-create"
                    disabled=move || !open.get() || busy.get()
                    on:click=move |_| on_backup.run(())>"Sauvegarder maintenant"</button>
            </div>
            {move || (open.get() && backups.with(Vec::is_empty)).then(|| view! { <p class="muted small" data-testid="backups-empty">"Aucune sauvegarde pour l'instant."</p> })}
            {move || (!backups.with(Vec::is_empty)).then(|| view! {
                <table class="table" data-testid="backups-table">
                    <thead><tr><th>"Fichier"</th><th>"Taille"</th><th>"Version"</th><th>"V\u{e9}rification"</th></tr></thead>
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
    view! { <BackupsCard open=open backups=backups error=error busy=busy on_backup=on_backup /> }
}
