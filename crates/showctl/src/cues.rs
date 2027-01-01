//! Cue list and GO engine. Deterministic: the caller passes `now_ms`; the
//! engine returns what to do (`Fired`) and never sends anything itself.

use crate::patch::UniverseSpec;
use crate::servers::{Action, ElementKind, Item};

/// What happens when this cue ends or starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Continue {
    /// Wait for the next GO.
    None,
    /// Start the next cue `post_wait_ms` after this one starts.
    AutoContinue,
    /// Start the next cue when this one ends.
    AutoFollow,
    /// Start the next cue when the server reports that this cue's clip or
    /// timeline ended (I MISS CUE's chain). Without a known length the cue
    /// waits for [`Engine::notify_ended`].
    Link,
}

/// When a countdown cue lets the next cue start, once GO has armed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownTo {
    /// This long after GO.
    After(i64),
    /// The next time the wall clock shows this time of day (ms since midnight).
    At(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum CueKind {
    /// A note. Instant.
    Memo,
    /// Does nothing for `duration_ms`.
    Wait,
    /// Sets lighting channels (plain numbers or fixture names) over `fade_ms`.
    /// The cue lasts for its fade.
    Light {
        spec: UniverseSpec,
        channels: String,
        fade_ms: i64,
    },
    /// An OSC message for the bridge (ADR-0009 slice 5), for example Flashback's `/cue/12/start`.
    Osc { address: String, args: Vec<String> },
    /// Actions on media server elements (Resolume, Smode, Art-Net triggers, OSC
    /// commands). `duration_ms` is the known length of the clip or timeline.
    Server { items: Vec<Item> },
    /// An audio, video or image file for the media player. `duration_ms` is
    /// the known length; a still image without one stays until stopped.
    Media { media: crate::media::MediaCue },
    /// Starts, stops, pauses or resumes another media cue, by number. Instant.
    Control { control: crate::control::ControlCue },
    /// A name and title plate over the picture (ADR-0018 phase 3). `duration_ms`
    /// is how long it stays; 0 = until stopped.
    LowerThird {
        lower_third: crate::graphics::LowerThird,
    },
    /// A PNG with transparency over the picture (ADR-0018 phase 3). `duration_ms`
    /// is how long it stays; 0 = until stopped.
    Still { still: crate::graphics::Still },
    /// One slide picture with its speaker notes (ADR-0018 phase 2). It stays
    /// until the next slide or a stop; `duration_ms` can end it earlier.
    Slide { slide: crate::slides::Slide },
    /// Moves NEXT to the cue with this number and restores the state as if the
    /// cues before it had played. With a follow or continue it also starts it,
    /// which makes a loop.
    GoTo { target: String },
    /// Waits, then starts the next cue. GO arms it.
    Countdown { to: CountdownTo },
    /// Words on the picture. `duration_ms` is how long they stay; 0 = until stopped.
    Text { text: crate::stage::TextCue },
    /// A clock on the picture.
    Timer { timer: crate::stage::TimerCue },
    /// Moves the level or picture of another cue, by number, over its own time.
    Fade { fade: crate::stage::FadeCue },
    /// Starts other cues of this list with one GO.
    Group { group: crate::stage::Group },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    /// Stable id, never reused.
    pub id: u32,
    pub number: String,
    pub name: String,
    pub kind: CueKind,
    /// Length of a Wait or Memo hold in ms (a Light cue lasts its fade).
    pub duration_ms: i64,
    pub pre_wait_ms: i64,
    pub post_wait_ms: i64,
    pub cont: Continue,
    pub armed: bool,
    /// Optional descriptive fields; metadata only.
    pub meta: crate::cue_meta::CueMeta,
}

impl Cue {
    pub fn new(id: u32, name: &str, kind: CueKind) -> Self {
        Self {
            id,
            number: String::new(),
            name: name.into(),
            kind,
            duration_ms: 0,
            pre_wait_ms: 0,
            post_wait_ms: 0,
            cont: Continue::None,
            armed: true,
            meta: Default::default(),
        }
    }

    /// How long the cue runs once it starts.
    pub fn run_ms(&self) -> i64 {
        match &self.kind {
            CueKind::Light { fade_ms, .. } => (*fade_ms).max(0),
            CueKind::Wait | CueKind::Memo => self.duration_ms.max(0),
            CueKind::Osc { .. } | CueKind::GoTo { .. } | CueKind::Control { .. } => 0,
            CueKind::Server { .. } => self.duration_ms.max(0),
            CueKind::LowerThird { .. } | CueKind::Still { .. } | CueKind::Slide { .. } => {
                self.duration_ms.max(0)
            }
            CueKind::Media { media } => {
                if self.duration_ms > 0 {
                    self.duration_ms
                } else {
                    media.bounded_ms()
                }
            }
            CueKind::Countdown {
                to: CountdownTo::After(ms),
            } => (*ms).max(0),
            // A clock countdown gets its length when it starts.
            CueKind::Countdown {
                to: CountdownTo::At(_),
            } => 0,
            CueKind::Text { .. } => self.duration_ms.max(0),
            CueKind::Timer { timer } => {
                if self.duration_ms > 0 {
                    self.duration_ms
                } else {
                    timer.length_ms()
                }
            }
            CueKind::Fade { fade } => fade.duration_ms.max(0),
            // A group lasts as long as its cues.
            CueKind::Group { .. } => 0,
        }
    }
}

/// A cue that started: do this now.
#[derive(Clone, Debug, PartialEq)]
pub struct Fired {
    pub cue_id: u32,
    /// The moment it started, which may be before `now` when ticks are late.
    pub at_ms: i64,
    pub kind: CueKind,
}

/// A running cue, for display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunView {
    pub cue_id: u32,
    /// Time left, 0 when `open`.
    pub remaining_ms: i64,
    /// Runs until the server says it ended (no known length).
    pub open: bool,
}

/// End time of a run with no known length.
const OPEN: i64 = i64::MAX;

/// The segment the show is in: the last note or wait that started, or the last
/// other cue when no note or wait is running.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub cue_id: u32,
    pub start_ms: i64,
    /// Where it ends, with the minutes added or removed and the pauses.
    pub end_ms: i64,
    /// How long it runs, without the pauses.
    pub length_ms: i64,
    /// A note or a wait: it can run over its time.
    pub hold: bool,
}

/// When a cue really started and, once known, ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Played {
    pub cue_id: u32,
    pub start_ms: i64,
    pub end_ms: Option<i64>,
}

struct Run {
    idx: usize,
    end: i64,
    /// Starts the next cue at its end (cleared when GO already did).
    follow: bool,
}

struct Lead {
    idx: usize,
    start: i64,
    end: i64,
}

const DAY_MS: i64 = 86_400_000;

/// Keys of what a cue leaves behind, for restoring state on a jump.
fn is_state(k: ElementKind) -> bool {
    matches!(
        k,
        ElementKind::Clip
            | ElementKind::Column
            | ElementKind::Layer
            | ElementKind::Timeline
            | ElementKind::Scene
            | ElementKind::Parameter
            | ElementKind::State
            | ElementKind::Trigger
    )
}

/// The engine keeps its own time, which stands still during a pause: `offset`
/// is how long the show has been paused in all. Every time that goes in or
/// comes out is the caller's.
#[derive(Default)]
pub struct Engine {
    cues: Vec<Cue>,
    standby: Option<usize>,
    /// (when, cue index) waiting for a pre-wait, auto-continue or auto-follow.
    scheduled: Vec<(i64, usize)>,
    running: Vec<Run>,
    played: Vec<Played>,
    lead: Option<Lead>,
    paused_at: Option<i64>,
    offset: i64,
    auto_next: bool,
    /// Cues the operator started with GO, oldest first, for BACK.
    history: Vec<usize>,
    /// The four emergency macros (cue ids).
    macros: [Option<u32>; 4],
    /// Timelines that were started and not stopped: what PANIC pauses.
    live: Vec<Item>,
    /// (monotonic ms, ms of day) at one moment, to turn clock countdowns into lengths.
    wall: Option<(i64, i64)>,
    notices: Vec<String>,
    /// Groups that are running: (group index, whether it starts what follows).
    groups: Vec<(usize, bool)>,
}

impl Engine {
    pub fn new(cues: Vec<Cue>) -> Self {
        let mut e = Self {
            cues,
            ..Self::default()
        };
        e.standby = e.armed_from(0);
        e
    }

    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    /// The first armed cue at or after `i`.
    fn armed_from(&self, i: usize) -> Option<usize> {
        (i..self.cues.len()).find(|&k| self.cues[k].armed && self.group_of(k).is_none())
    }

    /// The group cue that holds cue `i`, when one does.
    fn group_of(&self, i: usize) -> Option<usize> {
        let id = self.cues[i].id;
        self.cues.iter().position(|c| {
            c.id != id
                && matches!(&c.kind, CueKind::Group { group } if group.children.contains(&id))
        })
    }

    /// The members of group `g` in list order. A group never holds a group.
    fn members(&self, g: usize) -> Vec<usize> {
        let CueKind::Group { group } = &self.cues[g].kind else {
            return Vec::new();
        };
        (0..self.cues.len())
            .filter(|&k| {
                k != g
                    && group.children.contains(&self.cues[k].id)
                    && !matches!(self.cues[k].kind, CueKind::Group { .. })
            })
            .collect()
    }

    fn is_sequence(&self, g: usize) -> bool {
        matches!(&self.cues[g].kind, CueKind::Group { group } if group.mode == crate::stage::GroupMode::Sequence)
    }

    /// Schedule a group member without moving the playhead.
    fn schedule_member(&mut self, idx: usize, at: i64) {
        self.scheduled
            .push((at + self.cues[idx].pre_wait_ms.max(0), idx));
    }

    /// End the groups whose cues have all ended, and start what follows them.
    fn close_groups(&mut self, at: i64) -> bool {
        let done = self.groups.iter().position(|&(g, _)| {
            let m = self.members(g);
            !self.scheduled.iter().any(|s| m.contains(&s.1))
                && !self.running.iter().any(|r| m.contains(&r.idx))
        });
        let Some(k) = done else { return false };
        let (g, follow) = self.groups.remove(k);
        self.ended(g, at);
        self.after(g, follow, at);
        true
    }

    /// Take an edited list without stopping the show: what runs, waits or
    /// stands by is found again by cue id, and a deleted cue drops out.
    pub fn replace_cues(&mut self, cues: Vec<Cue>) {
        let at = |old: &[Cue], i: usize| cues.iter().position(|c| c.id == old[i].id);
        let standby = match self.standby {
            // The cue after a deleted one takes its place.
            Some(s) => (s..self.cues.len()).find_map(|i| at(&self.cues, i)),
            // The list was at its end: only what was added after the last cue is next.
            None => match self.cues.len() {
                0 => Some(0),
                n => at(&self.cues, n - 1).map(|i| i + 1),
            },
        };
        let old = std::mem::take(&mut self.cues);
        self.scheduled = std::mem::take(&mut self.scheduled)
            .into_iter()
            .filter_map(|(t, i)| Some((t, at(&old, i)?)))
            .collect();
        self.running = std::mem::take(&mut self.running)
            .into_iter()
            .filter_map(|r| {
                let idx = at(&old, r.idx)?;
                let cont = cues[idx].cont;
                Some(Run {
                    idx,
                    // A changed setting counts for the cue that is running.
                    follow: if cont == old[r.idx].cont {
                        r.follow
                    } else {
                        matches!(cont, Continue::AutoFollow | Continue::Link)
                    },
                    ..r
                })
            })
            .collect();
        self.lead = self.lead.take().and_then(|l| {
            Some(Lead {
                idx: at(&old, l.idx)?,
                ..l
            })
        });
        self.history = std::mem::take(&mut self.history)
            .into_iter()
            .filter_map(|i| at(&old, i))
            .collect();
        self.groups = std::mem::take(&mut self.groups)
            .into_iter()
            .filter_map(|(i, f)| Some((at(&old, i)?, f)))
            .collect();
        self.played
            .retain(|p| cues.iter().any(|c| c.id == p.cue_id));
        self.cues = cues;
        self.standby = standby.and_then(|i| self.armed_from(i));
    }

    pub fn standby_id(&self) -> Option<u32> {
        self.standby.map(|i| self.cues[i].id)
    }

    /// Choose the cue the next GO starts. A disarmed cue is refused.
    pub fn set_standby(&mut self, cue_id: u32) -> bool {
        match self.cues.iter().position(|c| c.id == cue_id && c.armed) {
            Some(i) => {
                self.standby = Some(i);
                true
            }
            None => false,
        }
    }

    pub fn has_played(&self, cue_id: u32) -> bool {
        self.played.iter().any(|p| p.cue_id == cue_id)
    }

    /// The cues that started, oldest first.
    pub fn played(&self) -> &[Played] {
        &self.played
    }

    /// Start the standby cue by itself when a note or a wait reaches its end.
    /// Lights and messages never chain this way: they have their own setting.
    pub fn set_auto_next(&mut self, on: bool) {
        self.auto_next = on;
    }

    pub fn auto_next(&self) -> bool {
        self.auto_next
    }

    fn inner(&self, now_ms: i64) -> i64 {
        self.paused_at.unwrap_or(now_ms - self.offset)
    }

    pub fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    /// Hold the countdown and everything that would start by itself. Returns
    /// whether there was something to hold.
    pub fn pause(&mut self, now_ms: i64) -> bool {
        if self.paused_at.is_some() || (self.is_idle() && self.lead.is_none()) {
            return false;
        }
        self.paused_at = Some(now_ms - self.offset);
        true
    }

    pub fn resume(&mut self, now_ms: i64) {
        if let Some(p) = self.paused_at.take() {
            self.offset = now_ms - p;
        }
    }

    /// GO: fire the standby cue (after its pre-wait) and move standby on.
    /// Disarmed cues are skipped. A note or a wait takes over from the one that
    /// was running; other cues leave it running. A pause ends. Returns what
    /// starts right now.
    pub fn go(&mut self, now_ms: i64) -> Vec<Fired> {
        let Some(i) = self.standby else {
            return Vec::new();
        };
        // What was due before this GO starts first.
        let mut out = self.tick(now_ms);
        // That may have taken the standby cue itself: do not start two.
        if self.standby != Some(i) {
            return out;
        }
        self.resume(now_ms);
        let now = self.inner(now_ms);
        // A cue that would have started this one at its end no longer does.
        for k in 0..self.running.len() {
            if self.armed_from(self.running[k].idx + 1) == Some(i) {
                self.running[k].follow = false;
            }
        }
        if self.is_hold(i) {
            let (over, keep): (Vec<Run>, Vec<Run>) = std::mem::take(&mut self.running)
                .into_iter()
                .partition(|r| self.is_note(r.idx));
            self.running = keep;
            for r in over {
                self.ended(r.idx, now);
            }
        }
        self.history.push(i);
        self.schedule(i, now);
        out.extend(self.tick(now_ms));
        out
    }

    /// Tell the engine what the wall clock shows now (ms since midnight), so
    /// that clock countdowns know their length. Never guessed: without it, a
    /// clock countdown does not start its follow-on and says so in a notice.
    pub fn set_wall(&mut self, now_ms: i64, day_ms: i64) {
        self.wall = Some((now_ms, day_ms.rem_euclid(DAY_MS)));
    }

    /// Messages for the operator, oldest first, emptied by the call.
    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    /// The cue with this number (as typed in the list).
    pub fn find_number(&self, number: &str) -> Option<u32> {
        let n = number.trim();
        if n.is_empty() {
            return None;
        }
        self.cues
            .iter()
            .find(|c| c.number.trim().eq_ignore_ascii_case(n))
            .map(|c| c.id)
    }

    /// Jump: make this cue NEXT and restore the state as if the cues before it
    /// had played. Returns what to send to restore it. Nothing starts.
    pub fn jump(&mut self, cue_id: u32, now_ms: i64) -> Vec<Fired> {
        let Some(i) = self.cues.iter().position(|c| c.id == cue_id) else {
            return Vec::new();
        };
        self.panic();
        self.standby = self.armed_from(i);
        let mut out = Vec::new();
        self.restore_before(i, now_ms, &mut out);
        out
    }

    /// BACK: the cue played last becomes NEXT again, and the state before it
    /// is restored. Does nothing when no cue was started with GO.
    ///
    /// ASSUMPTION (not checked against I MISS CUE, which cannot be run here):
    /// BACK does not replay the cue; GO does.
    pub fn back(&mut self, now_ms: i64) -> Vec<Fired> {
        let Some(i) = self.history.pop() else {
            return Vec::new();
        };
        self.panic();
        self.standby = self.armed_from(i);
        self.played.retain(|p| {
            self.cues
                .iter()
                .position(|c| c.id == p.cue_id)
                .is_some_and(|k| k < i)
        });
        let mut out = Vec::new();
        self.restore_before(i, now_ms, &mut out);
        out
    }

    /// Emergency macro `n` (1 to 4): start its cue now, ignoring pre-wait, and
    /// leave NEXT where it is.
    pub fn fire_macro(&mut self, n: usize, now_ms: i64) -> Vec<Fired> {
        let Some(id) = n
            .checked_sub(1)
            .and_then(|k| self.macros.get(k))
            .copied()
            .flatten()
        else {
            return Vec::new();
        };
        self.fire_cue(id, now_ms)
    }

    /// A hotkey or a clock trigger of cue `id`: start it now like a macro,
    /// unless it is not armed. An unknown id starts nothing.
    pub fn trigger_cue(&mut self, id: u32, now_ms: i64) -> Vec<Fired> {
        if self.cues.iter().any(|c| c.id == id && !c.armed) {
            return Vec::new();
        }
        self.fire_cue(id, now_ms)
    }

    fn fire_cue(&mut self, id: u32, now_ms: i64) -> Vec<Fired> {
        let Some(i) = self.cues.iter().position(|c| c.id == id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        // The show stays where it is: the macro is not its current cue.
        let lead = self.lead.take();
        self.start(i, self.inner(now_ms), &mut out);
        self.lead = lead;
        out.extend(self.tick(now_ms));
        out
    }

    /// Put a cue on macro `n` (1 to 4), or take it off with `None`.
    pub fn set_macro(&mut self, n: usize, cue_id: Option<u32>) -> bool {
        match n.checked_sub(1).and_then(|k| self.macros.get_mut(k)) {
            Some(slot) => {
                *slot = cue_id;
                true
            }
            None => false,
        }
    }

    pub fn macro_id(&self, n: usize) -> Option<u32> {
        n.checked_sub(1)
            .and_then(|k| self.macros.get(k))
            .copied()
            .flatten()
    }

    /// The server says the clip or timeline of this cue ended: a linked cue
    /// starts what follows.
    pub fn notify_ended(&mut self, cue_id: u32, now_ms: i64) -> Vec<Fired> {
        if let Some(k) = self
            .running
            .iter()
            .position(|r| self.cues[r.idx].id == cue_id)
        {
            self.running[k].end = self.inner(now_ms);
        }
        self.tick(now_ms)
    }

    /// Linked cues running with no known length: they cannot start what
    /// follows until [`Engine::notify_ended`].
    pub fn link_waiting(&self) -> Vec<u32> {
        self.running
            .iter()
            .filter(|r| r.end == OPEN)
            .map(|r| self.cues[r.idx].id)
            .collect()
    }

    /// PANIC: pause the live timelines and stop automatic follow-ons. Clips
    /// that are on stay on. GO continues the list.
    pub fn panic_pause(&mut self, now_ms: i64) -> Vec<Fired> {
        self.panic();
        self.live_to_fired(Action::Pause, now_ms)
    }

    /// STOP ALL: stop the timelines and go back before the first cue. Clips,
    /// Resolume and DMX do not change.
    pub fn stop_all(&mut self, now_ms: i64) -> Vec<Fired> {
        self.panic();
        let out = self.live_to_fired(Action::Reset, now_ms);
        self.live.clear();
        self.played.clear();
        self.history.clear();
        self.standby = self.armed_from(0);
        out
    }

    /// A cue that has a length to count down on the live view, and that can
    /// run over it: notes, waits, countdowns and clips of a known length.
    fn is_hold(&self, i: usize) -> bool {
        match self.cues[i].kind {
            CueKind::Memo | CueKind::Wait | CueKind::Server { .. } | CueKind::Media { .. } => {
                self.cues[i].run_ms() > 0
            }
            CueKind::Countdown { .. } => true,
            _ => false,
        }
    }

    /// The operator's own time: it is over when GO starts the next one, and
    /// minutes can be added to it. A clip has the length it has.
    fn is_note(&self, i: usize) -> bool {
        matches!(
            self.cues[i].kind,
            CueKind::Memo | CueKind::Wait | CueKind::Countdown { .. }
        ) && self.is_hold(i)
    }

    /// Give the current segment more or less time. It never ends before now;
    /// a segment that ran over gets the extra time from now on.
    pub fn adjust(&mut self, delta_ms: i64, now_ms: i64) {
        let now = self.inner(now_ms);
        let note = self.lead.as_ref().is_some_and(|l| self.is_note(l.idx));
        let Some(l) = &mut self.lead else { return };
        let idx = l.idx;
        if !note {
            return;
        }
        l.end = (l.end.max(now) + delta_ms).max(now);
        let end = l.end;
        match self.running.iter_mut().find(|r| r.idx == idx) {
            Some(r) => r.end = end,
            None if end > now => {
                self.running.push(Run {
                    idx,
                    end,
                    follow: false,
                });
                if let Some(p) = self
                    .played
                    .iter_mut()
                    .find(|p| p.cue_id == self.cues[idx].id)
                {
                    p.end_ms = None;
                }
            }
            None => {}
        }
    }

    fn live_to_fired(&mut self, action: Action, now_ms: i64) -> Vec<Fired> {
        if self.live.is_empty() {
            return Vec::new();
        }
        let items: Vec<Item> = self
            .live
            .iter()
            .map(|i| Item {
                action: action.clone(),
                ..i.clone()
            })
            .collect();
        if action == Action::Pause {
            self.live.clear();
        }
        vec![Fired {
            cue_id: 0,
            at_ms: now_ms,
            kind: CueKind::Server { items },
        }]
    }

    /// What it takes to be in the state left by cues `0..idx`: the last action
    /// on each element, and the lights as they ended.
    fn restore_before(&mut self, idx: usize, now_ms: i64, out: &mut Vec<Fired>) {
        let mut items: Vec<Item> = Vec::new();
        let mut lights: Vec<(UniverseSpec, Vec<String>)> = Vec::new();
        for c in self.cues[..idx].iter().filter(|c| c.armed) {
            match &c.kind {
                CueKind::Server { items: its } => {
                    for it in its.iter().filter(|it| is_state(it.element.kind)) {
                        items.retain(|o| {
                            !(o.server == it.server
                                && o.element.kind == it.element.kind
                                && o.element.uuid == it.element.uuid)
                        });
                        items.push(it.clone());
                    }
                }
                CueKind::Light { spec, channels, .. } => {
                    match lights.iter_mut().find(|(sp, _)| sp == spec) {
                        Some((_, v)) => v.push(channels.clone()),
                        None => lights.push((spec.clone(), vec![channels.clone()])),
                    }
                }
                _ => {}
            }
        }
        let id = self.cues.get(idx).map_or(0, |c| c.id);
        for (spec, v) in lights {
            out.push(Fired {
                cue_id: id,
                at_ms: now_ms,
                kind: CueKind::Light {
                    spec,
                    channels: v.join(" "),
                    fade_ms: 0,
                },
            });
        }
        if !items.is_empty() {
            self.live.clear();
            self.live.extend(
                items
                    .iter()
                    .filter(|i| i.element.kind == ElementKind::Timeline && i.action == Action::On)
                    .cloned(),
            );
            out.push(Fired {
                cue_id: id,
                at_ms: now_ms,
                kind: CueKind::Server { items },
            });
        }
    }

    fn track_live(&mut self, kind: &CueKind) {
        let CueKind::Server { items } = kind else {
            return;
        };
        for it in items
            .iter()
            .filter(|i| i.element.kind == ElementKind::Timeline)
        {
            self.live
                .retain(|l| !(l.server == it.server && l.element.uuid == it.element.uuid));
            if it.action == Action::On {
                self.live.push(it.clone());
            }
        }
    }

    /// Ms of day shown by the wall clock at `now_ms`, when it was set.
    fn wall_at(&self, now_ms: i64) -> Option<i64> {
        self.wall
            .map(|(t0, d0)| (d0 + (now_ms - t0)).rem_euclid(DAY_MS))
    }

    /// Stop everything that runs or waits. Lighting levels stay (like a desk);
    /// the caller decides about fades in progress. The next GO goes on from
    /// the standby cue.
    pub fn panic(&mut self) {
        self.scheduled.clear();
        self.running.clear();
        self.groups.clear();
        self.lead = None;
        self.paused_at = None;
        self.offset = 0;
    }

    /// Clear the played marks.
    pub fn reset(&mut self) {
        self.played.clear();
    }

    fn schedule(&mut self, idx: usize, at: i64) {
        self.scheduled
            .push((at + self.cues[idx].pre_wait_ms.max(0), idx));
        // Standby moves past the cue that was just fired.
        if self.standby.is_none_or(|s| s <= idx) {
            self.standby = self.armed_from(idx + 1);
        }
    }

    fn ended(&mut self, idx: usize, at: i64) {
        let (id, offset) = (self.cues[idx].id, self.offset);
        if let Some(p) = self.played.iter_mut().find(|p| p.cue_id == id) {
            p.end_ms = Some(at + offset);
        }
    }

    /// Start whatever is due at `now_ms`, in time order, including cascades.
    /// Nothing starts during a pause.
    pub fn tick(&mut self, now_ms: i64) -> Vec<Fired> {
        let mut out = Vec::new();
        if self.paused_at.is_some() {
            return out;
        }
        let now = self.inner(now_ms);
        for _ in 0..(self.cues.len() * 4 + 16) {
            if self.close_groups(now) {
                continue;
            }
            let sched = self
                .scheduled
                .iter()
                .enumerate()
                .filter(|(_, s)| s.0 <= now)
                .min_by_key(|(_, s)| s.0)
                .map(|(k, s)| (k, s.0));
            let end = self
                .running
                .iter()
                .enumerate()
                .filter(|(_, r)| r.end <= now)
                .min_by_key(|(_, r)| r.end)
                .map(|(k, r)| (k, r.end));
            let sched_first = match (sched, end) {
                (None, None) => {
                    if self.close_groups(now) {
                        continue;
                    }
                    break;
                }
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (Some((_, at)), Some((_, t))) => at <= t,
            };
            if sched_first {
                let (k, at) = sched.unwrap_or_default();
                let (_, idx) = self.scheduled.remove(k);
                self.start(idx, at, &mut out);
            } else {
                let (k, t) = end.unwrap_or_default();
                let r = self.running.remove(k);
                self.ended(r.idx, t);
                self.after(r.idx, r.follow, t);
            }
        }
        out
    }

    /// What starts because cue `idx` reached its end at `t`.
    fn after(&mut self, idx: usize, follow: bool, t: i64) {
        if let Some(g) = self.group_of(idx) {
            // Inside a group only a sequence moves on, to its next armed cue.
            if self.is_sequence(g)
                && self.groups.iter().any(|x| x.0 == g)
                && let Some(n) = self
                    .members(g)
                    .into_iter()
                    .find(|&k| k > idx && self.cues[k].armed)
            {
                self.schedule_member(n, t);
            }
            return;
        }
        let next = if follow {
            self.armed_from(idx + 1)
        } else if self.auto_next
            && self.is_note(idx)
            && self.cues[idx].cont == Continue::None
            && self.lead.as_ref().is_some_and(|l| l.idx == idx)
        {
            self.standby
        } else {
            None
        };
        if let Some(n) = next {
            self.schedule(n, t);
        }
    }

    /// Whether the next cue starts when this one ends.
    fn follows_end(&self, idx: usize) -> bool {
        let c = &self.cues[idx];
        matches!(c.kind, CueKind::Countdown { .. })
            || matches!(c.cont, Continue::AutoFollow | Continue::Link)
    }

    fn start(&mut self, idx: usize, at: i64, out: &mut Vec<Fired>) {
        let c = self.cues[idx].clone();
        let real = at + self.offset;
        out.push(Fired {
            cue_id: c.id,
            at_ms: real,
            kind: c.kind.clone(),
        });
        self.track_live(&c.kind);
        let mut run = c.run_ms();
        let member = self.group_of(idx).is_some();
        let mut follows = self.follows_end(idx) && !member;
        match &c.kind {
            CueKind::GoTo { target } => match self.find_number(target) {
                Some(id) => {
                    if let Some(t) = self.cues.iter().position(|k| k.id == id) {
                        self.standby = self.armed_from(t);
                        self.restore_before(t, real, out);
                        if matches!(c.cont, Continue::AutoFollow | Continue::AutoContinue) {
                            self.schedule(t, at);
                        }
                    }
                    // GO TO moves; it does not chain on its own list position.
                    follows = false;
                }
                None => {
                    self.notices.push(format!(
                        "cue {} : GO TO \u{ab}\u{a0}{target}\u{a0}\u{bb} introuvable, rien n\u{2019}a boug\u{e9}",
                        c.id
                    ));
                    follows = false;
                }
            },
            CueKind::Countdown {
                to: CountdownTo::At(day_ms),
            } => match self.wall_at(real) {
                Some(w) => {
                    let wait = (day_ms - w).rem_euclid(DAY_MS);
                    run = wait;
                }
                None => {
                    self.notices.push(format!(
                        "cue {} : compte \u{e0} rebours \u{e0} l\u{2019}heure sans horloge r\u{e9}gl\u{e9}e, la suite ne d\u{e9}marre pas",
                        c.id
                    ));
                    follows = false;
                }
            },
            _ => {}
        }
        self.played.retain(|p| p.cue_id != c.id);
        self.played.push(Played {
            cue_id: c.id,
            start_ms: real,
            end_ms: (run == 0
                && c.cont != Continue::Link
                && !matches!(c.kind, CueKind::Group { .. }))
            .then_some(real),
        });
        // A light or a message in the middle of a note does not take its place.
        let held = self
            .lead
            .as_ref()
            .is_some_and(|l| self.is_hold(l.idx) && self.running.iter().any(|r| r.idx == l.idx));
        if self.is_hold(idx) || !held {
            // A segment that ran over really ends when the next one starts.
            if let Some(l) = self.lead.take().filter(|l| l.idx != idx) {
                self.ended(l.idx, at);
            }
            self.lead = Some(Lead {
                idx,
                start: at,
                end: at + run,
            });
        }
        if matches!(c.kind, CueKind::Group { .. }) {
            let mut members: Vec<usize> = self
                .members(idx)
                .into_iter()
                .filter(|&k| self.cues[k].armed)
                .collect();
            if self.is_sequence(idx) {
                members.truncate(1);
            }
            for m in members {
                self.schedule_member(m, at);
            }
            self.groups.retain(|x| x.0 != idx);
            self.groups.push((idx, follows));
        } else if c.cont == Continue::Link && run == 0 && !member {
            // No known length: wait for the server to say it ended.
            self.running.push(Run {
                idx,
                end: OPEN,
                follow: true,
            });
            self.notices.push(format!(
                "cue {} : encha\u{ee}nement sans dur\u{e9}e connue, la suite attend la fin annonc\u{e9}e par le serveur",
                c.id
            ));
        } else if run > 0 {
            self.running.push(Run {
                idx,
                end: at + run,
                follow: follows,
            });
        } else if follows || member {
            // A member that ends at once still moves a sequence on.
            self.after(idx, follows, at);
        }
        if c.cont == Continue::AutoContinue
            && !member
            && !matches!(c.kind, CueKind::GoTo { .. })
            && let Some(n) = self.armed_from(idx + 1)
        {
            self.schedule(
                n,
                at + c.post_wait_ms.max(0) - self.cues[n].pre_wait_ms.max(0),
            );
        }
    }

    /// Cues running now with the time left, in list order.
    pub fn running(&self, now_ms: i64) -> Vec<RunView> {
        let now = self.inner(now_ms);
        let mut v: Vec<_> = self
            .running
            .iter()
            .map(|r| {
                (
                    r.idx,
                    RunView {
                        cue_id: self.cues[r.idx].id,
                        remaining_ms: if r.end == OPEN {
                            0
                        } else {
                            (r.end - now).max(0)
                        },
                        open: r.end == OPEN,
                    },
                )
            })
            .collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    }

    /// The segment the show is in. During a pause its end moves with the clock.
    pub fn segment(&self, now_ms: i64) -> Option<Segment> {
        let shift = now_ms - self.inner(now_ms);
        self.lead.as_ref().map(|l| Segment {
            cue_id: self.cues[l.idx].id,
            start_ms: self
                .played
                .iter()
                .find(|p| p.cue_id == self.cues[l.idx].id)
                .map_or(l.start + shift, |p| p.start_ms),
            end_ms: l.end + shift,
            length_ms: l.end - l.start,
            hold: self.is_hold(l.idx),
        })
    }

    pub fn is_idle(&self) -> bool {
        self.scheduled.is_empty() && self.running.is_empty() && self.groups.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patch::Protocol;

    fn memo(id: u32) -> Cue {
        Cue::new(id, &format!("m{id}"), CueKind::Memo)
    }
    fn wait(id: u32, ms: i64) -> Cue {
        let mut c = Cue::new(id, &format!("w{id}"), CueKind::Wait);
        c.duration_ms = ms;
        c
    }
    fn light(id: u32, fade_ms: i64) -> Cue {
        Cue::new(
            id,
            &format!("l{id}"),
            CueKind::Light {
                spec: UniverseSpec {
                    protocol: Protocol::Sacn,
                    universe: 1,
                    host: String::new(),
                },
                channels: "1=full".into(),
                fade_ms,
            },
        )
    }
    fn ids(f: &[Fired]) -> Vec<u32> {
        f.iter().map(|x| x.cue_id).collect()
    }

    #[test]
    fn go_fires_standby_and_advances() {
        let mut e = Engine::new(vec![memo(1), memo(2), memo(3)]);
        assert_eq!(e.standby_id(), Some(1));
        assert_eq!(ids(&e.go(0)), vec![1]);
        assert_eq!(e.standby_id(), Some(2));
        e.go(10);
        assert_eq!(e.go(20).len(), 1);
        assert_eq!(e.standby_id(), None);
        assert!(e.go(30).is_empty(), "nothing after the last cue");
        assert!(e.has_played(3));
    }

    #[test]
    fn pre_wait_delays_the_start() {
        let mut c = memo(1);
        c.pre_wait_ms = 500;
        let mut e = Engine::new(vec![c]);
        assert!(e.go(1000).is_empty());
        assert!(e.tick(1499).is_empty());
        let f = e.tick(1500);
        assert_eq!((ids(&f), f[0].at_ms), (vec![1], 1500));
    }

    #[test]
    fn auto_continue_starts_next_after_post_wait() {
        let mut a = wait(1, 10_000);
        a.cont = Continue::AutoContinue;
        a.post_wait_ms = 2000;
        let mut e = Engine::new(vec![a, memo(2)]);
        assert_eq!(ids(&e.go(0)), vec![1]);
        assert!(e.tick(1999).is_empty());
        assert_eq!(ids(&e.tick(2000)), vec![2]);
        assert_eq!(e.running(2000).len(), 1, "cue 1 still runs");
    }

    #[test]
    fn auto_follow_starts_next_when_this_ends() {
        let mut a = wait(1, 3000);
        a.cont = Continue::AutoFollow;
        let mut e = Engine::new(vec![a, memo(2)]);
        e.go(0);
        assert!(e.tick(2999).is_empty());
        assert_eq!(e.running(2000)[0].remaining_ms, 1000);
        // A late tick still reports the true start time.
        let f = e.tick(3500);
        assert_eq!((ids(&f), f[0].at_ms), (vec![2], 3000));
    }

    #[test]
    fn cascade_through_instant_cues_in_one_go() {
        let mut a = memo(1);
        a.cont = Continue::AutoFollow;
        let mut b = memo(2);
        b.cont = Continue::AutoContinue;
        let mut e = Engine::new(vec![a, b, memo(3), memo(4)]);
        assert_eq!(ids(&e.go(0)), vec![1, 2, 3]);
        assert_eq!(e.standby_id(), Some(4), "standby moves past the cascade");
    }

    #[test]
    fn disarmed_cues_are_skipped() {
        let mut b = memo(2);
        b.armed = false;
        let mut e = Engine::new(vec![memo(1), b, memo(3)]);
        e.go(0);
        assert_eq!(ids(&e.go(1)), vec![3]);
    }

    #[test]
    fn light_cue_lasts_its_fade_and_carries_its_data() {
        let spec = UniverseSpec {
            protocol: Protocol::Sacn,
            universe: 1,
            host: String::new(),
        };
        let l = Cue::new(
            1,
            "wash",
            CueKind::Light {
                spec,
                channels: "1=full".into(),
                fade_ms: 2000,
            },
        );
        let mut e = Engine::new(vec![l]);
        let f = e.go(100);
        assert!(matches!(f[0].kind, CueKind::Light { fade_ms: 2000, .. }));
        assert_eq!(e.running(1100)[0].remaining_ms, 1000);
        e.tick(2100);
        assert!(e.is_idle());
    }

    #[test]
    fn panic_stops_waiting_and_running() {
        let mut a = wait(1, 5000);
        a.cont = Continue::AutoFollow;
        let mut e = Engine::new(vec![a, memo(2)]);
        e.go(0);
        e.panic();
        assert!(e.tick(6000).is_empty());
        assert!(e.is_idle());
    }

    #[test]
    fn set_standby_and_reset() {
        let mut e = Engine::new(vec![memo(1), memo(2)]);
        assert!(e.set_standby(2));
        assert!(!e.set_standby(99));
        e.go(0);
        assert!(e.has_played(2));
        e.reset();
        assert!(!e.has_played(2));
    }

    use crate::servers::{Action, ElementKind, ElementRef, Item};

    fn srv(id: u32, kind: ElementKind, uuid: &str, action: Action) -> Cue {
        let mut c = Cue::new(
            id,
            &format!("s{id}"),
            CueKind::Server {
                items: vec![Item {
                    server: "r".into(),
                    element: ElementRef {
                        kind,
                        uuid: uuid.into(),
                        label: uuid.into(),
                        parent: String::new(),
                    },
                    action,
                }],
            },
        );
        c.number = id.to_string();
        c
    }

    fn items_of(f: &Fired) -> Vec<(String, String)> {
        match &f.kind {
            CueKind::Server { items } => items
                .iter()
                .map(|i| (i.element.uuid.clone(), i.action.to_text()))
                .collect(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn server_cue_fires_its_items() {
        let mut e = Engine::new(vec![srv(1, ElementKind::Clip, "a", Action::On)]);
        let f = e.go(0);
        assert_eq!(items_of(&f[0]), vec![("a".into(), "on".into())]);
    }

    #[test]
    fn goto_moves_next_without_starting_and_restores_state() {
        let mut g = Cue::new(4, "loop", CueKind::GoTo { target: "2".into() });
        g.number = "4".into();
        let mut e = Engine::new(vec![
            srv(1, ElementKind::Clip, "a", Action::On),
            srv(2, ElementKind::Clip, "b", Action::On),
            srv(3, ElementKind::Clip, "a", Action::Off),
            g,
        ]);
        for t in 0..3 {
            e.go(t);
        }
        let f = e.go(10);
        // GO TO itself, then the restore for the state before cue 2: clip a on.
        assert_eq!(f[0].cue_id, 4);
        assert_eq!(f.len(), 2);
        assert_eq!(items_of(&f[1]), vec![("a".into(), "on".into())]);
        assert_eq!(e.standby_id(), Some(2), "NEXT is the target, not started");
        assert_eq!(e.go(11)[0].cue_id, 2);
    }

    #[test]
    fn goto_with_follow_starts_the_target_and_loops() {
        let mut g = Cue::new(2, "loop", CueKind::GoTo { target: "1".into() });
        g.cont = Continue::AutoFollow;
        g.number = "2".into();
        let mut a = wait(1, 1000);
        a.number = "1".into();
        a.cont = Continue::AutoFollow;
        let mut e = Engine::new(vec![a, g]);
        assert_eq!(ids(&e.go(0)), vec![1]);
        assert_eq!(ids(&e.tick(1000)), vec![2, 1], "GO TO then cue 1 again");
        assert_eq!(ids(&e.tick(2000)), vec![2, 1]);
    }

    #[test]
    fn goto_to_a_missing_number_moves_nothing_and_says_so() {
        let mut e = Engine::new(vec![Cue::new(
            1,
            "x",
            CueKind::GoTo {
                target: "99".into(),
            },
        )]);
        e.go(0);
        assert_eq!(e.take_notices().len(), 1);
        assert!(e.take_notices().is_empty());
    }

    #[test]
    fn countdown_waits_after_go_then_starts_the_next_cue() {
        let c = Cue::new(
            1,
            "wait for it",
            CueKind::Countdown {
                to: CountdownTo::After(5000),
            },
        );
        let mut e = Engine::new(vec![c, memo(2)]);
        assert_eq!(ids(&e.go(0)), vec![1]);
        assert_eq!(e.running(1000)[0].remaining_ms, 4000);
        assert!(e.tick(4999).is_empty());
        assert_eq!(ids(&e.tick(5000)), vec![2]);
    }

    #[test]
    fn clock_countdown_uses_the_wall_clock_and_never_guesses() {
        let at = |h: i64, m: i64| (h * 60 + m) * 60_000;
        let mk = || {
            Engine::new(vec![
                Cue::new(
                    1,
                    "at 20:00",
                    CueKind::Countdown {
                        to: CountdownTo::At(at(20, 0)),
                    },
                ),
                memo(2),
            ])
        };
        let mut e = mk();
        e.set_wall(1000, at(19, 59));
        e.go(1000);
        assert_eq!(e.running(1000)[0].remaining_ms, 60_000);
        assert!(e.tick(60_999).is_empty());
        assert_eq!(ids(&e.tick(61_000)), vec![2]);
        // Past 20:00 already: it waits for tomorrow, not for zero.
        let mut late = mk();
        late.set_wall(0, at(20, 1));
        late.go(0);
        assert_eq!(late.running(0)[0].remaining_ms, DAY_MS - 60_000);
        // No clock set: no follow-on, and a notice.
        let mut none = mk();
        none.go(0);
        assert!(none.tick(10 * DAY_MS).is_empty());
        assert_eq!(none.take_notices().len(), 1);
    }

    #[test]
    fn link_starts_the_next_cue_when_the_server_says_it_ended() {
        let mut a = srv(1, ElementKind::Timeline, "tl", Action::On);
        a.cont = Continue::Link;
        let mut e = Engine::new(vec![a, memo(2)]);
        e.go(0);
        assert!(e.tick(60_000).is_empty(), "no known length: it waits");
        assert_eq!(e.link_waiting(), vec![1]);
        assert!(e.running(0)[0].open);
        assert_eq!(ids(&e.notify_ended(1, 75_000)), vec![2]);
        assert!(e.link_waiting().is_empty());
    }

    #[test]
    fn link_with_a_known_length_follows_by_itself() {
        let mut a = srv(1, ElementKind::Clip, "c", Action::On);
        a.cont = Continue::Link;
        a.duration_ms = 3000;
        let mut e = Engine::new(vec![a, memo(2)]);
        e.go(0);
        assert_eq!(e.running(1000)[0].remaining_ms, 2000);
        assert_eq!(ids(&e.tick(3000)), vec![2]);
    }

    #[test]
    fn macros_fire_at_once_and_leave_next_alone() {
        let mut m = memo(9);
        m.pre_wait_ms = 5000;
        let mut e = Engine::new(vec![memo(1), memo(2), m]);
        assert!(e.set_macro(1, Some(9)));
        assert!(!e.set_macro(5, Some(9)));
        assert!(!e.set_macro(0, Some(9)));
        assert_eq!(e.macro_id(1), Some(9));
        assert_eq!(ids(&e.fire_macro(1, 100)), vec![9], "pre-wait ignored");
        assert_eq!(e.standby_id(), Some(1));
        assert!(e.fire_macro(2, 100).is_empty());
        assert!(e.fire_macro(0, 100).is_empty());
    }

    #[test]
    fn a_trigger_starts_its_cue_at_once_unless_it_is_not_armed() {
        let mut off = memo(3);
        off.armed = false;
        let mut slow = memo(2);
        slow.pre_wait_ms = 5000;
        let mut e = Engine::new(vec![memo(1), slow, off]);
        assert_eq!(ids(&e.trigger_cue(2, 100)), vec![2], "pre-wait ignored");
        assert_eq!(e.standby_id(), Some(1), "NEXT stays where it was");
        assert!(e.trigger_cue(3, 100).is_empty());
        assert!(e.trigger_cue(99, 100).is_empty());
    }

    #[test]
    fn jump_restores_the_last_action_of_every_element_and_the_lights() {
        let spec = UniverseSpec {
            protocol: Protocol::Sacn,
            universe: 1,
            host: String::new(),
        };
        let l = |id, ch: &str| {
            Cue::new(
                id,
                "l",
                CueKind::Light {
                    spec: spec.clone(),
                    channels: ch.into(),
                    fade_ms: 2000,
                },
            )
        };
        let mut e = Engine::new(vec![
            srv(1, ElementKind::Clip, "a", Action::On),
            l(2, "1=full"),
            srv(3, ElementKind::Clip, "a", Action::Off),
            srv(4, ElementKind::Scene, "s", Action::On),
            l(5, "1=0 2=full"),
            srv(6, ElementKind::Marker, "m", Action::On),
            memo(7),
        ]);
        let f = e.jump(7, 50);
        assert_eq!(e.standby_id(), Some(7));
        assert_eq!(f.len(), 2);
        match &f[0].kind {
            CueKind::Light {
                channels, fade_ms, ..
            } => assert_eq!((channels.as_str(), *fade_ms), ("1=full 1=0 2=full", 0)),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            items_of(&f[1]),
            vec![("a".into(), "off".into()), ("s".into(), "on".into())],
            "markers are triggers, not state"
        );
        assert!(e.jump(99, 0).is_empty());
    }

    #[test]
    fn disarmed_cues_leave_no_state() {
        let mut off = srv(1, ElementKind::Clip, "a", Action::On);
        off.armed = false;
        let mut e = Engine::new(vec![off, memo(2)]);
        assert!(e.jump(2, 0).is_empty());
    }

    #[test]
    fn back_makes_the_last_cue_next_again_with_the_state_before_it() {
        let mut e = Engine::new(vec![
            srv(1, ElementKind::Clip, "a", Action::On),
            srv(2, ElementKind::Clip, "b", Action::On),
        ]);
        e.go(0);
        e.go(10);
        assert!(e.has_played(2));
        let f = e.back(20);
        assert_eq!(e.standby_id(), Some(2));
        assert!(!e.has_played(2) && e.has_played(1));
        assert_eq!(items_of(&f[0]), vec![("a".into(), "on".into())]);
        let g = e.back(30);
        assert_eq!(e.standby_id(), Some(1));
        assert!(g.is_empty(), "nothing before cue 1");
        assert!(e.back(40).is_empty(), "history is empty");
    }

    #[test]
    fn panic_pauses_live_timelines_and_stop_all_rewinds() {
        let mut a = srv(1, ElementKind::Timeline, "tl", Action::On);
        a.cont = Continue::Link;
        let mut e = Engine::new(vec![a, memo(2)]);
        e.go(0);
        let p = e.panic_pause(5);
        assert_eq!(items_of(&p[0]), vec![("tl".into(), "pause".into())]);
        assert!(e.is_idle(), "follow-ons stopped");
        assert!(e.panic_pause(6).is_empty(), "already paused");
        // Start again, then STOP ALL.
        e.set_standby(1);
        e.go(10);
        let s = e.stop_all(11);
        assert_eq!(items_of(&s[0]), vec![("tl".into(), "reset".into())]);
        assert_eq!(e.standby_id(), Some(1));
        assert!(!e.has_played(1));
    }

    #[test]
    fn find_number_trims_and_ignores_case() {
        let mut c = memo(1);
        c.number = " 1A ".into();
        let e = Engine::new(vec![c]);
        assert_eq!(e.find_number("1a"), Some(1));
        assert_eq!(e.find_number(""), None);
        assert_eq!(e.find_number("2"), None);
    }

    #[test]
    fn go_ends_the_running_note_and_its_follow_does_not_fire_twice() {
        let mut a = wait(1, 10_000);
        a.cont = Continue::AutoFollow;
        let mut e = Engine::new(vec![a, wait(2, 5000), memo(3)]);
        e.go(0);
        assert_eq!(ids(&e.go(4000)), vec![2]);
        assert_eq!(e.running(4000).len(), 1, "cue 1 is over");
        assert_eq!(e.played()[0].end_ms, Some(4000));
        assert!(e.tick(10_000).is_empty(), "cue 2 is not started again");
        assert_eq!(e.standby_id(), Some(3));
    }

    #[test]
    fn a_light_leaves_the_note_running_as_the_segment() {
        let mut l = light(2, 1000);
        l.cont = Continue::None;
        let mut e = Engine::new(vec![wait(1, 60_000), l, wait(3, 1000)]);
        e.go(0);
        e.go(5000);
        let s = e.segment(5000).unwrap();
        assert_eq!((s.cue_id, s.end_ms, s.hold), (1, 60_000, true));
        assert_eq!(e.running(5500).len(), 2);
    }

    #[test]
    fn auto_next_chains_notes_but_never_lights() {
        let mut e = Engine::new(vec![wait(1, 1000), light(2, 500), wait(3, 1000)]);
        e.set_auto_next(true);
        e.go(0);
        let f = e.tick(1200);
        assert_eq!((ids(&f), f[0].at_ms), (vec![2], 1000), "at the true end");
        assert!(e.tick(9000).is_empty(), "a light waits for GO");
        e.go(10_000);
        assert!(e.tick(20_000).is_empty(), "nothing after the last cue");
    }

    #[test]
    fn without_auto_next_the_segment_runs_over() {
        let mut e = Engine::new(vec![wait(1, 1000), wait(2, 1000)]);
        e.go(0);
        e.tick(1500);
        assert_eq!(e.segment(1500).unwrap().end_ms, 1000);
        assert_eq!(e.standby_id(), Some(2));
        e.go(1700);
        assert_eq!(e.played()[0].end_ms, Some(1700), "it ended at the GO");
    }

    #[test]
    fn a_pause_holds_the_countdown_and_the_chain() {
        let mut e = Engine::new(vec![wait(1, 1000), wait(2, 1000)]);
        assert!(!e.pause(0), "nothing to hold before the first GO");
        e.set_auto_next(true);
        e.go(0);
        assert!(e.pause(400));
        assert!(e.tick(5000).is_empty());
        assert_eq!(e.running(5000)[0].remaining_ms, 600);
        assert_eq!(e.segment(5000).unwrap().end_ms, 5600);
        e.resume(5000);
        assert!(e.tick(5599).is_empty());
        let f = e.tick(5600);
        assert_eq!((ids(&f), f[0].at_ms), (vec![2], 5600));
        // GO during a pause starts the next cue and ends the pause.
        e.pause(5700);
        e.stop_all(5800);
        e.go(6000);
        e.pause(6100);
        assert_eq!(ids(&e.go(7000)), vec![2]);
        assert!(!e.is_paused());
        assert_eq!(e.running(7000)[0].remaining_ms, 1000);
    }

    #[test]
    fn minutes_are_added_and_removed_but_never_before_now() {
        let mut e = Engine::new(vec![wait(1, 60_000), wait(2, 1000)]);
        e.adjust(60_000, 0);
        e.go(0);
        e.adjust(60_000, 1000);
        assert_eq!(e.segment(1000).unwrap().end_ms, 120_000);
        e.adjust(-60_000, 90_000);
        assert_eq!(e.segment(90_000).unwrap().end_ms, 90_000);
        e.tick(100_000);
        // Over its time: the extra minute counts from now.
        e.adjust(60_000, 100_000);
        assert_eq!(e.running(100_000)[0].remaining_ms, 60_000);
        assert_eq!(e.played()[0].end_ms, None);
    }

    #[test]
    fn an_edited_list_does_not_stop_the_show() {
        let mut e = Engine::new(vec![wait(1, 60_000), wait(2, 1000), wait(3, 1000)]);
        e.go(0);
        e.replace_cues(vec![
            wait(9, 5),
            wait(1, 60_000),
            wait(3, 1000),
            wait(4, 10),
        ]);
        assert_eq!(e.running(1000)[0].cue_id, 1);
        assert_eq!(e.standby_id(), Some(3), "2 was next and is gone");
        e.go(2000);
        e.go(3000);
        assert_eq!(e.standby_id(), None);
        e.replace_cues(vec![wait(9, 5), wait(1, 60_000), wait(4, 10), wait(5, 10)]);
        assert_eq!(e.standby_id(), Some(5), "added after the last cue");
        e.replace_cues(vec![]);
        assert_eq!((e.standby_id(), e.is_idle()), (None, true));
        e.replace_cues(vec![wait(6, 10)]);
        assert_eq!(e.standby_id(), Some(6));
    }

    #[test]
    fn a_running_cue_takes_the_follow_that_is_set_meanwhile() {
        let mut e = Engine::new(vec![wait(1, 1000), wait(2, 1000)]);
        e.go(0);
        let mut a = wait(1, 1000);
        a.cont = Continue::AutoFollow;
        e.replace_cues(vec![a, wait(2, 1000)]);
        assert_eq!(ids(&e.tick(1000)), vec![2]);
    }

    #[test]
    fn chains_step_over_a_disarmed_cue_and_standby_never_rests_on_one() {
        let mut off = memo(1);
        off.armed = false;
        let mut a = memo(2);
        a.cont = Continue::AutoFollow;
        let mut off2 = memo(3);
        off2.armed = false;
        let mut e = Engine::new(vec![off, a, off2.clone(), memo(4)]);
        assert_eq!(e.standby_id(), Some(2));
        assert!(!e.set_standby(3));
        assert_eq!(ids(&e.go(0)), vec![2, 4]);
    }
}

#[cfg(test)]
mod group_tests {
    use super::*;
    use crate::stage::{Group, GroupMode};

    fn wait(id: u32, ms: i64) -> Cue {
        let mut c = Cue::new(id, &format!("w{id}"), CueKind::Wait);
        c.duration_ms = ms;
        c
    }
    fn group(id: u32, mode: GroupMode, children: &[u32]) -> Cue {
        Cue::new(
            id,
            "g",
            CueKind::Group {
                group: Group {
                    mode,
                    children: children.to_vec(),
                },
            },
        )
    }
    fn ids(f: &[Fired]) -> Vec<u32> {
        f.iter().map(|x| x.cue_id).collect()
    }

    #[test]
    fn a_parallel_group_starts_its_cues_together_and_the_playhead_passes_them() {
        let mut e = Engine::new(vec![
            group(1, GroupMode::Parallel, &[2, 3]),
            wait(2, 1000),
            wait(3, 3000),
            wait(4, 10),
        ]);
        assert_eq!(ids(&e.go(0)), vec![1, 2, 3]);
        assert_eq!(e.standby_id(), Some(4));
    }

    #[test]
    fn a_follow_group_waits_for_its_longest_cue() {
        let mut g = group(1, GroupMode::Parallel, &[2, 3]);
        g.cont = Continue::AutoFollow;
        let mut e = Engine::new(vec![g, wait(2, 1000), wait(3, 3000), wait(4, 10)]);
        e.go(0);
        assert!(e.tick(2999).is_empty());
        let f = e.tick(3000);
        assert_eq!((ids(&f), f[0].at_ms), (vec![4], 3000));
        e.tick(4000);
        assert!(e.is_idle());
        assert!(e.link_waiting().is_empty());
    }

    #[test]
    fn a_sequence_group_plays_its_cues_one_after_the_other() {
        let mut e = Engine::new(vec![
            group(1, GroupMode::Sequence, &[2, 3]),
            wait(2, 1000),
            wait(3, 500),
            wait(4, 10),
        ]);
        assert_eq!(ids(&e.go(0)), vec![1, 2]);
        assert!(e.tick(999).is_empty());
        assert_eq!(ids(&e.tick(1000)), vec![3]);
        e.tick(1500);
        assert!(e.is_idle(), "nothing after the group starts by itself");
        assert_eq!(e.standby_id(), Some(4));
    }

    #[test]
    fn the_continue_setting_of_a_cue_inside_a_group_is_ignored() {
        let mut a = wait(2, 100);
        a.cont = Continue::AutoFollow;
        let mut e = Engine::new(vec![group(1, GroupMode::Parallel, &[2]), a, wait(3, 10)]);
        assert_eq!(ids(&e.go(0)), vec![1, 2]);
        assert!(e.tick(5000).is_empty());
        assert_eq!(e.standby_id(), Some(3));
    }

    #[test]
    fn a_disarmed_cue_in_a_sequence_is_skipped_and_panic_ends_the_group() {
        let mut b = wait(3, 100);
        b.armed = false;
        let cues = vec![
            group(1, GroupMode::Sequence, &[2, 3, 4]),
            wait(2, 100),
            b,
            wait(4, 100),
        ];
        let mut e = Engine::new(cues);
        e.go(0);
        assert_eq!(ids(&e.tick(100)), vec![4]);
        e.go(150);
        e.panic();
        assert!(e.tick(10_000).is_empty());
        assert!(e.is_idle());
    }
}
