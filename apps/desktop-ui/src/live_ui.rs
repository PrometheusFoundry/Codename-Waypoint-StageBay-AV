//! Live Mode: a full-attention workspace for the show. A big clock, the cue
//! running now with its countdown, and the next cue. Times come from
//! `cablepath-timing` (`schedule`, `running`); this page only shows them. The
//! clock reads the computer's local time in the desktop app only: in a plain
//! browser build no clock is read and the page says so instead of guessing.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_timing::{Cue, Slot, format_hms, parse_time_of_day, running, schedule};
use leptos::prelude::*;

/// What Live Mode shows at one instant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveState {
    /// Index of the running cue and the ms left in it.
    pub current: Option<(usize, i64)>,
    /// The next cue that has not started (markers included).
    pub next: Option<usize>,
    /// Ms until `next` starts.
    pub until_next: Option<i64>,
}

/// Which cue runs, and which comes next, at `now_ms` (ms since midnight).
pub fn live_state(slots: &[Slot], now_ms: i64) -> LiveState {
    let current = running(slots, now_ms).and_then(|(s, left)| {
        slots
            .iter()
            .position(|x| std::ptr::eq(x, s))
            .map(|i| (i, left))
    });
    let next = slots.iter().position(|s| s.start_ms > now_ms);
    LiveState {
        current,
        next,
        until_next: next.map(|i| slots[i].start_ms - now_ms),
    }
}

/// Local time of day in ms since midnight (desktop app only).
pub fn now_ms() -> Option<i64> {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let d = js_sys::Date::new_0();
        Some(
            ((i64::from(d.get_hours()) * 60 + i64::from(d.get_minutes())) * 60
                + i64::from(d.get_seconds()))
                * 1000,
        )
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    {
        None
    }
}

#[component]
pub fn LiveSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let now: RwSignal<Option<i64>> = RwSignal::new(now_ms());
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let h = set_interval_with_handle(
            move || now.set(now_ms()),
            std::time::Duration::from_millis(250),
        );
        on_cleanup(move || {
            if let Ok(h) = h {
                h.clear();
            }
        });
    }
    let body = move || {
        let Some(ctl) = ctl else {
            return view! { <crate::components::NeedProject text=tr("Ouvrez un projet pour suivre sa conduite en direct.") testid="live-no-project" /> }.into_any();
        };
        let Some(t0) = parse_time_of_day(&ctl.show_start.get()) else {
            return view! { <p class="muted" data-testid="live-bad-start">{tr("Heure de d\u{e9}but invalide : corrigez-la dans R\u{e9}glages, Conduite.")}</p> }.into_any();
        };
        let show = ctl.show.get();
        if show.cues.is_empty() {
            return view! { <p class="muted" data-testid="live-no-cues">{tr("Aucun top dans la conduite : ajoutez-en dans R\u{e9}glages, Conduite.")}</p> }.into_any();
        }
        let cues: Vec<Cue> = show
            .cues
            .iter()
            .map(|c| Cue {
                name: c.name.clone(),
                duration_ms: c.duration_ms,
            })
            .collect();
        let slots = schedule(t0, &cues);
        let Some(n) = now.get() else {
            return view! { <p class="muted" data-testid="live-no-clock">{tr("Horloge disponible dans l'application de bureau seulement.")}</p> }.into_any();
        };
        let st = live_state(&slots, n);
        let current = match st.current {
            Some((i, left)) => view! {
                <div class="live-current" data-testid="live-current">
                    <span class="eyebrow">{tr("En cours")}</span>
                    <strong class="live-name">{slots[i].name.clone()}</strong>
                    <span class="live-count mono" data-testid="live-countdown">{format_hms(left)}</span>
                </div>
            }
            .into_any(),
            None => view! {
                <div class="live-current idle" data-testid="live-idle">
                    <span class="eyebrow">{tr("En cours")}</span>
                    <strong class="live-name">{tr("Aucun top en cours")}</strong>
                </div>
            }
            .into_any(),
        };
        let next = st.next.map(|i| {
            view! {
                <div class="live-next" data-testid="live-next">
                    <span class="eyebrow">{tr("Suivant")}</span>
                    <strong>{slots[i].name.clone()}</strong>
                    <span class="mono">{format!("{} \u{b7} -{}", format_hms(slots[i].start_ms), format_hms(st.until_next.unwrap_or(0)))}</span>
                </div>
            }
        });
        let list = slots
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let state = match st.current {
                    Some((c, _)) if c == i => "now",
                    _ if s.end_ms <= n => "done",
                    _ => "todo",
                };
                view! {
                    <li class=format!("live-row {state}") data-testid="live-cue" data-state=state>
                        <span class="mono">{format_hms(s.start_ms)}</span>
                        <span>{s.name.clone()}</span>
                    </li>
                }
            })
            .collect_view();
        view! {
            <div class="live-clock mono" data-testid="live-clock">{format_hms(n)}</div>
            {current}
            {next}
            <ul class="live-list">{list}</ul>
        }
        .into_any()
    };
    view! {
        <div class="page live" data-testid="section-live">
            <div class="page-head"><h2>{tr("En direct")}</h2></div>
            {body}
        </div>
    }
}
