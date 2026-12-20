//! Settings card "Conduite": the run of show (cues in order, estimated
//! lengths) with each cue's start and end from a typed start time. Times are
//! computed by `cablepath-timing`; the page only shows them.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{ShowCueDto, ShowDto};
use cablepath_timing::{
    Cue, format_hms, format_length, parse_duration, parse_time_of_day, schedule,
};
use leptos::prelude::*;

#[component]
pub fn ShowCard(ctl: ProjectCtl) -> impl IntoView {
    let start = RwSignal::new("09:00".to_string());
    let name = RwSignal::new(String::new());
    let len = RwSignal::new(String::new());
    let form_error: RwSignal<Option<String>> = RwSignal::new(None);
    let show = move || ctl.show.get();
    let save = move |s: ShowDto| {
        form_error.set(None);
        ctl.on_set_show.run(s);
    };
    let add = move |_| {
        let n = name.get_untracked().trim().to_string();
        let Some(ms) = parse_duration(&len.get_untracked()) else {
            form_error.set(Some(
                tr("Dur\u{e9}e invalide : saisissez 30 (minutes), 12:30 ou 1:02:03.").into(),
            ));
            return;
        };
        if n.is_empty() {
            form_error.set(Some(tr("Nom du top requis.").into()));
            return;
        }
        let mut s = show();
        s.cues.push(ShowCueDto {
            name: n,
            duration_ms: ms,
        });
        name.set(String::new());
        len.set(String::new());
        save(s);
    };
    let rows = move || {
        let s = show();
        let Some(t0) = parse_time_of_day(&start.get()) else {
            return view! { <p class="muted small" data-testid="show-bad-start">{tr("Heure de d\u{e9}but invalide : saisissez HH:MM.")}</p> }.into_any();
        };
        let cues: Vec<Cue> = s
            .cues
            .iter()
            .map(|c| Cue {
                name: c.name.clone(),
                duration_ms: c.duration_ms,
            })
            .collect();
        let slots = schedule(t0, &cues);
        let items = slots
            .into_iter()
            .zip(s.cues)
            .enumerate()
            .map(|(i, (slot, c))| {
                view! {
                    <li class="sf-row show-row" data-testid="show-cue">
                        <span class="mono">{format!("{} \u{2192} {}", format_hms(slot.start_ms), format_hms(slot.end_ms))}</span>
                        <span>{format!("{} \u{b7} {}", c.name, format_length(c.duration_ms))}</span>
                        <button type="button" class="btn" aria-label=format!("{} {}", tr("Supprimer le top"), c.name)
                            disabled=move || ctl.busy.get()
                            on:click=move |_| {
                                let mut s = show();
                                if i < s.cues.len() {
                                    s.cues.remove(i);
                                }
                                save(s);
                            }>{tr("Supprimer")}</button>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="sf-list">{items}</ul> }.into_any()
    };
    view! {
        <section class="card" aria-label=tr("Conduite") data-testid="show-card">
            <h2>{tr("Conduite")}</h2>
            <p class="muted small">{tr("Les tops dans l'ordre, avec une dur\u{e9}e estim\u{e9}e. L'heure de chaque top est calcul\u{e9}e \u{e0} partir de l'heure de d\u{e9}but.")}</p>
            <label>
                <span class="rd-label">{tr("Heure de d\u{e9}but")}</span>
                <input class="field compact mono" type="text" data-testid="show-start" prop:value=move || start.get()
                    on:input=move |ev| start.set(event_target_value(&ev)) />
            </label>
            {rows}
            <div class="rd-row">
                <input class="field compact" type="text" data-testid="show-name" aria-label=tr("Nom du top") placeholder=tr("Nom du top")
                    prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                <input class="field compact mono" type="text" data-testid="show-len" aria-label=tr("Dur\u{e9}e estim\u{e9}e") placeholder=tr("Dur\u{e9}e (30 ou 12:30)")
                    prop:value=move || len.get() on:input=move |ev| len.set(event_target_value(&ev)) />
                <button type="button" class="btn" data-testid="show-add" disabled=move || ctl.busy.get() on:click=add>{tr("Ajouter")}</button>
            </div>
            {move || form_error.get().or_else(|| ctl.show_error.get()).map(|e| view! { <p role="alert" class="blockers" data-testid="show-error">{e}</p> })}
        </section>
    }
}
