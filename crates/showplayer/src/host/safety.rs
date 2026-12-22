//! What must work when a page does not: the emergency blackout, black covers
//! after a crash, and the watch on the playback page.

use super::{Host, lock};
use crate::events::Role;
use crate::health::{CrashLoop, Verdict, Watchdog};
use crate::platform::{Cover, Display, Part};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often the playback page's heartbeat is looked at.
const LOOK: Duration = Duration::from_millis(500);
/// Crash covers go this long after an output or the operator screen is back,
/// if the page does not say so itself.
const COVER_GRACE: Duration = Duration::from_secs(4);

#[derive(Default)]
pub(super) struct Safety {
    covered: Mutex<Covered>,
    crashes: Mutex<CrashLoop>,
    /// `None` until the playback page has loaded.
    watch: Mutex<Option<Watchdog>>,
}

#[derive(Default)]
struct Covered {
    crash: bool,
    blackout: bool,
    /// Counts the crashes, so an old timer leaves new covers alone.
    round: u32,
}

impl Host {
    /// The outputs a cover may hide: not one where the operator works.
    fn may_be_covered(&self) -> impl Iterator<Item = (String, Display)> {
        let (outputs, own) = self.platform.outputs();
        outputs
            .into_iter()
            .filter(move |(_, d)| !d.primary && Some(&d.id) != own.as_ref())
    }

    /// Black over every output, except where the operator works.
    fn cover_outputs(&self, why: Cover) -> bool {
        let mut at = Vec::new();
        for (_, d) in self.may_be_covered() {
            if !at.contains(&d) {
                at.push(d);
            }
        }
        self.platform.cover(why, &at);
        !at.is_empty()
    }

    /// Ctrl+Shift+F12, from anywhere, even while a page hangs.
    pub fn blackout_key(&self) {
        let mut c = lock(&self.safety.covered);
        if std::mem::take(&mut c.crash) {
            self.platform.cover(Cover::Crash, &[]);
        }
        if std::mem::take(&mut c.blackout) {
            self.platform.cover(Cover::Blackout, &[]);
            self.log.write("WARN", "Emergency blackout off");
        } else {
            c.blackout = self.cover_outputs(Cover::Blackout);
            self.log.write(
                "WARN",
                if c.blackout {
                    "Emergency blackout on"
                } else {
                    "Emergency blackout: no output on another display"
                },
            );
        }
    }

    /// A part crashed. The dead outputs are covered before they are removed.
    pub fn lost(&self, part: Part, reason: &str) {
        self.log.write("ERROR", &format!("{part:?} gone: {reason}"));
        if part != Part::Playback {
            lock(&self.asked).0 = false;
        }
        if part != Part::Ui {
            *lock(&self.safety.watch) = None;
            {
                let mut c = lock(&self.safety.covered);
                c.round += 1;
                c.crash |= self.cover_outputs(Cover::Crash);
            }
            for (name, _) in self.platform.outputs().0 {
                self.platform.close_window(&name);
            }
        }
        if lock(&self.safety.crashes).hit(Instant::now()) {
            self.tell("The player keeps stopping", "It stopped more than 3 times in a minute, so StageBay did not start it again. Save your work and restart StageBay. Ctrl+Shift+F12 removes the black from the outputs.");
            return;
        }
        if part == Part::Playback {
            self.health(json!({ "level": "crashed", "reason": reason }));
        }
        self.platform.reload(part);
        // A new operator screen says itself that it picked the show up. A
        // message box would keep the operator from GO.
        match part {
            Part::Playback | Part::Ui => {}
            Part::All => self.tell("StageBay's window stopped unexpectedly", &format!("Reason: {reason}. It was loaded again. An unsaved show can be recovered from the player's welcome screen.")),
        }
    }

    /// A message box must not hold up what comes after it.
    fn tell(&self, title: &'static str, detail: &str) {
        let (Some(me), detail) = (self.me.upgrade(), detail.to_string()) else {
            return;
        };
        std::thread::spawn(move || me.platform.message(title, &detail, true));
    }

    fn health(&self, v: Value) {
        self.events.send(Role::Ui, "pb:health", json!([v]));
    }

    pub(super) fn outputs_restored(&self) {
        let mut c = lock(&self.safety.covered);
        if std::mem::take(&mut c.crash) {
            self.platform.cover(Cover::Crash, &[]);
        }
    }

    pub(super) fn covers_go_soon(&self) {
        let c = lock(&self.safety.covered);
        let (true, round, Some(me)) = (c.crash, c.round, self.me.upgrade()) else {
            return;
        };
        drop(c);
        std::thread::spawn(move || {
            std::thread::sleep(COVER_GRACE);
            if lock(&me.safety.covered).round == round {
                me.outputs_restored();
            }
        });
    }

    pub(super) fn playback_ready(&self) {
        *lock(&self.safety.watch) = Some(Watchdog::new(Instant::now()));
    }

    pub(super) fn beat(&self) {
        if let Some(w) = lock(&self.safety.watch).as_mut() {
            w.beat(Instant::now());
        }
    }

    pub(super) fn look(&self, now: Instant) {
        let cfg = lock(&self.prefs)["watchdog"].clone();
        let secs = |k: &str| cfg[k].as_u64().filter(|s| *s > 0).map(Duration::from_secs);
        let warn = secs("warnSecs").unwrap_or(Duration::from_secs(3));
        let verdict = match lock(&self.safety.watch).as_mut() {
            Some(w) => w.check(now, warn, secs("restartSecs")),
            None => return,
        };
        match verdict {
            Verdict::Ok => {}
            Verdict::Warn => {
                self.log.write(
                    "WARN",
                    &format!(
                        "Playback page not answering (nothing for {} s)",
                        warn.as_secs()
                    ),
                );
                self.health(json!({ "level": "frozen" }));
            }
            Verdict::Recovered => {
                self.log.write("INFO", "Playback page answering again");
                self.health(json!({ "level": "ok" }));
            }
            Verdict::Restart => {
                self.log
                    .write("ERROR", "Playback page frozen: restarting it");
                self.platform.end_playback();
            }
        }
    }

    pub(super) fn keep_looking(me: &Arc<Host>) {
        let me = Arc::downgrade(me);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(LOOK);
                match me.upgrade() {
                    Some(h) => {
                        h.look(Instant::now());
                        h.read_patch();
                    }
                    None => return,
                }
            }
        });
    }

    /// Tells both pages when the project's fixtures changed, whichever way
    /// they did: another project, an import, the Cues page.
    pub(super) fn read_patch(&self) {
        let Some(new) = self.platform.patch() else {
            return;
        };
        let mut old = lock(&self.patch);
        if *old != new {
            *old = new;
            drop(old);
            for role in [Role::Ui, Role::Playback] {
                self.events.send(role, "patch:changed", json!([]));
            }
        }
    }

    /// `/__picture?w=out:main`: width and height (4 bytes each, little
    /// endian), then RGBA.
    pub(super) fn picture(&self, window: &str) -> Option<Vec<u8>> {
        let mut p = self.platform.picture(window, 480)?;
        let covered = {
            let c = lock(&self.safety.covered);
            c.crash || c.blackout
        };
        // The picture is the output's own, without the black over it.
        if covered && self.may_be_covered().any(|(n, _)| n == window) {
            for px in p.rgba.chunks_exact_mut(4) {
                px[..3].fill(0);
            }
        }
        let mut out = Vec::with_capacity(8 + p.rgba.len());
        out.extend(p.width.to_le_bytes());
        out.extend(p.height.to_le_bytes());
        out.extend(p.rgba);
        Some(out)
    }
}
