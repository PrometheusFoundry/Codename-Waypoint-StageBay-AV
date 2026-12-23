//! The running show: one cue engine and one lighting state for the whole
//! window. It belongs to the window and not to a page, so a show keeps running
//! while another page is open. The Cues page edits the list and the live view
//! operates it, both on this same runner.

use crate::cue_ui::{apply_fired, dashboard_rows, engine_cues, patch};
use cablepath_app_dto::CueListDto;
use cablepath_showctl::live::{LiveView, nearest, view};
use cablepath_showctl::{Engine, Fired, Fixture, Lights};
use leptos::prelude::*;

/// The computer's clock: the running count in ms, and the local time of day.
/// Read in the desktop app only; elsewhere there is no show to time.
pub fn clock() -> Option<(i64, i64)> {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let d = js_sys::Date::new_0();
        let day = ((i64::from(d.get_hours()) * 60 + i64::from(d.get_minutes())) * 60
            + i64::from(d.get_seconds()))
            * 1000
            + i64::from(d.get_milliseconds());
        Some((d.get_time() as i64, day))
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    {
        None
    }
}

/// One universe on the levels panel: label, slot values, fading.
pub type Universe = (String, Vec<u8>, bool);

#[derive(Default)]
struct Show {
    engine: Engine,
    lights: Lights,
    patch: Vec<Fixture>,
    /// Which project the list came from, and the list itself.
    project: String,
    list: CueListDto,
    /// The planned start, held from the first GO so that midnight does not move it.
    planned: Option<i64>,
    last: Option<i64>,
}

impl Show {
    fn started(&self) -> bool {
        !self.engine.played().is_empty()
    }
}

#[derive(Clone, Copy)]
pub struct ShowRunner {
    show: StoredValue<Show>,
    pub live: RwSignal<LiveView>,
    pub levels: RwSignal<Vec<Universe>>,
    /// Local time of day, in ms; `None` without a clock.
    pub now: RwSignal<Option<i64>>,
    /// What to take from a time to get its local time of day.
    midnight: RwSignal<i64>,
    /// Outputs to the network are off at every start and for every project.
    pub net_on: RwSignal<bool>,
    pub osc_on: RwSignal<bool>,
    pub auto_next: RwSignal<bool>,
    /// The first cue starts by itself at the planned time.
    pub timed_start: RwSignal<bool>,
    /// What the network refused, and why the last light cue was refused.
    pub net_error: RwSignal<Option<String>>,
    pub refused: RwSignal<Option<String>>,
}

impl Default for ShowRunner {
    fn default() -> Self {
        Self::new()
    }
}

fn put<T: PartialEq + Send + Sync + 'static>(s: RwSignal<T>, v: T) {
    if s.with_untracked(|old| *old != v) {
        s.set(v);
    }
}

impl ShowRunner {
    pub fn new() -> Self {
        Self {
            show: StoredValue::new(Show::default()),
            live: RwSignal::new(LiveView::default()),
            levels: RwSignal::new(Vec::new()),
            now: RwSignal::new(clock().map(|c| c.1)),
            midnight: RwSignal::new(0),
            net_on: RwSignal::new(false),
            osc_on: RwSignal::new(false),
            auto_next: RwSignal::new(false),
            timed_start: RwSignal::new(false),
            net_error: RwSignal::new(None),
            refused: RwSignal::new(None),
        }
    }

    /// Start the clock. Called once, by the window.
    pub fn start(self) {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        set_interval(move || self.step(), std::time::Duration::from_millis(100));
    }

    /// Take the saved list. The same project keeps its show running; another
    /// project starts from nothing, with its outputs off.
    pub fn load(self, project: &str, list: &CueListDto) {
        // A list that cannot be read is reported on the Cues page; the engine
        // keeps the last good one.
        let Ok(cues) = engine_cues(list) else { return };
        let other = self
            .show
            .with_value(|s| s.project != project && (s.list.cues != list.cues || !s.started()));
        if other {
            self.net_on.set(false);
            self.osc_on.set(false);
            self.auto_next.set(false);
            self.timed_start.set(false);
            self.net_error.set(None);
            self.refused.set(None);
        }
        self.show.update_value(|s| {
            if other {
                *s = Show {
                    engine: Engine::new(cues),
                    ..Show::default()
                };
            } else if s.list.cues != list.cues {
                s.engine.replace_cues(cues);
            }
            s.project = project.into();
            s.patch = patch(list);
            s.list = list.clone();
        });
        self.refresh();
    }

    /// The time of day of a moment the live view shows.
    pub fn time_of_day(self, ms: i64) -> i64 {
        ms - self.midnight.get()
    }

    fn refresh(self) {
        // Without a clock the list still shows, with no time in it.
        let (now, day) = clock().unzip();
        put(self.now, day);
        if let (Some(n), Some(d)) = (now, day) {
            put(self.midnight, n - d);
        }
        let (live, levels) = self
            .show
            .try_update_value(|s| {
                if !s.started() {
                    s.planned = match (now, day, s.list.start_ms) {
                        (Some(n), Some(d), Some(t)) => Some(nearest(n, d, t)),
                        _ => None,
                    };
                }
                (
                    view(&s.engine, s.planned, now.unwrap_or(0)),
                    dashboard_rows(&s.lights),
                )
            })
            .unwrap_or_default();
        put(self.live, live);
        put(self.levels, levels);
    }

    fn fired(self, fired: &[Fired]) {
        let mut refused = None;
        self.show.update_value(|s| {
            // What the engine could not do by itself is said the same way.
            refused = s.engine.take_notices().pop();
            for f in fired {
                if let Err(e) = apply_fired(&mut s.lights, f, &s.patch) {
                    refused = Some(e);
                }
            }
        });
        if refused.is_some() {
            self.refused.set(refused);
        }
        if self.osc_on.get_untracked() {
            crate::cue_ui::send_osc(fired, self.net_error);
        }
    }

    /// Everything that is due by now: chained cues, the timed start, fades.
    pub fn step(self) {
        let Some((now, day)) = clock() else { return };
        let timed = self.timed_start.get_untracked();
        let (fired, began) = self
            .show
            .try_update_value(|s| {
                let due = timed
                    && !s.started()
                    && s.planned
                        .is_some_and(|p| s.last.is_some_and(|l| l < p) && p <= now);
                s.last = Some(now);
                s.engine.set_wall(now, day);
                let mut f = s.engine.tick(now);
                if due {
                    f.extend(s.engine.go(now));
                }
                (f, due)
            })
            .unwrap_or_default();
        if began {
            self.timed_start.set(false);
        }
        self.fired(&fired);
        let frames = self
            .show
            .try_update_value(|s| s.lights.tick(now))
            .unwrap_or_default();
        if self.net_on.get_untracked() && !frames.is_empty() {
            crate::cue_ui::send_frames(&frames, self.net_error);
        }
        self.refresh();
    }

    fn act(self, f: impl FnOnce(&mut Engine, i64) -> Vec<Fired>) {
        let Some((now, day)) = clock() else { return };
        let fired = self
            .show
            .try_update_value(|s| {
                s.engine.set_wall(now, day);
                f(&mut s.engine, now)
            })
            .unwrap_or_default();
        self.fired(&fired);
        self.step();
    }

    pub fn go(self) {
        self.refused.set(None);
        self.act(|e, now| e.go(now));
    }

    /// Hold the countdown, or let it go on.
    pub fn pause(self) {
        self.act(|e, now| {
            if e.is_paused() {
                e.resume(now);
            } else {
                e.pause(now);
            }
            Vec::new()
        });
    }

    /// Stop what runs. Lighting levels stay as they are.
    pub fn stop(self) {
        self.act(|e, _| {
            e.panic();
            Vec::new()
        });
    }

    /// Stop everything, pause the servers' timelines and drop every lighting level.
    pub fn panic(self) {
        self.show.update_value(|s| s.lights.clear());
        self.act(|e, now| e.panic_pause(now));
    }

    /// Back to the first cue, nothing played.
    pub fn rewind(self) {
        self.act(|e, now| e.stop_all(now));
    }

    pub fn adjust(self, delta_ms: i64) {
        self.act(|e, now| {
            e.adjust(delta_ms, now);
            Vec::new()
        });
    }

    /// Choose what the next GO starts.
    pub fn stand_by(self, cue_id: i64) {
        self.act(|e, _| {
            if let Ok(id) = u32::try_from(cue_id) {
                e.set_standby(id);
            }
            Vec::new()
        });
    }

    pub fn set_auto_next(self, on: bool) {
        self.auto_next.set(on);
        self.show.update_value(|s| s.engine.set_auto_next(on));
    }
}
