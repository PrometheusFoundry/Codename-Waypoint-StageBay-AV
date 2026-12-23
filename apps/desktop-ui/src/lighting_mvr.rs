//! Lighting page: import an MVR scene into the patch (ADR-0013). The file is only read: every
//! fixture row is planned against the live patch (`cablepath_app_dto::mvr::plan`), the operator
//! accepts or skips each one that would change the patch, and "Appliquer" saves the new patch in
//! one step. Rows that are refused say why; nothing is guessed (no GDTF, no channels).

use crate::i18n::tr;
use cablepath_app_dto::CueListDto;
use cablepath_app_dto::mvr::{MvrPreviewDto, Verdict, Why, acceptable, plan};
use leptos::prelude::*;

/// A row's decision: `None` while undecided.
pub type Decisions = Vec<Option<bool>>;

fn verdict_label(v: Verdict) -> &'static str {
    match v {
        Verdict::New => tr("nouveau"),
        Verdict::Same => tr("d\u{e9}j\u{e0} au patch"),
        Verdict::Moved => tr("d\u{e9}plac\u{e9}"),
        Verdict::Refused => tr("refus\u{e9}"),
    }
}

pub fn why_label(w: Why) -> &'static str {
    match w {
        Why::NoAddress => tr("pas d\u{2019}adresse DMX valide"),
        Why::NoChannels => tr("canaux inconnus (GDTF absent de l\u{2019}archive)"),
        Why::NoFit => tr("d\u{e9}passe l\u{2019}univers (512 canaux)"),
        Why::Clash => tr("chevauche un autre projecteur"),
    }
}

/// How many rows still wait for a decision.
pub fn undecided(p: &MvrPreviewDto, list: &CueListDto, d: &Decisions) -> usize {
    plan(list, &p.rows)
        .iter()
        .zip(d.iter())
        .filter(|(pl, dec)| acceptable(pl) && dec.is_none())
        .count()
}

/// The accepted flags `cablepath_app_dto::mvr::apply` takes.
pub fn accepted(list: &CueListDto, p: &MvrPreviewDto, d: &Decisions) -> Vec<bool> {
    plan(list, &p.rows)
        .iter()
        .zip(d.iter())
        .map(|(pl, dec)| acceptable(pl) && *dec == Some(true))
        .collect()
}

#[component]
pub fn MvrReview(
    preview: RwSignal<Option<MvrPreviewDto>>,
    decisions: RwSignal<Decisions>,
    list: RwSignal<CueListDto>,
    error: RwSignal<Option<String>>,
    busy: RwSignal<bool>,
    on_apply: Callback<()>,
    on_discard: Callback<()>,
) -> impl IntoView {
    move || {
        let p = preview.get()?;
        let l = list.get();
        let d = decisions.get();
        let plans = plan(&l, &p.rows);
        let waiting = undecided(&p, &l, &d);
        let take = accepted(&l, &p, &d).iter().filter(|a| **a).count();
        let blocked = waiting > 0 || take == 0;
        let rows = p
            .rows
            .iter()
            .zip(plans.iter())
            .enumerate()
            .map(|(i, (r, pl))| {
                let can = acceptable(pl);
                let dec = d.get(i).copied().flatten();
                let at = match (r.universe, r.slot) {
                    (Some(u), Some(s)) => format!("{u}.{s}"),
                    _ => "\u{2014}".to_string(),
                };
                let set = move |v: bool| {
                    decisions.update(|d| {
                        if let Some(x) = d.get_mut(i) {
                            *x = Some(v);
                        }
                    })
                };
                view! {
                    <tr data-testid="mvr-row" data-verdict=format!("{:?}", pl.verdict).to_lowercase()>
                        <td>{r.name.clone()}<div class="muted small mono">{r.gdtf_mode.clone()}</div></td>
                        <td class="num mono">{at}</td>
                        <td class="num mono">{r.slot_names.len()}</td>
                        <td>
                            {verdict_label(pl.verdict)}
                            {pl.reason.map(|w| view! { <div class="bad-text small">{why_label(w)}</div> })}
                            {r.notes.iter().map(|n| view! { <div class="muted small">{n.clone()}</div> }).collect_view()}
                        </td>
                        <td>
                            {can.then(|| view! {
                                <button type="button" class="btn compact" data-testid="mvr-accept"
                                    aria-pressed=(dec == Some(true)).to_string() disabled=move || busy.get()
                                    on:click=move |_| set(true)>{tr("Accepter")}</button>
                                <button type="button" class="btn compact" data-testid="mvr-skip"
                                    aria-pressed=(dec == Some(false)).to_string() disabled=move || busy.get()
                                    on:click=move |_| set(false)>{tr("Ignorer")}</button>
                            })}
                        </td>
                    </tr>
                }
            })
            .collect_view();
        let all = move |v: bool| {
            let pl = plan(
                &list.get_untracked(),
                &preview.get_untracked().map(|p| p.rows).unwrap_or_default(),
            );
            decisions.update(|d| {
                for (x, p) in d.iter_mut().zip(pl.iter()) {
                    if acceptable(p) {
                        *x = Some(v);
                    }
                }
            });
        };
        Some(view! {
            <div class="lt-mvr" data-testid="mvr-review">
                <h4>{tr("Sc\u{e8}ne MVR en attente")}</h4>
                <p class="muted small">
                    <span class="mono">{p.source_name.clone()}</span>" \u{b7} SHA-256 "
                    <span class="mono" title=p.source_sha256.clone()>{p.source_sha256.chars().take(12).collect::<String>()}</span>
                    {tr(" \u{b7} rien n\u{2019}est \u{e9}crit dans le patch avant \u{ab} Appliquer \u{bb}.")}
                </p>
                <table class="table">
                    <thead><tr><th>{tr("Nom")}</th><th>{tr("Adresse")}</th><th>{tr("Canaux")}</th><th>{tr("Verdict")}</th><th></th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
                {(p.other_items > 0).then(|| view! { <p class="muted small" data-testid="mvr-other">{p.other_items}{tr(" objet(s) qui ne sont pas des projecteurs (non import\u{e9}s)")}</p> })}
                <ul class="list-plain">{p.warnings.iter().map(|w| view! { <li class="muted small">{w.clone()}</li> }).collect_view()}</ul>
                <p class="muted small" data-testid="mvr-waiting">{waiting}{tr(" ligne(s) \u{e0} d\u{e9}cider")}</p>
                {move || error.get().map(|e| view! { <p class="bad-text small" data-testid="mvr-error">{e}</p> })}
                <div class="row">
                    <button type="button" class="btn compact" data-testid="mvr-accept-all" disabled=move || busy.get() on:click=move |_| all(true)>{tr("Tout accepter")}</button>
                    <button type="button" class="btn compact" data-testid="mvr-skip-all" disabled=move || busy.get() on:click=move |_| all(false)>{tr("Tout ignorer")}</button>
                    <button type="button" class="btn primary" data-testid="mvr-apply"
                        disabled=move || busy.get() || blocked
                        on:click=move |_| on_apply.run(())>{tr("Appliquer")}</button>
                    <button type="button" class="btn compact" data-testid="mvr-discard" disabled=move || busy.get() on:click=move |_| on_discard.run(())>{tr("Abandonner")}</button>
                </div>
            </div>
        })
    }
}
