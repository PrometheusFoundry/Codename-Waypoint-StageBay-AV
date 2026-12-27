//! Live Operations overview (ADR-0018, phase 1): the pre-show checks of the one cue list.
//! The rules are `cablepath_liveops::preflight`; this page only shows them. It reads the
//! cue list and changes nothing, so opening it can never fire a cue.

use crate::i18n::tr;
use crate::i18n_msg::tr_msg;
use crate::project_ui::ProjectCtl;
use cablepath_liveops::{
    CueInput, Level, ScreenRow, media_files, missing_checks, preflight, screen_summary, tally,
};
use leptos::prelude::*;

fn inputs(list: &cablepath_app_dto::CueListDto) -> Vec<CueInput> {
    list.cues
        .iter()
        .map(|c| CueInput {
            id: c.id,
            number: c.number.clone(),
            name: c.name.clone(),
            kind: c.kind.clone(),
            armed: c.armed,
            payload: c.payload.clone(),
        })
        .collect()
}

/// The checks of a cue list as the page holds it.
pub fn checks_of(list: &cablepath_app_dto::CueListDto) -> Vec<cablepath_liveops::Check> {
    preflight(&inputs(list))
}

/// The media files the host should look for: (cue id, path).
pub fn files_to_check(list: &cablepath_app_dto::CueListDto) -> Vec<(i64, String)> {
    media_files(&inputs(list))
}

/// The checks plus the files the host did not find. `found` is (cue id, exists).
pub fn checks_with_files(
    list: &cablepath_app_dto::CueListDto,
    found: &[(i64, bool)],
) -> Vec<cablepath_liveops::Check> {
    let cues = inputs(list);
    let mut all = preflight(&cues);
    all.extend(missing_checks(&cues, found));
    all.sort_by(|a, b| b.level.cmp(&a.level));
    all
}

/// The project's screens: each LED wall (pixels from the analysis), then each custom screen.
/// An absent or unreadable LED project gives an empty list.
pub fn screens_of(led_json: Option<&str>) -> Vec<ScreenRow> {
    use cablepath_ledwall::{LedProject, analyze};
    let Some(p) = led_json.and_then(|j| serde_json::from_str::<LedProject>(j).ok()) else {
        return Vec::new();
    };
    let report = analyze(&p);
    let mut out = Vec::new();
    for (i, w) in p.walls.iter().enumerate() {
        if let Some(r) = report.walls.get(&i) {
            out.push(ScreenRow {
                name: w.name.clone(),
                kind: "led-wall",
                width_px: r.res_w,
                height_px: r.res_h,
            });
        }
    }
    for s in &p.screens {
        out.push(ScreenRow {
            name: s.name.clone(),
            kind: "screen",
            width_px: u64::from(s.px_w),
            height_px: u64::from(s.px_h),
        });
    }
    out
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
    // The answers of the host about the files: (cue id, exists). They go stale when the list
    // changes, so a new list clears them and the operator checks again.
    let found: RwSignal<Vec<(i64, bool)>> = RwSignal::new(Vec::new());
    let busy = RwSignal::new(false);
    let file_err: RwSignal<Option<String>> = RwSignal::new(None);
    Effect::new(move |_| {
        ctl.cue_list.track();
        found.set(Vec::new());
    });
    let checks = Memo::new(move |_| ctl.cue_list.with(|l| checks_with_files(l, &found.get())));
    let on_files = move |_| {
        let want = ctl.cue_list.with_untracked(files_to_check);
        if want.is_empty() {
            return;
        }
        busy.set(true);
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            let paths: Vec<String> = want.iter().map(|(_, p)| p.clone()).collect();
            match crate::api::ws_files_exist(&paths).await {
                Ok(ok) if ok.len() == want.len() => {
                    found.set(want.iter().zip(ok).map(|((id, _), e)| (*id, e)).collect());
                    file_err.set(None);
                }
                Ok(_) => file_err.set(Some("r\u{e9}ponse inattendue".into())),
                Err(e) => file_err.set(Some(e)),
            }
            busy.set(false);
        });
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        {
            let _ = (&want, &file_err);
            busy.set(false);
        }
    };
    let cues = Memo::new(move |_| ctl.cue_list.with(|l| l.cues.len()));
    let screens = Memo::new(move |_| ctl.led_project.with(|j| screens_of(j.as_deref())));
    view! {
        <div class="page" data-testid="section-liveops">
            <div class="pane-head"><h2>{tr("V\u{e9}rifications avant le spectacle")}</h2></div>
            <p data-testid="liveops-summary">
                {move || {
                    let (e, w) = tally(&checks.get());
                    format!("{} {} \u{b7} {e} {} \u{b7} {w} {}", cues.get(), tr("cue(s)"), tr("erreur(s)"), tr("avertissement(s)"))
                }}
            </p>
            <p>
                <button type="button" class="btn" data-testid="liveops-check-files"
                    prop:disabled=move || busy.get() on:click=on_files>
                    {tr("V\u{e9}rifier les fichiers")}
                </button>
                {move || (!found.get().is_empty()).then(|| view! {
                    <span data-testid="liveops-files-done">" "{found.get().len()}" "{tr("fichier(s) v\u{e9}rifi\u{e9}(s)")}</span>
                })}
            </p>
            {move || file_err.get().map(|e| view! { <p role="alert" class="blockers foot" data-testid="liveops-file-error">{e}</p> })}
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
            <div class="pane-head"><h2>{tr("\u{c9}crans du projet")}</h2></div>
            {move || {
                let list = screens.get();
                if list.is_empty() {
                    view! { <p class="muted" data-testid="liveops-no-screens">{tr("Aucun \u{e9}cran ni mur LED dans ce projet.")}</p> }.into_any()
                } else {
                    view! {
                        <ul class="lo-screens" data-testid="liveops-screens">
                            {list.into_iter().map(|r| view! {
                                <li data-kind=r.kind>
                                    <strong>{if r.kind == "led-wall" { tr("Mur LED") } else { tr("\u{c9}cran") }}</strong>
                                    " "{screen_summary(&r)}
                                </li>
                            }).collect_view()}
                        </ul>
                    }.into_any()
                }
            }}
            <crate::slides_ui::SlidesPanel ctl=ctl />
            <crate::slides_ui::RemotePanel ctl=ctl />
            <crate::graphics_ui::StillsPanel ctl=ctl />
        </div>
    }
    .into_any()
}
