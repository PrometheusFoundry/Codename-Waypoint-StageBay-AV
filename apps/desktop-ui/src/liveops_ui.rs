//! Live Operations overview (ADR-0018, phase 1): the pre-show checks of the one cue list.
//! The rules are `cablepath_liveops::preflight`; this page only shows them. It reads the
//! cue list and changes nothing, so opening it can never fire a cue.

use crate::i18n::tr;
use crate::i18n_msg::tr_msg;
use crate::project_ui::ProjectCtl;
use cablepath_liveops::{CueInput, Level, preflight, tally};
use leptos::prelude::*;

/// The checks of a cue list as the page holds it.
pub fn checks_of(list: &cablepath_app_dto::CueListDto) -> Vec<cablepath_liveops::Check> {
    let cues: Vec<CueInput> = list
        .cues
        .iter()
        .map(|c| CueInput {
            id: c.id,
            number: c.number.clone(),
            name: c.name.clone(),
            kind: c.kind.clone(),
            armed: c.armed,
            payload: c.payload.clone(),
        })
        .collect();
    preflight(&cues)
}

fn level_label(l: Level) -> &'static str {
    match l {
        Level::Error => tr("Erreur"),
        Level::Warning => tr("Avertissement"),
        Level::Info => tr("Info"),
    }
}

fn level_class(l: Level) -> &'static str {
    match l {
        Level::Error => "lo-error",
        Level::Warning => "lo-warning",
        Level::Info => "lo-info",
    }
}

#[component]
pub fn LiveOpsSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-liveops">
                <crate::components::NeedProject testid="liveops-no-project" text=tr("Ouvrez un projet pour pr\u{e9}parer son spectacle.") />
            </div>
        }
        .into_any();
    };
    let checks = Memo::new(move |_| ctl.cue_list.with(checks_of));
    let cues = Memo::new(move |_| ctl.cue_list.with(|l| l.cues.len()));
    view! {
        <div class="page" data-testid="section-liveops">
            <div class="pane-head"><h2>{tr("V\u{e9}rifications avant le spectacle")}</h2></div>
            <p data-testid="liveops-summary">
                {move || {
                    let (e, w) = tally(&checks.get());
                    format!("{} {} \u{b7} {e} {} \u{b7} {w} {}", cues.get(), tr("cue(s)"), tr("erreur(s)"), tr("avertissement(s)"))
                }}
            </p>
            {move || {
                let list = checks.get();
                if list.is_empty() {
                    view! { <p data-testid="liveops-ok">{tr("Tout est en ordre.")}</p> }.into_any()
                } else {
                    view! {
                        <ul class="lo-checks" data-testid="liveops-checks">
                            {list.into_iter().map(|c| view! {
                                <li class=level_class(c.level) data-code=c.code>
                                    <strong>{level_label(c.level)}</strong>" "{tr_msg(&c.text)}
                                </li>
                            }).collect_view()}
                        </ul>
                    }.into_any()
                }
            }}
            <crate::graphics_ui::StillsPanel ctl=ctl />
        </div>
    }
    .into_any()
}
