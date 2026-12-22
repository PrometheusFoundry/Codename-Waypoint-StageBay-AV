//! Cable library section (spec §8): the project's cable types, with search,
//! category filter, archived toggle and an edit form. Every value shown
//! comes from the core; lengths typed here are parsed by the core with the
//! project's measurement settings (nothing is converted in the UI).

use crate::format::{UnitMode, format_length};
use crate::i18n::tr;
use crate::icons;
use cablepath_app_dto::{
    CableTypeDto, CableTypeInputDto, LibraryExportDto, LibraryPreviewDto, SlackPolicyDto,
};
use leptos::prelude::*;

/// Handles of the library screen, created once by the app.
#[derive(Clone, Copy)]
pub struct LibraryCtl {
    /// A project is open (the library is saved in it).
    pub open: Signal<bool>,
    pub types: RwSignal<Vec<CableTypeDto>>,
    /// Inventory families (for "longueurs de l'inventaire").
    pub families: Signal<Vec<String>>,
    pub busy: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    /// Form state: `None` closed, `Some(None)` new type, `Some(Some(id))`
    /// editing that type. The app closes it after a successful save.
    pub form: RwSignal<Option<Option<String>>>,
    pub units: RwSignal<UnitMode>,
    pub on_create: Callback<CableTypeInputDto>,
    pub on_update: Callback<(String, CableTypeInputDto)>,
    pub on_duplicate: Callback<String>,
    pub on_archive: Callback<(String, bool)>,
    /// Slack rules of the project (a type's own rule is keyed by its name).
    pub slack: Signal<Vec<SlackPolicyDto>>,
    /// Library file path (import, or company template to save or load).
    pub file_path: RwSignal<String>,
    /// Staged import under review (nothing applied yet).
    pub preview: RwSignal<Option<LibraryPreviewDto>>,
    /// Last file written, or why not.
    pub exported: RwSignal<Option<Result<LibraryExportDto, String>>>,
    pub on_preview: Callback<String>,
    pub on_apply: Callback<()>,
    pub on_cancel: Callback<()>,
    /// `None`: the project's exports folder; `Some(path)`: a template file.
    pub on_export: Callback<Option<String>>,
}

impl LibraryCtl {
    /// Handles that do nothing (tests).
    pub fn inert(open: bool) -> Self {
        LibraryCtl {
            open: Signal::stored(open),
            types: RwSignal::new(Vec::new()),
            families: Signal::stored(Vec::new()),
            busy: RwSignal::new(false),
            error: RwSignal::new(None),
            form: RwSignal::new(None),
            units: RwSignal::new(UnitMode::default()),
            on_create: Callback::new(|_: CableTypeInputDto| {}),
            on_update: Callback::new(|_: (String, CableTypeInputDto)| {}),
            on_duplicate: Callback::new(|_: String| {}),
            on_archive: Callback::new(|_: (String, bool)| {}),
            slack: Signal::stored(Vec::new()),
            file_path: RwSignal::new(String::new()),
            preview: RwSignal::new(None),
            exported: RwSignal::new(None),
            on_preview: Callback::new(|_: String| {}),
            on_apply: Callback::new(|_: ()| {}),
            on_cancel: Callback::new(|_: ()| {}),
            on_export: Callback::new(|_: Option<String>| {}),
        }
    }
}

/// The lengths of a type for display, in the project format, joined by
/// "; " (the same separator the form accepts).
pub fn lengths_text(t: &CableTypeDto, units: UnitMode) -> String {
    t.lengths_um
        .iter()
        .map(|&u| format_length(u, units.compact()))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The slack rule a type's cables are calculated with: its own (keyed by
/// its name), else the default one. `None`: no slack.
pub fn slack_text(name: &str, slack: &[SlackPolicyDto], units: UnitMode) -> Option<String> {
    let own = slack.iter().find(|p| p.family.as_deref() == Some(name));
    let p = own.or_else(|| slack.iter().find(|p| p.family.is_none()))?;
    let pct = format!("{}", p.percent_bp as f64 / 100.0).replace('.', ",");
    let mode = units.compact();
    let text = format!(
        "{pct} % ({} \u{2013} {})",
        format_length(p.min_um, mode),
        format_length(p.max_um, mode)
    );
    let approved = p.approved_by.is_some() && p.approved_date.is_some();
    Some(match (own.is_some(), approved) {
        (true, true) => text,
        (false, true) => format!("{text} \u{b7} {}", tr("d\u{e9}faut")),
        (_, false) => format!("{text} \u{b7} {}", tr("non approuv\u{e9}e")),
    })
}

/// Label of an import change.
pub fn change_label(code: &str) -> &'static str {
    match code {
        "added" => tr("nouveau"),
        "changed" => tr("modifi\u{e9}"),
        _ => tr("inchang\u{e9}"),
    }
}

#[component]
fn FilesCard(ctl: LibraryCtl) -> impl IntoView {
    let path_empty = move || ctl.file_path.with(|p| p.trim().is_empty());
    let exported = move || {
        ctl.exported.get().map(|r| match r {
            Ok(e) => view! {
                <p class="chip ok" role="status" data-testid="lib-export-result">
                    {format!("{} {} : {}", e.type_count, tr("type(s) \u{e9}crit(s)"), e.path)}
                </p>
            }
            .into_any(),
            Err(e) => {
                view! { <p role="alert" class="blockers" data-testid="lib-export-result">{e}</p> }
                    .into_any()
            }
        })
    };
    view! {
        <section data-testid="lib-files" aria-label=tr("Fichiers de biblioth\u{e8}que")>
            <h3>{tr("Importer, exporter, mod\u{e8}les")}</h3>
            <div class="side-actions">
                <input class="field mono" type="text" data-testid="lib-file-path" aria-label=tr("Fichier de biblioth\u{e8}que")
                    placeholder=tr("Chemin absolu du fichier .csv")
                    prop:value=move || ctl.file_path.get()
                    on:input=move |ev| ctl.file_path.set(event_target_value(&ev)) />
                <button type="button" class="btn" data-testid="lib-import-preview"
                    disabled=move || ctl.busy.get() || path_empty()
                    on:click=move |_| ctl.on_preview.run(ctl.file_path.get_untracked())>{icons::upload()}{tr("Charger / importer")}</button>
                <button type="button" class="btn" data-testid="lib-save-template"
                    disabled=move || ctl.busy.get() || path_empty() || ctl.types.with(Vec::is_empty)
                    on:click=move |_| ctl.on_export.run(Some(ctl.file_path.get_untracked()))>{tr("Enregistrer comme mod\u{e8}le")}</button>
                <button type="button" class="btn" data-testid="lib-export"
                    disabled=move || ctl.busy.get() || ctl.types.with(Vec::is_empty)
                    on:click=move |_| ctl.on_export.run(None)>{tr("Exporter (dossier du projet)")}</button>
            </div>
            {exported}
            <p class="muted small">{tr("Un mod\u{e8}le d'entreprise est un fichier de biblioth\u{e8}que (.csv) gard\u{e9} hors du projet : enregistrez-le ici, chargez-le dans un autre projet. Un import est v\u{e9}rifi\u{e9} et montr\u{e9} avant d'\u{ea}tre appliqu\u{e9} ; il ajoute ou met \u{e0} jour des types (par nom), il n'en supprime jamais.")}</p>
            <p class="muted small">{tr("Enregistr\u{e9}e dans le projet. Le type choisi pour un c\u{e2}ble fixe ses longueurs standard ; chaque modification cr\u{e9}e une r\u{e9}vision, not\u{e9}e dans le r\u{e9}sultat du c\u{e2}ble.")}</p>
        </section>
    }
}

/// What an import would change, shown before anything is applied.
#[component]
fn ImportReview(ctl: LibraryCtl) -> impl IntoView {
    move || {
        ctl.preview.get().map(|p| {
            let can = p.can_apply();
            let count = |c: &str| p.rows.iter().filter(|r| r.change == c).count();
            let summary = if p.errors.is_empty() {
                format!(
                    "{} {} \u{b7} {} {} \u{b7} {} {} \u{b7} {} {}",
                    count("added"),
                    tr("nouveau(x)"),
                    count("changed"),
                    tr("modifi\u{e9}(s)"),
                    count("unchanged"),
                    tr("inchang\u{e9}(s)"),
                    p.kept.len(),
                    tr("gard\u{e9}(s) tel(s) quel(s)")
                )
            } else {
                format!("{} {}", p.errors.len(), tr("erreur(s) : rien ne peut \u{ea}tre appliqu\u{e9}"))
            };
            let rows = p
                .rows
                .iter()
                .map(|r| {
                    view! {
                        <tr data-testid="lib-review-row" data-change=r.change.clone()>
                            <td class="mono">{r.line}</td>
                            <td class="mono">{r.type_id.clone()}</td>
                            <td>{r.name.clone()}</td>
                            <td><span class="chip mini">{change_label(&r.change)}</span></td>
                            <td class="small">{r.fields.join(", ")}</td>
                        </tr>
                    }
                })
                .collect_view();
            let errors = (!p.errors.is_empty()).then(|| {
                let items = p.errors.iter().map(|e| view! { <li>{e.clone()}</li> }).collect_view();
                view! { <ul role="alert" class="blockers" data-testid="lib-import-errors">{items}</ul> }
            });
            let kept = (!p.kept.is_empty()).then(|| {
                view! { <p class="muted small" data-testid="lib-kept">{format!("{} : {}", tr("Gard\u{e9}s tels quels (absents du fichier)"), p.kept.join(", "))}</p> }
            });
            view! {
                <div class="lib-review" data-testid="lib-review">
                    <p><strong>{p.file_name.clone()}</strong>" \u{b7} "<span data-testid="lib-review-summary">{summary}</span></p>
                    {errors}
                    {(!p.rows.is_empty()).then(|| view! {
                        <table class="table">
                            <thead><tr><th>{tr("Ligne")}</th><th>"ID"</th><th>{tr("Nom")}</th><th>{tr("Changement")}</th><th>{tr("Champs")}</th></tr></thead>
                            <tbody>{rows}</tbody>
                        </table>
                    })}
                    {kept}
                    <div class="plan-bar">
                        <button type="button" class="btn primary" data-testid="lib-import-apply"
                            disabled=move || ctl.busy.get() || !can
                            on:click=move |_| ctl.on_apply.run(())>{icons::check()}{tr("Appliquer")}</button>
                        <button type="button" class="btn" data-testid="lib-import-cancel"
                            on:click=move |_| ctl.on_cancel.run(())>{tr("Annuler")}</button>
                    </div>
                </div>
            }
        })
    }
}

/// Does `t` match the search text (name, id, category, connector,
/// manufacturer, part number; ignoring case)?
pub fn matches_search(t: &CableTypeDto, q: &str) -> bool {
    let q = q.trim().to_lowercase();
    q.is_empty()
        || [
            &t.name,
            &t.type_id,
            &t.category,
            &t.connector,
            &t.manufacturer,
            &t.part_number,
        ]
        .iter()
        .any(|f| f.to_lowercase().contains(&q))
}

/// The form's starting values: a type's fields (lengths as editable text),
/// or a blank new type.
pub fn form_input(t: Option<&CableTypeDto>, units: UnitMode) -> CableTypeInputDto {
    match t {
        Some(t) => CableTypeInputDto {
            name: t.name.clone(),
            category: t.category.clone(),
            manufacturer: t.manufacturer.clone(),
            part_number: t.part_number.clone(),
            description: t.description.clone(),
            connector: t.connector.clone(),
            color: t.color.clone(),
            default_quantity: t.default_quantity,
            notes: t.notes.clone(),
            stock: t.stock.clone(),
            lengths: if t.stock == "own" {
                lengths_text(t, units)
            } else {
                String::new()
            },
        },
        None => CableTypeInputDto {
            color: "#22d3ee".into(),
            default_quantity: 1,
            stock: "own".into(),
            ..Default::default()
        },
    }
}

#[component]
fn TypeForm(ctl: LibraryCtl, editing: Option<String>) -> impl IntoView {
    let units = ctl.units.get_untracked();
    let start = ctl.types.with_untracked(|ts| {
        form_input(
            editing
                .as_ref()
                .and_then(|id| ts.iter().find(|t| &t.type_id == id)),
            units,
        )
    });
    let f = RwSignal::new(start);
    let field = move |label: &'static str,
                      testid: &'static str,
                      get: fn(&CableTypeInputDto) -> String,
                      set: fn(&mut CableTypeInputDto, String)| {
        view! {
            <label class="lib-field">
                <span class="rd-label">{label}</span>
                <input class="field" type="text" data-testid=testid aria-label=label
                    prop:value=move || f.with(get)
                    on:input=move |ev| { let v = event_target_value(&ev); f.update(|x| set(x, v)); } />
            </label>
        }
    };
    let archived = editing.as_ref().is_some_and(|id| {
        ctl.types
            .with_untracked(|ts| ts.iter().any(|t| &t.type_id == id && t.archived))
    });
    let edited = editing.clone();
    let title = match &editing {
        Some(id) => format!("{} {id}", tr("Modifier")),
        None => tr("Nouveau type de c\u{e2}ble").to_string(),
    };
    let save = move |_| {
        let input = f.get_untracked();
        match editing.clone() {
            Some(id) => ctl.on_update.run((id, input)),
            None => ctl.on_create.run(input),
        }
    };
    let inventory = move || f.with(|x| x.stock == "inventory");
    view! {
        <section class="lib-form" data-testid="lib-form" aria-label=title.clone()>
            <h3>{title.clone()}</h3>
            <div class="side-form">
                {field(tr("Nom"), "lib-name", |x| x.name.clone(), |x, v| x.name = v)}
                {field(tr("Cat\u{e9}gorie"), "lib-category", |x| x.category.clone(), |x, v| x.category = v)}
                {field(tr("Connecteur"), "lib-connector", |x| x.connector.clone(), |x, v| x.connector = v)}
                {field(tr("Fabricant"), "lib-manufacturer", |x| x.manufacturer.clone(), |x, v| x.manufacturer = v)}
                {field(tr("R\u{e9}f\u{e9}rence"), "lib-part", |x| x.part_number.clone(), |x, v| x.part_number = v)}
                {field(tr("Description"), "lib-description", |x| x.description.clone(), |x, v| x.description = v)}
                <label class="lib-field">
                    <span class="rd-label">{tr("Longueurs standard")}</span>
                    <select class="field" data-testid="lib-stock" aria-label=tr("Source des longueurs")
                        on:change=move |ev| { let v = event_target_value(&ev); f.update(|x| x.stock = v); }>
                        <option value="own" selected=move || !inventory()>{tr("Propres \u{e0} ce type")}</option>
                        <option value="inventory" selected=inventory>{tr("Famille de l'inventaire (m\u{ea}me nom)")}</option>
                    </select>
                </label>
                <label class="lib-field">
                    <span class="rd-label">{tr("Longueurs (s\u{e9}par\u{e9}es par ;)")}</span>
                    <input class="field mono" type="text" data-testid="lib-lengths" aria-label=tr("Longueurs standard")
                        placeholder="10'; 25'; 50'; 100'" disabled=inventory
                        prop:value=move || f.with(|x| x.lengths.clone())
                        on:input=move |ev| { let v = event_target_value(&ev); f.update(|x| x.lengths = v); } />
                </label>
                <label class="lib-field">
                    <span class="rd-label">{tr("Couleur")}</span>
                    <input class="field" type="color" data-testid="lib-color" aria-label=tr("Couleur")
                        prop:value=move || f.with(|x| x.color.clone())
                        on:input=move |ev| { let v = event_target_value(&ev); f.update(|x| x.color = v); } />
                </label>
                <label class="lib-field">
                    <span class="rd-label">{tr("Quantit\u{e9} par d\u{e9}faut")}</span>
                    <input class="field" type="number" min="1" max="999" data-testid="lib-qty" aria-label=tr("Quantit\u{e9} par d\u{e9}faut")
                        prop:value=move || f.with(|x| x.default_quantity.to_string())
                        on:input=move |ev| { let v = event_target_value(&ev).parse().unwrap_or(0); f.update(|x| x.default_quantity = v); } />
                </label>
                {field(tr("Notes"), "lib-notes", |x| x.notes.clone(), |x, v| x.notes = v)}
            </div>
            {move || inventory().then(|| {
                let name = f.with(|x| x.name.trim().to_lowercase());
                let found = ctl.families.with(|fs| fs.iter().any(|n| n.to_lowercase() == name));
                view! {
                    <p class="muted small" data-testid="lib-family-hint">
                        {tr("Les longueurs viennent de l'inventaire appliqu\u{e9} (famille de m\u{ea}me nom). ")}
                        {if found { tr("Famille trouv\u{e9}e.") } else { tr("Aucune famille de ce nom pour l'instant : le c\u{e2}ble restera NON R\u{c9}SOLU.") }}
                    </p>
                }
            })}
            {move || ctl.error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="lib-error">{e}</p> })}
            <div class="plan-bar">
                <button type="button" class="btn primary" data-testid="lib-save" disabled=move || ctl.busy.get()
                    on:click=save>{icons::check()}{tr("Enregistrer")}</button>
                <button type="button" class="btn" data-testid="lib-cancel"
                    on:click=move |_| { ctl.error.set(None); ctl.form.set(None); }>{tr("Annuler")}</button>
                {edited.map(|id| {
                    let id_a = id.clone();
                    view! {
                        <span class="row-break"></span>
                        <button type="button" class="btn" data-testid="lib-duplicate" disabled=move || ctl.busy.get()
                            on:click=move |_| ctl.on_duplicate.run(id.clone())>{tr("Dupliquer")}</button>
                        <button type="button" class="btn" data-testid="lib-archive" disabled=move || ctl.busy.get()
                            title=if archived { tr("Rendre ce type de nouveau disponible") } else { tr("Masquer pour les nouveaux c\u{e2}bles ; les c\u{e2}bles qui l'utilisent le gardent") }
                            on:click=move |_| { ctl.form.set(None); ctl.on_archive.run((id_a.clone(), !archived)); }>
                            {if archived { tr("Restaurer") } else { tr("Archiver") }}</button>
                    }
                })}
            </div>
        </section>
    }
}

/// The "Câbles" section: the project's cable library.
#[component]
pub fn LibrarySection(
    /// `None`: no project open (the library is saved in a project).
    ctl: Option<LibraryCtl>,
) -> impl IntoView {
    let Some(ctl) = ctl.filter(|c| c.open.get_untracked()) else {
        return view! {
            <div class="page" data-testid="section-library">
                <div class="page-head"><h2>{tr("Biblioth\u{e8}que de c\u{e2}bles")}</h2></div>
                <crate::components::NeedProject text=tr("Ouvrez ou cr\u{e9}ez un projet : la biblioth\u{e8}que est enregistr\u{e9}e dans le projet.") testid="lib-no-project" />
            </div>
        }
        .into_any();
    };
    let search = RwSignal::new(String::new());
    let category = RwSignal::new(String::new());
    let show_archived = RwSignal::new(false);
    let categories = move || {
        let mut c: Vec<String> = ctl.types.with(|ts| {
            ts.iter()
                .map(|t| t.category.clone())
                .filter(|c| !c.is_empty())
                .collect()
        });
        c.sort();
        c.dedup();
        c
    };
    let rows = move || {
        let units = ctl.units.get();
        let q = search.get();
        let cat = category.get();
        let archived = show_archived.get();
        let list: Vec<CableTypeDto> = ctl.types.with(|ts| {
            ts.iter()
                .filter(|t| archived || !t.archived)
                .filter(|t| cat.is_empty() || t.category == cat)
                .filter(|t| matches_search(t, &q))
                .cloned()
                .collect()
        });
        if list.is_empty() {
            return view! {
                <tr><td colspan="9" class="muted" data-testid="lib-empty">
                    {if ctl.types.with(Vec::is_empty) { tr("Aucun type de c\u{e2}ble : cr\u{e9}ez le premier.") } else { tr("Aucun type ne correspond au filtre.") }}
                </td></tr>
            }
            .into_any();
        }
        list.into_iter()
            .map(|t| {
                let lengths = if t.lengths_um.is_empty() {
                    tr("aucune longueur").to_string()
                } else {
                    lengths_text(&t, units)
                };
                let source = if t.stock == "own" { tr("propres") } else { tr("inventaire") };
                let (id_e, id_s) = (t.type_id.clone(), t.type_id.clone());
                let archived = t.archived;
                let maker = [t.manufacturer.as_str(), t.part_number.as_str()]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" \u{b7} ");
                view! {
                    <tr data-testid="lib-row" data-type=t.type_id.clone() class:archived=archived
                        class:sel=move || ctl.form.with(|f| f.as_ref().and_then(Option::as_ref) == Some(&id_s))
                        on:click=move |_| { ctl.error.set(None); ctl.form.set(Some(Some(id_e.clone()))); }>
                        <td><i class="swatch" style:background=t.color.clone() aria-hidden="true"></i>
                            <span class="mono">{t.type_id.clone()}</span></td>
                        <td><button type="button" class="cell-link" data-testid="lib-edit" title=tr("Modifier")>{t.name.clone()}</button>
                            {archived.then(|| view! { <span class="chip mini">{tr("archiv\u{e9}")}</span> })}
                            {(!t.description.is_empty()).then(|| view! { <div class="muted small">{t.description.clone()}</div> })}</td>
                        <td>{t.category.clone()}</td>
                        <td>{t.connector.clone()}</td>
                        <td class="small">{maker}</td>
                        <td class="mono" data-testid="lib-lengths-cell"
                            title=t.catalog_revision.clone().unwrap_or_else(|| tr("aucune longueur : c\u{e2}ble NON R\u{c9}SOLU").into())>
                            {lengths}<span class="muted small src">{source}</span></td>
                        <td class="small" data-testid="lib-slack-cell">{slack_text(&t.name, &ctl.slack.get(), units).unwrap_or_else(|| "\u{2014}".into())}</td>
                        <td class="mono">{t.routes}</td>
                        <td class="mono">{format!("r{}", t.revision)}</td>
                    </tr>
                }
            })
            .collect_view()
            .into_any()
    };
    view! {
        <div class="page flush" data-testid="section-library">
            <div class="page-head"><h2>{tr("Biblioth\u{e8}que de c\u{e2}bles")}</h2></div>
            <div class="split">
            <section class="split-main" aria-label=tr("Biblioth\u{e8}que de c\u{e2}bles")>
            <div class="split-bar lib-filters">
                <input class="field" type="search" data-testid="lib-search" aria-label=tr("Rechercher un type")
                    placeholder=tr("Rechercher (nom, cat\u{e9}gorie, connecteur, r\u{e9}f\u{e9}rence)")
                    prop:value=move || search.get() on:input=move |ev| search.set(event_target_value(&ev)) />
                <select class="field" data-testid="lib-category-filter" aria-label=tr("Cat\u{e9}gorie")
                    on:change=move |ev| category.set(event_target_value(&ev))>
                    <option value="">{tr("Toutes les cat\u{e9}gories")}</option>
                    {move || categories().into_iter().map(|c| view! { <option value=c.clone()>{c.clone()}</option> }).collect_view()}
                </select>
                <label class="check-inline"><input type="checkbox" data-testid="lib-show-archived"
                    prop:checked=move || show_archived.get()
                    on:change=move |ev| show_archived.set(event_target_checked(&ev)) />{tr(" Afficher les archiv\u{e9}s")}</label>
                <button type="button" class="btn primary" data-testid="lib-new" disabled=move || ctl.busy.get()
                    on:click=move |_| { ctl.error.set(None); ctl.form.set(Some(None)); }>{icons::plus()}{tr("Nouveau type")}</button>
            </div>
            {move || (ctl.form.get().is_none()).then(|| ctl.error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> }))}
            <ImportReview ctl=ctl />
            <table class="table lib-table" data-testid="lib-table">
                <thead><tr>
                    <th>"ID"</th><th>{tr("Nom")}</th><th>{tr("Cat\u{e9}gorie")}</th><th>{tr("Connecteur")}</th>
                    <th>{tr("Fabricant \u{b7} r\u{e9}f.")}</th><th>{tr("Longueurs standard")}</th><th title=tr("R\u{e8}gle de mou (R\u{e9}glages), par nom de type")>{tr("Mou")}</th><th>{tr("C\u{e2}bles")}</th><th>{tr("R\u{e9}v.")}</th>
                </tr></thead>
                <tbody>{rows}</tbody>
            </table>
            </section>
            <aside class="split-side">
                {move || match ctl.form.get() {
                    Some(editing) => view! { <TypeForm ctl=ctl editing=editing /> }.into_any(),
                    None => view! { <FilesCard ctl=ctl /> }.into_any(),
                }}
            </aside>
            </div>
        </div>
    }
    .into_any()
}
