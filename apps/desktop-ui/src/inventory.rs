//! Stock inventory in the screen: the "Inventaire des câbles" review in the
//! settings and the handles the route details use to set a cable type. The
//! UI shows what the core returned (families, lengths in micrometres through
//! `format_length`, display counts); it adds and estimates nothing. "Possédé"
//! is a display count and never feeds a length.

use crate::format::{UnitMode, format_length};
use crate::i18n::tr;
use cablepath_app_dto::{
    FamilyChangeDto, InventoryFamilyDto, InventoryPreviewDto, InventoryStatusDto,
};
use leptos::prelude::*;

/// Everything the inventory screens need, as copyable handles. Created once
/// by the entry component (outside the reactive body) so typed text and the
/// review survive screen rebuilds.
#[derive(Clone, Copy)]
pub struct InventoryCtl {
    /// The applied inventory (held in memory only).
    pub status: RwSignal<Option<InventoryStatusDto>>,
    /// The staged import under review (nothing applied yet).
    pub preview: RwSignal<Option<InventoryPreviewDto>>,
    pub error: RwSignal<Option<String>>,
    pub busy: RwSignal<bool>,
    /// Path field (desktop build).
    pub path: RwSignal<String>,
    /// Desktop build: preview the CSV at this path.
    pub on_preview: Option<Callback<String>>,
    /// Browser demo: load the embedded SYNTHETIC inventory.
    pub on_demo: Option<Callback<()>>,
    pub on_apply: Callback<()>,
    pub on_cancel: Callback<()>,
    /// (route id, family or none) from the route details.
    pub on_set_type: Callback<(String, Option<String>)>,
    /// The project's cable library (spec §8): its active types are offered
    /// first in the route's "Type de câble" select.
    pub library: RwSignal<Vec<cablepath_app_dto::CableTypeDto>>,
}

/// Cable type names a route can take, as the route's select offers them:
/// the active library types, then the inventory families no library type
/// shadows (same name, any case).
pub fn type_choices(
    library: &[cablepath_app_dto::CableTypeDto],
    families: &[String],
) -> Vec<String> {
    let mut out: Vec<String> = library
        .iter()
        .filter(|t| !t.archived)
        .map(|t| t.name.clone())
        .collect();
    out.extend(
        families
            .iter()
            .filter(|f| !library.iter().any(|t| t.name.eq_ignore_ascii_case(f)))
            .cloned(),
    );
    out
}

impl InventoryCtl {
    /// [`type_choices`] from this control's library and applied inventory.
    pub fn choices(&self) -> Vec<String> {
        let families: Vec<String> = self
            .status
            .with_untracked(|s| {
                s.as_ref()
                    .map(|s| s.families.iter().map(|f| f.name.clone()).collect())
            })
            .unwrap_or_default();
        self.library.with_untracked(|l| type_choices(l, &families))
    }
}

/// "Inventaire INV-… · N familles · en mémoire".
pub fn applied_label(s: &InventoryStatusDto, saved: bool) -> String {
    let n = s.family_count;
    let word = if n == 1 {
        tr("famille")
    } else {
        tr("familles")
    };
    let place = if saved {
        tr("enregistr\u{e9} dans le projet")
    } else {
        tr("en m\u{e9}moire")
    };
    format!(
        "{} {} \u{b7} {n} {word} \u{b7} {place}",
        tr("Inventaire"),
        s.revision
    )
}

fn length_chips(f: &InventoryFamilyDto, units: UnitMode) -> impl IntoView + use<> {
    let kept = f
        .lengths
        .iter()
        .map(|l| {
            let text = format_length(l.length_um, units);
            let owned = l.owned;
            let n = l.product_ids.len();
            let title = format!("{} : {owned} \u{b7} {n} {}", tr("poss\u{e9}d\u{e9}"), tr("produit(s)"));
            if l.added {
                view! { <span class="chip ok mini inv-len" data-diff="added" title=title>{format!("+ {text}")}</span> }.into_any()
            } else {
                view! { <span class="inv-len mono" title=title>{text}</span> }.into_any()
            }
        })
        .collect_view();
    let dropped = f
        .removed_lengths_um
        .iter()
        .map(|um| {
            view! { <span class="chip bad mini inv-len" data-diff="removed">{format!("\u{2212} {}", format_length(*um, units))}</span> }
        })
        .collect_view();
    view! { {kept}{dropped} }
}

fn change_chip(f: &InventoryFamilyDto) -> AnyView {
    match f.change {
        FamilyChangeDto::New => {
            view! { <span class="chip ok mini" data-diff="new">"nouveau"</span> }.into_any()
        }
        FamilyChangeDto::Changed => {
            let a = f.lengths.iter().filter(|l| l.added).count();
            let r = f.removed_lengths_um.len();
            view! { <span class="muted small" data-diff="changed">{format!("+{a} / \u{2212}{r}")}</span> }.into_any()
        }
        FamilyChangeDto::Unchanged => {
            view! { <span class="muted small">{tr("inchang\u{e9}")}</span> }.into_any()
        }
    }
}

/// The review of a staged import: families with their lengths (ft-in by
/// default), display counts, diff chips against the applied inventory, the
/// products without a length and the ignored count.
#[component]
pub fn InventoryReview(
    preview: InventoryPreviewDto,
    units: Signal<UnitMode>,
    on_apply: Callback<()>,
    on_cancel: Callback<()>,
    #[prop(optional)] busy: Option<Signal<bool>>,
) -> impl IntoView {
    let rows = preview
        .families
        .clone()
        .into_iter()
        .map(|f| {
            let chips = f.clone();
            view! {
                <tr data-family=f.name.clone()>
                    <td>{f.name.clone()}</td>
                    <td class="mono">{f.connector.clone()}</td>
                    <td class="inv-lengths-cell">
                        <span class="inv-lengths">{move || length_chips(&chips, units.get().compact())}</span>
                    </td>
                    <td class="mono num" data-col="owned">{f.owned_total}</td>
                    <td>{change_chip(&f)}</td>
                </tr>
            }
        })
        .collect_view();
    let removed = preview
        .removed_families
        .clone()
        .into_iter()
        .map(|f| {
            let lengths = f.lengths_um.clone();
            view! {
                <tr class="inv-removed" data-family=f.name.clone()>
                    <td>{f.name.clone()}</td>
                    <td class="mono">{f.connector.clone()}</td>
                    <td class="inv-lengths-cell">
                        <span class="inv-lengths">{move || {
                            let u = units.get().compact();
                            lengths.iter().map(|um| view! { <span class="chip bad mini inv-len">{format!("\u{2212} {}", format_length(*um, u))}</span> }).collect_view()
                        }}</span>
                    </td>
                    <td class="mono num">{tr("\u{2014}")}</td>
                    <td><span class="chip bad mini" data-diff="removed-family">{tr("retir\u{e9}")}</span></td>
                </tr>
            }
        })
        .collect_view();
    let no_length = preview.no_length.clone();
    let no_length_block = (!no_length.is_empty()).then(|| {
        let n = no_length.len();
        let items = no_length
            .into_iter()
            .map(|p| {
                view! { <li><span class="mono">{p.product_id}</span>" \u{b7} "{p.name}" \u{b7} "<span class="muted">{p.family}</span></li> }
            })
            .collect_view();
        view! {
            <details class="inv-no-length" data-testid="inv-no-length">
                <summary>{format!("{} ({n}) : {}", tr("Sans longueur"), tr("jamais ajout\u{e9}s \u{e0} un catalogue"))}</summary>
                <ul>{items}</ul>
            </details>
        }
    });
    let unchanged = preview.unchanged.then(|| {
        view! { <p class="chip ok" data-testid="inv-unchanged">{tr("Identique \u{e0} l'inventaire appliqu\u{e9} : aucun changement")}</p> }
    });
    let disabled = move || busy.is_some_and(|b| b.get());
    view! {
        <div class="inv-review" data-testid="inv-review">
            <p class="small">
                <span class="mono" data-testid="inv-revision">{preview.revision.clone()}</span>
                {format!(
                    " \u{b7} {} {} \u{b7} {} {} \u{b7} {} {}",
                    tr("r\u{e8}gles"),
                    preview.rules_version,
                    preview.product_count,
                    tr("produits lus"),
                    preview.families.len(),
                    tr("familles")
                )}
            </p>
            {unchanged}
            <div class="table-page inv-table-wrap">
                <table class="table" data-testid="inv-table">
                    <thead><tr>
                        <th>{tr("Famille")}</th><th>{tr("Connecteur")}</th><th>{tr("Longueurs")}</th>
                        <th class="num" title=tr("Affichage seulement : jamais utilis\u{e9} dans un calcul")>{tr("Poss\u{e9}d\u{e9}")}</th>
                        <th>{tr("Changement")}</th>
                    </tr></thead>
                    <tbody>{rows}{removed}</tbody>
                </table>
            </div>
            {no_length_block}
            <p class="muted small" data-testid="inv-ignored">{format!("{} {}", preview.ignored_count, tr("produit(s) ignor\u{e9}(s) : hors des familles de c\u{e2}bles."))}</p>
            <div class="plan-bar">
                <button type="button" class="btn primary" data-testid="inv-apply" disabled=disabled on:click=move |_| on_apply.run(())>{tr("Appliquer")}</button>
                <button type="button" class="btn" data-testid="inv-cancel" on:click=move |_| on_cancel.run(())>{tr("Annuler")}</button>
            </div>
        </div>
    }
}

/// Settings card "Inventaire des câbles": file path and preview (desktop) or
/// the embedded SYNTHETIC inventory (browser demo), then the review.
#[component]
pub fn InventoryCard(
    ctl: InventoryCtl,
    units: Signal<UnitMode>,
    /// A saved project is open: the applied inventory is stored in it.
    #[prop(default = false)]
    saved: bool,
) -> impl IntoView {
    let source = match (ctl.on_preview, ctl.on_demo) {
        (Some(preview), _) => view! {
            <div class="plan-bar">
                <input class="field inv-path" type="text" data-testid="inv-path"
                    placeholder=tr("Chemin absolu du fichier .csv") aria-label=tr("Chemin du fichier d'inventaire")
                    prop:value=move || ctl.path.get()
                    on:input=move |ev| ctl.path.set(event_target_value(&ev)) />
                <button type="button" class="btn" data-testid="inv-preview"
                    disabled=move || ctl.busy.get() || ctl.path.with(|p| p.trim().is_empty())
                    on:click=move |_| preview.run(ctl.path.get_untracked())>{tr("Pr\u{e9}visualiser")}</button>
            </div>
        }
        .into_any(),
        (None, Some(demo)) => view! {
            <div class="plan-bar">
                <button type="button" class="btn" data-testid="inv-demo" disabled=move || ctl.busy.get()
                    on:click=move |_| demo.run(())>{tr("Inventaire de d\u{e9}mo (synth\u{e9}tique)")}</button>
            </div>
        }
        .into_any(),
        (None, None) => ().into_any(),
    };
    let applied = move || {
        match ctl.status.get() {
        Some(s) => {
            let label = applied_label(&s, saved);
            view! { <span class="chip ok" data-testid="inv-applied">{label}</span> }.into_any()
        }
        None => view! { <span class="chip concept" data-testid="inv-none">{tr("Aucun inventaire appliqu\u{e9}")}</span> }.into_any(),
    }
    };
    let review = move || {
        ctl.preview.get().map(|p| {
            view! { <InventoryReview preview=p units=units on_apply=ctl.on_apply on_cancel=ctl.on_cancel busy=Signal::from(ctl.busy) /> }
        })
    };
    view! {
        <section class="card" aria-label=tr("Inventaire des c\u{e2}bles") data-testid="inventory-card">
            <h3>{tr("Inventaire des c\u{e2}bles")}</h3>
            <p class="muted small">{tr("Le fichier est lu en local, hors ligne ; pr\u{e9}visualiser ne le copie pas. Vous v\u{e9}rifiez les familles et les longueurs (en pieds dans le fichier) avant de les appliquer. Aucune longueur n'est ajout\u{e9}e ni estim\u{e9}e. ")}{if saved { tr("Le fichier appliqu\u{e9} est copi\u{e9} dans le projet : il revient \u{e0} la r\u{e9}ouverture.") } else { tr("L'inventaire appliqu\u{e9} reste en m\u{e9}moire : il n'est pas encore enregistr\u{e9} dans le projet.") }}</p>
            <div class="plan-bar">{applied}</div>
            {source}
            {move || ctl.error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="inv-error">{e}</p> })}
            {review}
        </section>
    }
}
