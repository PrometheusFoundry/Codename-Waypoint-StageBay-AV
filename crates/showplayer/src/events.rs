//! Events for the two pages, kept in order until each page has fetched them.

use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// The operator screen.
    Ui,
    /// The playback page: engine, outputs, audio.
    Playback,
}

#[derive(Default)]
struct Queue {
    seq: i64,
    items: VecDeque<(i64, Value)>,
    last_poll: Option<Instant>,
    waiting: u32,
}

#[derive(Default)]
struct State {
    ui: Queue,
    pb: Queue,
}

impl State {
    fn queue(&mut self, r: Role) -> &mut Queue {
        match r {
            Role::Ui => &mut self.ui,
            Role::Playback => &mut self.pb,
        }
    }
}

#[derive(Default)]
pub struct Events {
    state: Mutex<State>,
    woke: Condvar,
}

/// A page that never collects its events must not grow this without limit.
const MAX_WAITING: usize = 4000;

impl Events {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn send(&self, role: Role, channel: &str, args: Value) {
        let mut s = self.lock();
        let q = s.queue(role);
        q.seq += 1;
        let seq = q.seq;
        q.items.push_back((seq, json!([channel, args])));
        if q.items.len() > MAX_WAITING {
            q.items.pop_front();
        }
        drop(s);
        self.woke.notify_all();
    }

    /// Events after `after`, waiting up to `wait` for one. A negative `after`
    /// is a page that just loaded: it gets the current number, at once.
    pub fn poll(&self, role: Role, after: i64, wait: Duration) -> Value {
        let until = Instant::now() + wait;
        let mut s = self.lock();
        s.queue(role).last_poll = Some(Instant::now());
        if after < 0 {
            let q = s.queue(role);
            q.items.clear();
            return json!({ "seq": q.seq, "events": [] });
        }
        s.queue(role).waiting += 1;
        loop {
            let q = s.queue(role);
            while q.items.front().is_some_and(|(n, _)| *n <= after) {
                q.items.pop_front();
            }
            let left = until.saturating_duration_since(Instant::now());
            if !q.items.is_empty() || left.is_zero() {
                q.waiting -= 1;
                q.last_poll = Some(Instant::now());
                let events: Vec<&Value> = q.items.iter().map(|(_, v)| v).collect();
                return json!({ "seq": q.seq, "events": events });
            }
            s = self
                .woke
                .wait_timeout(s, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    /// Is this page open and listening?
    pub fn live(&self, role: Role) -> bool {
        let mut s = self.lock();
        let q = s.queue(role);
        q.waiting > 0
            || q.last_poll
                .is_some_and(|t| t.elapsed() < Duration::from_secs(2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_arrive_in_order_once_and_only_for_their_page() {
        let e = Events::default();
        e.send(Role::Ui, "old", json!([]));
        assert_eq!(e.poll(Role::Ui, -1, Duration::ZERO)["seq"], 1);
        e.send(Role::Ui, "a", json!([1]));
        e.send(Role::Playback, "x", json!([]));
        e.send(Role::Ui, "b", json!([2]));
        let r = e.poll(Role::Ui, 1, Duration::ZERO);
        assert_eq!(r, json!({ "seq": 3, "events": [["a", [1]], ["b", [2]]] }));
        // The same number again: the answer was lost on the way, so it is repeated.
        assert_eq!(e.poll(Role::Ui, 1, Duration::ZERO), r);
        assert_eq!(e.poll(Role::Ui, 3, Duration::ZERO)["events"], json!([]));
    }

    #[test]
    fn a_waiting_page_is_woken() {
        let e = std::sync::Arc::new(Events::default());
        let f = e.clone();
        let t = std::thread::spawn(move || f.poll(Role::Playback, 0, Duration::from_secs(5)));
        while !e.live(Role::Playback) {
            std::thread::yield_now();
        }
        e.send(Role::Playback, "osc:message", json!([{}]));
        assert_eq!(t.join().unwrap()["seq"], 1);
    }
}
