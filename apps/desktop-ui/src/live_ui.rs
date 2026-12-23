//! The live view: the desk (GO, the countdown, the current and the next cue)
//! above the running order. It operates the same cue list and the same engine
//! as the Cues page (`show_run`); every time shown comes from
//! `cablepath_showctl::live`. Without a clock (a plain browser) or without a
//! planned start, the times that depend on it stay empty.

use crate::cue_ui::{SECTION, add_to, is_section, state_label};
use crate::i18n::tr;
use crate::icons;
use crate::project_ui::ProjectCtl;
use crate::show_run::clock;
use cablepath_showctl::live::RowState;
use cablepath_timing::{format_hms, format_length, parse_duration, parse_time_of_day};
use leptos::prelude::*;

/// A countdown: what is left, or how far over with a plus sign.
pub fn countdown(ms: i64) -> String {
    // Up to the next second, so that 0:00 shows when nothing is left.
    let s = if ms > 0 {
        (ms + 999) / 1000
    } else {
        -ms / 1000
    };
    let t = format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
    if ms <= -1000 { format!("+{t}") } else { t }
}

/// Late or early in words. Less than a second is on time.
pub fn drift(ms: i64) -> String {
    let t = format_length(ms.abs());
    match ms {
        i64::MIN..=-1000 => format!("{} {t}", tr("Avance")),
        1000.. => format!("{} {t}", tr("Retard")),
        _ => tr("\u{c0} l'heure").into(),
    }
}

/// A button of the desk. A click with the mouse does not keep the focus:
/// Space must stay GO and not press this button again.
fn desk_button(
    testid: &'static str,
    class: &'static str,
    run: impl Fn() + 'static,
    label: impl IntoView,
) -> impl IntoView {
    view! {
        <button type="button" class=class data-testid=testid
            on:mousedown=|ev| ev.prevent_default() on:click=move |_| run()>{label}</button>
    }
}

/// GO and what it is about to do. The same desk stands on both pages.
#[component]
pub fn Desk(
    ctl: ProjectCtl,
    /// Space is GO on this page, so the button says it.
    #[prop(optional)]
    space: bool,
) -> impl IntoView {
    let run = ctl.runner;
    let live = run.live;
    let off = clock().is_none();
    let cue = move |id: Option<u32>| {
        let id = i64::from(id?);
        ctl.cue_list
            .with(|l| l.cues.iter().find(|c| c.id == id).cloned())
    };
    let current = Memo::new(move |_| live.with(|v| v.current));
    let current_cue = Memo::new(move |_| cue(live.with(|v| v.current.map(|c| c.cue_id))));
    let next_cue = Memo::new(move |_| cue(live.with(|v| v.next_id)));
    let next_ms = Memo::new(move |_| live.with(|v| v.next_ms));
    let late = Memo::new(move |_| live.with(|v| v.drift_ms));
    let paused = Memo::new(move |_| live.with(|v| v.paused));
    let hms = move |ms: i64| format_hms(run.time_of_day(ms));
    let over = move || current.get().is_some_and(|c| c.remaining_ms < 0);
    // Stop asks once: the button becomes the question for a few seconds.
    let sure = RwSignal::new(false);
    let stop = move || {
        if sure.get_untracked() {
            sure.set(false);
            run.stop();
        } else {
            sure.set(true);
            #[cfg(target_arch = "wasm32")]
            set_timeout(
                move || {
                    sure.try_set(false);
                },
                std::time::Duration::from_secs(3),
            );
        }
    };
    let switch = move |testid: &'static str,
                       label: &'static str,
                       title: &'static str,
                       on: RwSignal<bool>,
                       set: Callback<bool>| {
        view! {
            <label class="desk-switch" title=title>
                <input type="checkbox" data-testid=testid prop:checked=move || on.get() disabled=off
                    on:change=move |ev| set.run(event_target_checked(&ev)) />
                <span>{label}</span>
            </label>
        }
    };
    // A server that renamed or moved an element tells the cue to follow it.
    Effect::new(move |_| {
        if let Some((id, out)) = run.server_result.get() {
            let mut l = ctl.cue_list.get_untracked();
            if crate::server_ui::adopt_follow(&mut l, id, &out) {
                ctl.on_set_cue_list.run(l);
            }
        }
    });
    let goto = RwSignal::new(String::new());
    let goto_error: RwSignal<Option<String>> = RwSignal::new(None);
    let do_goto = move || {
        goto_error.set(run.go_to(&goto.get_untracked()).err());
        if goto_error.with_untracked(Option::is_none) {
            goto.set(String::new());
        }
    };
    let macro_cues = move || {
        ctl.cue_list.with(|l| {
            l.cues
                .iter()
                .filter(|c| c.armed && !crate::cue_ui::is_section(c))
                .map(|c| (c.id, c.number.clone(), c.name.clone()))
                .collect::<Vec<_>>()
        })
    };
    let macro_slot = move |n: usize| {
        let label = move || {
            run.macros.with(|m| m[n - 1]).and_then(|id| {
                ctl.cue_list
                    .with(|l| l.cues.iter().find(|c| c.id == id).map(|c| c.number.clone()))
            })
        };
        view! {
            <span class="desk-adjust">
                <button type="button" class="btn" data-testid=format!("macro-{n}") disabled=move || off || label().is_none()
                    title=tr("Macro : d\u{e9}marre sa cue tout de suite, sans toucher \u{e0} la suivante.")
                    on:mousedown=|ev| ev.prevent_default() on:click=move |_| run.fire_macro(n)>
                    {format!("M{n}")}{move || label().map(|l| format!(" \u{b7} {l}"))}</button>
                <select class="cell-select" data-testid=format!("macro-{n}-cue") aria-label=format!("{} M{n}", tr("Cue de la macro")) disabled=off
                    on:change=move |ev| run.set_macro(n, event_target_value(&ev).parse::<i64>().ok())>
                    <option value="" selected=move || run.macros.with(|m| m[n - 1]).is_none()>{"\u{2014}"}</option>
                    {move || macro_cues().into_iter().map(|(id, num, name)| view! {
                        <option value=id.to_string() selected=move || run.macros.with(|m| m[n - 1]) == Some(id)>{format!("{num} {name}")}</option> }).collect_view()}
                </select>
            </span>
        }
    };
    view! {
        <section class="desk" aria-label=tr("Pupitre") data-testid="desk">
            <button type="button" class="desk-go" data-testid="cue-go" disabled=move || off || next_cue.with(Option::is_none)
                on:mousedown=|ev| ev.prevent_default() on:click=move |_| run.go()>
                <span>{tr("GO")}</span>{space.then(|| view! { <kbd>{tr("Espace")}</kbd> })}
            </button>
            <div class="desk-hold">
                <button type="button" class="desk-key" class:on=move || paused.get() data-testid="cue-pause" aria-pressed=move || paused.get().to_string()
                    disabled=move || current.with(Option::is_none)
                    on:mousedown=|ev| ev.prevent_default() on:click=move |_| run.pause()>
                    {move || if paused.get() { tr("Reprendre") } else { tr("Pause") }}</button>
                <button type="button" class="desk-key" class:ask=move || sure.get() data-testid="cue-stop" title=tr("Arr\u{ea}te la cue en cours. Les niveaux de lumi\u{e8}re restent.")
                    disabled=move || current.with(Option::is_none)
                    on:mousedown=|ev| ev.prevent_default() on:click=move |_| stop()>
                    {move || if sure.get() { tr("Confirmer") } else { tr("Arr\u{ea}ter") }}</button>
            </div>
            <div class="desk-time" class:over=over class:paused=move || paused.get()>
                <span class="desk-label">{move || if over() { tr("D\u{e9}passement") } else if paused.get() { tr("En pause") } else { tr("Temps restant") }}</span>
                <span class="desk-count" data-testid="live-countdown">{move || current.get().map_or("--:--:--".into(), |c| countdown(c.remaining_ms))}</span>
                <span class="desk-facts">
                    <span data-testid="live-clock">{move || run.now.get().map(format_hms)}</span>
                    {off.then(|| view! { <span data-testid="live-no-clock">{tr("Horloge disponible dans l'application de bureau seulement.")}</span> })}
                    {move || late.get().map(|d| view! { <span class="desk-drift" class:late={d >= 1000} data-testid="live-drift">{drift(d)}</span> })}
                </span>
            </div>
            <div class="desk-cue" data-testid="live-current">
                <span class="desk-label">{tr("En cours")}</span>
                {move || match current_cue.get() {
                    Some(c) => view! { <strong><span class="desk-num">{c.number}</span>{c.name}</strong> }.into_any(),
                    None => view! { <strong class="muted" data-testid="live-idle">{tr("Aucune cue en cours")}</strong> }.into_any(),
                }}
                <span class="desk-facts">{move || current.get().map(|c| view! { <span>{format!("{} \u{2013} {}", hms(c.start_ms), hms(c.end_ms))}</span> })}</span>
                <span class="desk-bar"><i style:width=move || format!("{}%", current.get().map_or(0.0, |c| f64::from(c.permille) / 10.0))></i></span>
            </div>
            <div class="desk-cue" data-testid="live-next">
                <span class="desk-label">{tr("Suivante")}</span>
                {move || match next_cue.get() {
                    Some(c) => view! { <strong data-testid="cue-standby"><span class="desk-num">{c.number}</span>{c.name}</strong> }.into_any(),
                    None => view! { <strong class="muted">{tr("Fin de la conduite")}</strong> }.into_any(),
                }}
                <span class="desk-facts">{move || {
                    let at = next_ms.get()?;
                    let left = run.time_of_day(at) - run.now.get()?;
                    Some(view! { <span>{hms(at)}</span><span>{format!("{} {}", tr("dans"), countdown(left.max(0)))}</span> })
                }}</span>
            </div>
            <div class="desk-set">
                {switch("live-auto", tr("Encha\u{ee}ner"), tr("\u{c0} la fin d'une note ou d'une attente, la cue suivante part seule."), run.auto_next, Callback::new(move |on| run.set_auto_next(on)))}
                {switch("live-timed", tr("D\u{e9}part \u{e0} l'heure"), tr("La premi\u{e8}re cue part seule \u{e0} l'heure pr\u{e9}vue."), run.timed_start, Callback::new(move |on| run.timed_start.set(on)))}
                {switch("cue-net", tr("Sortie lumi\u{e8}re"), tr("Envoyer sur le r\u{e9}seau local (Art-Net / sACN)"), run.net_on, Callback::new(move |on| { run.net_on.set(on); if !on { run.net_error.set(None); } }))}
                {switch("cue-osc", tr("Serveur m\u{e9}dia"), tr("Piloter le serveur m\u{e9}dia (OSC, port 53100)"), run.osc_on, Callback::new(move |on| run.osc_on.set(on)))}
                <span class="desk-adjust" title=tr("Temps de la cue en cours")>
                    {desk_button("live-less", "btn", move || run.adjust(-60_000), "\u{2212}1:00")}
                    {desk_button("live-more", "btn", move || run.adjust(60_000), "+1:00")}
                </span>
            </div>
            <div class="desk-set desk-nav" data-testid="desk-nav">
                <button type="button" class="btn" data-testid="cue-back" disabled=off title=tr("Revient \u{e0} la cue pr\u{e9}c\u{e9}dente sans la rejouer : GO la relance.")
                    on:mousedown=|ev| ev.prevent_default() on:click=move |_| run.back()>{tr("Retour")}</button>
                <span class="desk-adjust">
                    <input class="field mono" type="text" data-testid="goto-number" aria-label=tr("Aller \u{e0} la cue num\u{e9}ro") placeholder=tr("Aller \u{e0} la cue n\u{b0}") disabled=off
                        prop:value=move || goto.get() on:input=move |ev| goto.set(event_target_value(&ev))
                        on:keydown=move |ev| if ev.key() == "Enter" { do_goto() } />
                    {desk_button("goto-go", "btn", do_goto, tr("Aller \u{e0}"))}
                </span>
                {(1..=4).map(macro_slot).collect_view()}
            </div>
            <button type="button" class="desk-panic" data-testid="cue-panic" title=tr("Arr\u{ea}te tout et coupe tous les niveaux de lumi\u{e8}re.")
                on:mousedown=|ev| ev.prevent_default() on:click=move |_| run.panic()>{tr("Panique")}</button>
        </section>
        {move || run.net_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="cue-net-error">{e}</p> })}
        {move || run.refused.get().map(|e| view! { <p role="alert" class="blockers" data-testid="cue-refused">{e}</p> })}
        {move || goto_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="goto-error">{e}</p> })}
        {move || run.server_notes.get().into_iter().map(|n| view! { <p role="alert" class="blockers" data-testid="server-note">{n}</p> }).collect_view()}
        {move || ctl.cue_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="cue-save-error">{e}</p> })}
    }
}

/// Space is GO on the live view, except while typing or while the keyboard
/// focus is on a control, which Space then presses as usual.
#[cfg(target_arch = "wasm32")]
pub(crate) fn space_is_go(ctl: ProjectCtl) {
    use leptos::wasm_bindgen::JsCast;
    // The tab that opened this page may still hold the focus.
    let drop_focus = || {
        if let Some(e) = document()
            .active_element()
            .and_then(|e| e.dyn_into::<leptos::web_sys::HtmlElement>().ok())
        {
            let _ = e.blur();
        }
    };
    drop_focus();
    let key = window_event_listener(leptos::ev::keydown, move |ev| {
        if ev.code() != "Space"
            || ev.default_prevented()
            || ev.ctrl_key()
            || ev.meta_key()
            || ev.alt_key()
            || crate::workspace::typing_in_field(&ev)
        {
            return;
        }
        let on_control = ev
            .target()
            .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
            .is_some_and(|e| {
                e.closest("button, input, [role=menu], [role=dialog]")
                    .ok()
                    .flatten()
                    .is_some()
            });
        if on_control {
            return;
        }
        ev.prevent_default();
        // A key held down is one GO.
        if !ev.repeat() {
            ctl.runner.go();
        }
    });
    // A mouse click leaves no focus behind on a button or a check box.
    let click = window_event_listener(leptos::ev::click, move |ev| {
        let pressed = ev.detail() > 0
            && document()
                .active_element()
                .is_some_and(|e| e.matches("button, input[type=checkbox]").unwrap_or(false));
        if pressed {
            drop_focus();
        }
    });
    on_cleanup(move || {
        key.remove();
        click.remove();
    });
}

#[component]
pub fn LiveSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-live">
                <crate::components::NeedProject text=tr("Ouvrez un projet pour suivre sa conduite en direct.") testid="live-no-project" />
            </div>
        }
        .into_any();
    };
    #[cfg(target_arch = "wasm32")]
    space_is_go(ctl);
    let run = ctl.runner;
    let live = run.live;
    let list = ctl.cue_list;
    let name = RwSignal::new(String::new());
    let len = RwSignal::new(String::new());
    let error: RwSignal<Option<&'static str>> = RwSignal::new(None);
    let start_error = RwSignal::new(false);
    let hms = move |ms: Option<i64>| ms.map(|ms| format_hms(run.time_of_day(ms)));
    let add = move |kind: &'static str| {
        let title = name.get_untracked().trim().to_string();
        if title.is_empty() {
            error.set(Some(tr("Titre requis.")));
            return;
        }
        let typed = len.get_untracked();
        let ms = if kind == SECTION || typed.trim().is_empty() {
            Some(0)
        } else {
            parse_duration(&typed)
        };
        let Some(ms) = ms else {
            error.set(Some(tr(
                "Dur\u{e9}e invalide : saisissez 30 (minutes), 12:30 ou 1:02:03.",
            )));
            return;
        };
        error.set(None);
        let mut l = list.get_untracked();
        let c = add_to(&mut l, kind);
        c.name = title;
        c.duration_ms = ms;
        name.set(String::new());
        len.set(String::new());
        ctl.on_set_cue_list.run(l);
    };
    let set_start = move |ev| {
        let typed = event_target_value(&ev);
        let ms = parse_time_of_day(&typed);
        start_error.set(ms.is_none() && !typed.trim().is_empty());
        if start_error.get_untracked() {
            return;
        }
        let mut l = list.get_untracked();
        if l.start_ms != ms {
            l.start_ms = ms;
            ctl.on_set_cue_list.run(l);
        }
    };
    let rows = move || {
        list.get()
            .cues
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                let row = Memo::new(move |_| live.with(|v| v.rows.get(i).copied().unwrap_or_default()));
                let id = c.id;
                let section = is_section(&c);
                let label = format!("{} {}", tr("Mettre en attente"), c.name);
                view! {
                    <tr class="ro-row" class:ro-title=section data-testid="live-cue" data-state=move || state_key(row.get().state)
                        style:--p=move || format!("{}%", f64::from(row.get().permille) / 10.0)>
                        <td class="num">{(!section).then(|| view! {
                            <button type="button" class="ro-num" data-testid="live-standby" aria-label=label title=tr("Mettre en attente") disabled=!c.armed
                                on:click=move |_| run.stand_by(id)>{c.number.clone()}</button> })}</td>
                        <td>{c.name.clone()}</td>
                        <td class="num">{move || hms(row.get().start_ms)}</td>
                        <td class="num">{move || hms(row.get().end_ms)}</td>
                        <td class="num">{move || Some(row.get().length_ms).filter(|l| *l > 0).map(format_length)}</td>
                        <td class="ro-state">{move || state_label(row.get().state)}</td>
                    </tr>
                }
            })
            .collect_view()
    };
    let total = move || {
        list.with(|l| {
            l.cues
                .iter()
                .filter(|c| c.armed)
                .map(crate::cue_ui::length)
                .sum::<i64>()
        })
    };
    let enter = move |ev: leptos::ev::KeyboardEvent| {
        if ev.key() == "Enter" {
            add("memo");
        }
    };
    view! {
        <div class="page flush live" data-testid="section-live">
            <Desk ctl=ctl space=true />
            <div class="split-main ro-list">
                <table class="table ro-table" data-testid="live-list">
                    <thead><tr>
                        <th class="num">{tr("N\u{b0}")}</th><th>{tr("Titre")}</th><th class="num">{tr("D\u{e9}part")}</th><th class="num">{tr("Fin")}</th>
                        <th class="num">{tr("Dur\u{e9}e")}</th><th>{tr("\u{c9}tat")}</th>
                    </tr></thead>
                    <tbody>{rows}</tbody>
                    <tfoot><tr class="entry">
                        <td></td>
                        <td><input class="field" type="text" data-testid="live-name" aria-label=tr("Titre") placeholder=tr("Titre")
                            prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) on:keydown=enter /></td>
                        <td colspan="2"></td>
                        <td><input class="field" type="text" data-testid="live-len" aria-label=tr("Dur\u{e9}e") placeholder="12:30"
                            prop:value=move || len.get() on:input=move |ev| len.set(event_target_value(&ev)) on:keydown=enter /></td>
                        <td class="ro-add">
                            <button type="button" class="btn" data-testid="live-add" disabled=move || ctl.busy.get() on:click=move |_| add("memo")>{tr("Ajouter")}</button>
                            <button type="button" class="btn" data-testid="live-add-section" disabled=move || ctl.busy.get() on:click=move |_| add(SECTION)>{icons::plus()}{tr("Section")}</button>
                        </td>
                    </tr></tfoot>
                </table>
                {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="live-error">{e}</p> })}
            </div>
            <footer class="ro-foot">
                <label>{tr("D\u{e9}part pr\u{e9}vu")}
                    <input class="field" type="text" data-testid="live-start" placeholder="HH:MM"
                        prop:value=move || list.with(|l| l.start_ms.map(time_field)).unwrap_or_default() on:change=set_start /></label>
                {move || start_error.get().then(|| view! { <span role="alert" class="bad-text" data-testid="live-bad-start">{tr("Heure invalide : saisissez HH:MM.")}</span> })}
                <span>{tr("Dur\u{e9}e totale")}" "<b data-testid="live-total">{move || format_length(total())}</b></span>
                <span>{tr("Fin estim\u{e9}e")}" "<b data-testid="live-end">{move || hms(live.with(|v| v.end_ms)).unwrap_or_else(|| "\u{2013}".into())}</b></span>
                <span class="spacer"></span>
                <button type="button" class="btn" data-testid="live-rewind" disabled=move || live.with(|v| v.current.is_some()) on:click=move |_| run.rewind()>{tr("Revenir au d\u{e9}but")}</button>
            </footer>
        </div>
    }
    .into_any()
}

/// A stored start time as it is typed: seconds only when there are some.
pub fn time_field(ms: i64) -> String {
    let t = format_hms(ms);
    t.strip_suffix(":00").map(String::from).unwrap_or(t)
}

/// The state as the style sheet and the tests name it.
pub fn state_key(s: RowState) -> &'static str {
    match s {
        RowState::Todo => "todo",
        RowState::Next => "standby",
        RowState::Running => "running",
        RowState::Over => "over",
        RowState::Done => "done",
        RowState::Skipped => "skipped",
        RowState::Section => "section",
    }
}
