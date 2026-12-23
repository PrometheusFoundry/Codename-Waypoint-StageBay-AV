//! Channel strips of an X32/M32-family console and the OSC traffic that
//! reads and writes them. `on` follows the console: true = channel open
//! (not muted).

use crate::osc::{Arg, Message};
use crate::proc::{self, Proc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Ch,
    AuxIn,
    Bus,
    Mtx,
    Main,
    Dca,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Ch,
        Kind::AuxIn,
        Kind::Bus,
        Kind::Mtx,
        Kind::Main,
        Kind::Dca,
    ];

    /// How many strips of this kind an X32 has (Main = ST and M/C).
    pub fn count(self) -> usize {
        match self {
            Kind::Ch => 32,
            Kind::AuxIn => 8,
            Kind::Bus => 16,
            Kind::Mtx => 6,
            Kind::Main => 2,
            Kind::Dca => 8,
        }
    }

    /// Short stable code (never translated).
    pub fn code(self) -> &'static str {
        match self {
            Kind::Ch => "ch",
            Kind::AuxIn => "auxin",
            Kind::Bus => "bus",
            Kind::Mtx => "mtx",
            Kind::Main => "main",
            Kind::Dca => "dca",
        }
    }

    /// Console path prefix of strip `n` (1-based): `/ch/01`, `/main/st`, `/dca/3`.
    pub fn path(self, n: usize) -> String {
        match self {
            Kind::Main => format!("/main/{}", if n <= 1 { "st" } else { "m" }),
            Kind::Dca => format!("/dca/{n}"),
            k => format!("/{}/{n:02}", k.code()),
        }
    }

    /// Preamp (trim, phase, low cut) and head amp: inputs only.
    pub fn has_preamp(self) -> bool {
        matches!(self, Kind::Ch | Kind::AuxIn)
    }
    pub fn has_gate(self) -> bool {
        self == Kind::Ch
    }
    pub fn has_dyn(self) -> bool {
        matches!(self, Kind::Ch | Kind::Bus | Kind::Mtx | Kind::Main)
    }
    pub fn has_eq(self) -> bool {
        !matches!(self, Kind::Dca)
    }
    /// Sends to the 16 buses.
    pub fn has_sends(self) -> bool {
        matches!(self, Kind::Ch | Kind::AuxIn)
    }

    /// Whether the key `what` (see [`Proc::get`]) means anything on this kind.
    pub fn supports(self, what: &str) -> bool {
        match what {
            "gain" | "phantom" | "phase" | "hpf_on" | "hpf" => self.has_preamp(),
            "gate_on" | "gate_thr" => self.has_gate(),
            "dyn_on" | "dyn_thr" | "dyn_ratio" => self.has_dyn(),
            "solo" | "color" => true,
            w if w.starts_with("send.") => self.has_sends(),
            w if w.starts_with("eq") => self.has_eq(),
            _ => false,
        }
    }

    pub fn default_name(self, n: usize) -> String {
        match self {
            Kind::Ch => format!("Ch {n:02}"),
            Kind::AuxIn => format!("Aux {n}"),
            Kind::Bus => format!("Bus {n:02}"),
            Kind::Mtx => format!("Mtx {n}"),
            Kind::Main => if n <= 1 { "ST" } else { "M/C" }.into(),
            Kind::Dca => format!("DCA {n}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    pub kind: Kind,
    /// 1-based position within its kind.
    pub n: usize,
    pub name: String,
    /// 0.0 to 1.0, the console's fader value.
    pub fader: f32,
    /// true = channel on, false = muted.
    pub on: bool,
    /// 0.0 (left) to 1.0 (right); DCAs and mains have none here.
    pub pan: f32,
    /// Preamp, EQ, dynamics, sends, colour.
    pub proc: Proc,
}

impl Strip {
    pub fn new(kind: Kind, n: usize) -> Self {
        Self {
            kind,
            n,
            name: kind.default_name(n),
            fader: 0.0,
            on: true,
            pan: 0.5,
            proc: Proc {
                // A readable default until the console says otherwise: groups of four.
                color: [4, 3, 6, 1][(n - 1) / 4 % 4],
                ..Proc::default()
            },
        }
    }

    pub fn path(&self) -> String {
        self.kind.path(self.n)
    }

    fn fader_addr(&self) -> String {
        match self.kind {
            Kind::Dca => format!("{}/fader", self.path()),
            _ => format!("{}/mix/fader", self.path()),
        }
    }
    fn on_addr(&self) -> String {
        match self.kind {
            Kind::Dca => format!("{}/on", self.path()),
            _ => format!("{}/mix/on", self.path()),
        }
    }
    fn name_addr(&self) -> String {
        format!("{}/config/name", self.path())
    }
    fn pan_addr(&self) -> Option<String> {
        matches!(self.kind, Kind::Ch | Kind::AuxIn | Kind::Bus | Kind::Mtx)
            .then(|| format!("{}/mix/pan", self.path()))
    }
}

/// All strips of the console, as last read or set.
#[derive(Clone, Debug, PartialEq)]
pub struct Bank {
    pub strips: Vec<Strip>,
}

impl Default for Bank {
    fn default() -> Self {
        Self::x32()
    }
}

impl Bank {
    pub fn x32() -> Self {
        let mut strips = Vec::new();
        for k in Kind::ALL {
            for n in 1..=k.count() {
                strips.push(Strip::new(k, n));
            }
        }
        Self { strips }
    }

    pub fn of(&self, kind: Kind) -> impl Iterator<Item = &Strip> {
        self.strips.iter().filter(move |s| s.kind == kind)
    }

    pub fn find_mut(&mut self, kind: Kind, n: usize) -> Option<&mut Strip> {
        self.strips.iter_mut().find(|s| s.kind == kind && s.n == n)
    }

    /// Keep-alive: the console streams changes for about 10 s after each one.
    pub fn keepalive() -> Message {
        Message::new("/xremote", vec![])
    }

    /// Queries that make the console report every strip (empty-argument
    /// messages are reads).
    pub fn read_all(&self) -> Vec<Message> {
        let mut v = Vec::new();
        for s in &self.strips {
            v.push(Message::new(s.fader_addr(), vec![]));
            v.push(Message::new(s.on_addr(), vec![]));
            v.push(Message::new(s.name_addr(), vec![]));
            if let Some(p) = s.pan_addr() {
                v.push(Message::new(p, vec![]));
            }
        }
        v
    }

    /// Queries for the processing of every strip (a few hundred datagrams).
    pub fn read_processing(&self) -> Vec<Message> {
        let mut v = Vec::new();
        for s in &self.strips {
            for (what, _) in s.proc.params() {
                if s.kind.supports(&what)
                    && let Some((tail, _)) = proc::to_wire(&what, 0.0)
                {
                    v.push(Message::new(format!("{}/{tail}", s.path()), vec![]));
                }
            }
        }
        v
    }

    /// Set one processing value (natural units, see [`Proc::put`]) and return the
    /// message for the console, if it has an address for it. `Err` for a key this
    /// kind of strip does not have, or a strip that does not exist.
    pub fn set_param(
        &mut self,
        kind: Kind,
        n: usize,
        what: &str,
        value: f32,
    ) -> Result<Option<Message>, &'static str> {
        if !kind.supports(what) {
            return Err("unsupported");
        }
        let s = self.find_mut(kind, n).ok_or("no such strip")?;
        if !s.proc.put(what, value) {
            return Err("unknown");
        }
        let v = s.proc.get(what).unwrap_or(value);
        Ok(proc::to_wire(what, v)
            .map(|(tail, arg)| Message::new(format!("{}/{tail}", s.path()), vec![arg])))
    }

    /// Set a fader locally and return the message for the console.
    pub fn set_fader(&mut self, kind: Kind, n: usize, level: f32) -> Option<Message> {
        let level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let s = self.find_mut(kind, n)?;
        s.fader = level;
        Some(Message::new(s.fader_addr(), vec![Arg::Float(level)]))
    }

    /// `muted = true` closes the channel.
    pub fn set_muted(&mut self, kind: Kind, n: usize, muted: bool) -> Option<Message> {
        let s = self.find_mut(kind, n)?;
        s.on = !muted;
        Some(Message::new(s.on_addr(), vec![Arg::Int(i32::from(!muted))]))
    }

    pub fn set_pan(&mut self, kind: Kind, n: usize, pan: f32) -> Option<Message> {
        let pan = if pan.is_finite() {
            pan.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let s = self.find_mut(kind, n)?;
        let addr = s.pan_addr()?;
        s.pan = pan;
        Some(Message::new(addr, vec![Arg::Float(pan)]))
    }

    /// Apply a message the console sent. Returns true when a strip changed.
    /// Unknown addresses are ignored (consoles send much more than we model).
    pub fn apply(&mut self, m: &Message) -> bool {
        let parts: Vec<&str> = m.address.trim_matches('/').split('/').collect();
        let (kind, n, rest): (Kind, usize, &[&str]) = match parts.as_slice() {
            ["main", which, rest @ ..] => (Kind::Main, usize::from(*which == "m") + 1, rest),
            [k, num, rest @ ..] => {
                let Some(kind) = Kind::ALL.into_iter().find(|x| x.code() == *k) else {
                    return false;
                };
                let Ok(n) = num.parse::<usize>() else {
                    return false;
                };
                (kind, n, rest)
            }
            _ => return false,
        };
        let Some(s) = self.find_mut(kind, n) else {
            return false;
        };
        match (rest, m.args.first()) {
            (["mix", "fader"] | ["fader"], Some(Arg::Float(f))) if f.is_finite() => {
                s.fader = f.clamp(0.0, 1.0);
            }
            (["mix", "on"] | ["on"], Some(Arg::Int(i))) => s.on = *i != 0,
            (["mix", "pan"], Some(Arg::Float(f))) if f.is_finite() => s.pan = f.clamp(0.0, 1.0),
            (["config", "name"], Some(Arg::Str(t))) => {
                s.name = if t.is_empty() {
                    kind.default_name(n)
                } else {
                    t.clone()
                };
            }
            (tail, Some(arg)) => {
                let Some((what, v)) = proc::from_wire(tail, arg) else {
                    return false;
                };
                if !kind.supports(&what) {
                    return false;
                }
                s.proc.put(&what, v);
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x32_has_the_documented_strip_counts() {
        let b = Bank::x32();
        assert_eq!(b.of(Kind::Ch).count(), 32);
        assert_eq!(b.strips.len(), 32 + 8 + 16 + 6 + 2 + 8);
    }

    #[test]
    fn addresses_follow_the_console() {
        assert_eq!(Kind::Ch.path(1), "/ch/01");
        assert_eq!(Kind::Bus.path(12), "/bus/12");
        assert_eq!(Kind::Main.path(1), "/main/st");
        assert_eq!(Kind::Main.path(2), "/main/m");
        assert_eq!(Kind::Dca.path(3), "/dca/3");
    }

    #[test]
    fn setters_build_the_right_messages() {
        let mut b = Bank::x32();
        let m = b.set_fader(Kind::Ch, 5, 0.75).unwrap();
        assert_eq!(m.address, "/ch/05/mix/fader");
        assert_eq!(m.args, vec![Arg::Float(0.75)]);
        let m = b.set_muted(Kind::Dca, 2, true).unwrap();
        assert_eq!(m.address, "/dca/2/on");
        assert_eq!(m.args, vec![Arg::Int(0)]);
        assert!(b.set_pan(Kind::Dca, 2, 0.1).is_none());
        assert!(b.set_fader(Kind::Ch, 99, 0.5).is_none());
        let m = b.set_fader(Kind::Ch, 1, f32::NAN).unwrap();
        assert_eq!(m.args, vec![Arg::Float(0.0)]);
    }

    #[test]
    fn console_replies_update_strips() {
        let mut b = Bank::x32();
        assert!(b.apply(&Message::new("/ch/03/mix/fader", vec![Arg::Float(0.5)])));
        assert!(b.apply(&Message::new("/ch/03/mix/on", vec![Arg::Int(1)])));
        assert!(b.apply(&Message::new(
            "/ch/03/config/name",
            vec![Arg::Str("Kick".into())]
        )));
        assert!(b.apply(&Message::new("/main/st/mix/fader", vec![Arg::Float(0.75)])));
        assert!(b.apply(&Message::new("/dca/1/fader", vec![Arg::Float(0.6)])));
        let s = b.of(Kind::Ch).nth(2).unwrap();
        assert_eq!((s.fader, s.on, s.name.as_str()), (0.5, true, "Kick"));
        assert_eq!(b.of(Kind::Main).next().unwrap().fader, 0.75);
        assert_eq!(b.of(Kind::Dca).next().unwrap().fader, 0.6);
    }

    #[test]
    fn unknown_or_bad_replies_change_nothing() {
        let mut b = Bank::x32();
        let before = b.clone();
        for m in [
            Message::new("/ch/99/mix/fader", vec![Arg::Float(0.5)]),
            Message::new("/ch/01/preamp/bogus", vec![Arg::Float(0.5)]),
            Message::new("/ch/01/mix/fader", vec![Arg::Float(f32::NAN)]),
            Message::new("/ch/01/mix/fader", vec![]),
            Message::new("/info", vec![]),
            Message::new("/ch/xx/mix/on", vec![Arg::Int(1)]),
        ] {
            assert!(!b.apply(&m), "{m:?}");
        }
        assert_eq!(b, before);
    }

    #[test]
    fn processing_is_set_and_read_by_kind() {
        let mut b = Bank::x32();
        let m = b.set_param(Kind::Ch, 3, "gain", 6.0).unwrap().unwrap();
        assert_eq!(m.address, "/ch/03/preamp/trim");
        assert_eq!(m.args, vec![Arg::Float(0.666_666_7)]);
        let m = b.set_param(Kind::Bus, 2, "eq.2.g", 3.0).unwrap().unwrap();
        assert_eq!(m.address, "/bus/02/eq/2/g");
        let m = b.set_param(Kind::Ch, 1, "send.4", 0.5).unwrap().unwrap();
        assert_eq!(m.address, "/ch/01/mix/04/level");
        // Phantom and solo are local only.
        assert!(b.set_param(Kind::Ch, 1, "phantom", 1.0).unwrap().is_none());
        assert!(b.of(Kind::Ch).next().unwrap().proc.phantom);
        // A bus has no preamp, a DCA no EQ.
        assert!(b.set_param(Kind::Bus, 1, "gain", 1.0).is_err());
        assert!(b.set_param(Kind::Dca, 1, "eq_on", 1.0).is_err());
        assert!(b.set_param(Kind::Ch, 99, "gain", 1.0).is_err());
        assert!(b.set_param(Kind::Ch, 1, "bogus", 1.0).is_err());
    }

    #[test]
    fn console_replies_update_processing() {
        let mut b = Bank::x32();
        assert!(b.apply(&Message::new("/ch/02/preamp/trim", vec![Arg::Float(1.0)])));
        assert!(b.apply(&Message::new("/ch/02/eq/on", vec![Arg::Int(1)])));
        assert!(b.apply(&Message::new("/ch/02/dyn/ratio", vec![Arg::Int(6)])));
        assert!(b.apply(&Message::new("/ch/02/mix/05/level", vec![Arg::Float(0.75)])));
        let p = &b.of(Kind::Ch).nth(1).unwrap().proc;
        assert_eq!(p.gain_db, 18.0);
        assert!(p.eq_on);
        assert_eq!(p.dynamics.ratio, 4.0);
        assert_eq!(p.sends[4], 0.75);
        // A bus does not take a gate or a preamp reply.
        assert!(!b.apply(&Message::new("/bus/01/gate/on", vec![Arg::Int(1)])));
        assert!(!b.apply(&Message::new("/bus/01/preamp/trim", vec![Arg::Float(0.5)])));
    }

    #[test]
    fn processing_reads_only_ask_for_what_a_strip_has() {
        let q = Bank::x32().read_processing();
        assert!(q.iter().all(|m| m.args.is_empty()));
        assert!(q.iter().any(|m| m.address == "/ch/32/gate/thr"));
        assert!(q.iter().any(|m| m.address == "/main/st/dyn/on"));
        assert!(
            q.iter()
                .all(|m| !m.address.starts_with("/dca") || m.address.ends_with("/config/color"))
        );
        assert!(
            !q.iter()
                .any(|m| m.address.starts_with("/bus") && m.address.contains("/preamp/"))
        );
    }

    #[test]
    fn read_all_asks_for_every_strip() {
        let b = Bank::x32();
        let q = b.read_all();
        assert!(q.iter().all(|m| m.args.is_empty()));
        assert!(q.iter().any(|m| m.address == "/ch/32/config/name"));
        assert!(q.iter().any(|m| m.address == "/dca/8/fader"));
        assert!(
            !q.iter()
                .any(|m| m.address.starts_with("/dca") && m.address.ends_with("pan"))
        );
    }
}
