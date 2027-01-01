//! Command states and the command ledger (ADR-0020, slice 2, pure core).
//!
//! One record per command, one honest state. "Sent" means bytes left StageBay;
//! only "Acknowledged" means the device proved it acted. No clock, no I/O:
//! time comes in as an argument.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CommandState {
    #[default]
    Planned,
    Ready,
    Triggered,
    Sent,
    Acknowledged,
    Failed,
    Unknown,
}

impl CommandState {
    /// Only this state counts as confirmed.
    pub fn is_confirmed(self) -> bool {
        self == Self::Acknowledged
    }

    /// The state cannot move forward by itself any more.
    pub fn is_final(self) -> bool {
        matches!(self, Self::Acknowledged | Self::Failed | Self::Unknown)
    }

    fn rank(self) -> u8 {
        match self {
            Self::Planned => 0,
            Self::Ready => 1,
            Self::Triggered => 2,
            Self::Sent => 3,
            Self::Acknowledged | Self::Failed => 4,
            Self::Unknown => 5,
        }
    }

    /// Transitions are one way. Failed may follow any earlier state; Unknown
    /// follows Sent or Acknowledged (lost track); nothing leaves Failed.
    pub fn can_become(self, next: Self) -> bool {
        match (self, next) {
            (Self::Failed, _) => false,
            (Self::Unknown, _) => false,
            (Self::Acknowledged, Self::Unknown) => true,
            (Self::Acknowledged, _) => false,
            (Self::Sent, Self::Unknown) => true,
            (_, Self::Unknown) => false,
            (_, Self::Failed) => true,
            (a, b) => b.rank() > a.rank(),
        }
    }

    /// Short French label for the UI; Sent never reads as done.
    pub fn label(self, can_acknowledge: bool) -> &'static str {
        match self {
            Self::Planned => "Prévu",
            Self::Ready => "Prêt",
            Self::Triggered => "Déclenché",
            Self::Sent if can_acknowledge => "Envoyé, en attente de réponse",
            Self::Sent => "Envoyé, non confirmé",
            Self::Acknowledged => "Confirmé",
            Self::Failed => "Échec",
            Self::Unknown => "Inconnu",
        }
    }
}

/// One command and how far it got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub id: u32,
    pub cue_id: u32,
    /// Adapter name, for display only.
    pub adapter: String,
    /// Whether this adapter can ever prove delivery.
    pub can_acknowledge: bool,
    pub state: CommandState,
    /// Why it failed or became unknown.
    pub reason: Option<String>,
    /// Time of the last state change, ms, as given by the caller.
    pub at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveError {
    NoSuchCommand,
    /// From, to: a move the one-way rule refuses.
    NotAllowed(CommandState, CommandState),
    /// An adapter with no reply channel may not claim Acknowledged.
    CannotAcknowledge,
    /// Failed and Unknown need a reason.
    ReasonRequired,
}

#[derive(Clone, Debug, Default)]
pub struct Ledger {
    records: Vec<Record>,
    next_id: u32,
}

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn records(&self) -> &[Record] {
        &self.records
    }

    pub fn get(&self, id: u32) -> Option<&Record> {
        self.records.iter().find(|r| r.id == id)
    }

    /// A new command, Planned. A retry is a new command, never a rewrite.
    pub fn plan(&mut self, cue_id: u32, adapter: &str, can_acknowledge: bool, at_ms: i64) -> u32 {
        self.next_id += 1;
        self.records.push(Record {
            id: self.next_id,
            cue_id,
            adapter: adapter.to_string(),
            can_acknowledge,
            state: CommandState::Planned,
            reason: None,
            at_ms,
        });
        self.next_id
    }

    pub fn advance(
        &mut self,
        id: u32,
        next: CommandState,
        reason: Option<&str>,
        at_ms: i64,
    ) -> Result<(), MoveError> {
        let r = self
            .records
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or(MoveError::NoSuchCommand)?;
        if !r.state.can_become(next) {
            return Err(MoveError::NotAllowed(r.state, next));
        }
        if next == CommandState::Acknowledged && !r.can_acknowledge {
            return Err(MoveError::CannotAcknowledge);
        }
        let reason = reason.map(str::trim).filter(|s| !s.is_empty());
        if matches!(next, CommandState::Failed | CommandState::Unknown) && reason.is_none() {
            return Err(MoveError::ReasonRequired);
        }
        r.state = next;
        r.reason = reason.map(str::to_string);
        r.at_ms = at_ms;
        Ok(())
    }

    /// Commands of one cue that are not confirmed (Failed and Unknown included).
    pub fn unconfirmed(&self, cue_id: u32) -> Vec<&Record> {
        self.records
            .iter()
            .filter(|r| r.cue_id == cue_id && !r.state.is_confirmed())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::CommandState::*;
    use super::*;

    fn at(l: &mut Ledger, ack: bool) -> u32 {
        l.plan(7, "osc", ack, 0)
    }

    #[test]
    fn walks_forward_to_acknowledged() {
        let mut l = Ledger::new();
        let id = at(&mut l, true);
        for (s, t) in [(Ready, 1), (Triggered, 2), (Sent, 3), (Acknowledged, 4)] {
            l.advance(id, s, None, t).unwrap();
        }
        assert!(l.get(id).unwrap().state.is_confirmed());
        assert_eq!(l.get(id).unwrap().at_ms, 4);
    }

    #[test]
    fn sent_with_no_reply_channel_cannot_be_confirmed() {
        let mut l = Ledger::new();
        let id = at(&mut l, false);
        for s in [Ready, Triggered, Sent] {
            l.advance(id, s, None, 1).unwrap();
        }
        assert_eq!(
            l.advance(id, Acknowledged, None, 2),
            Err(MoveError::CannotAcknowledge)
        );
        assert_eq!(l.get(id).unwrap().state, Sent);
        assert_eq!(Sent.label(false), "Envoyé, non confirmé");
        assert_eq!(l.unconfirmed(7).len(), 1);
    }

    #[test]
    fn no_backward_or_skip_free_moves() {
        let mut l = Ledger::new();
        let id = at(&mut l, true);
        l.advance(id, Triggered, None, 1).unwrap();
        assert!(l.advance(id, Ready, None, 2).is_err());
        assert!(l.advance(id, Triggered, None, 2).is_err());
        // Unknown before anything was sent is refused.
        assert!(l.advance(id, Unknown, Some("x"), 2).is_err());
    }

    #[test]
    fn failed_needs_a_reason_and_is_final() {
        let mut l = Ledger::new();
        let id = at(&mut l, true);
        assert_eq!(
            l.advance(id, Failed, None, 1),
            Err(MoveError::ReasonRequired)
        );
        assert_eq!(
            l.advance(id, Failed, Some("  "), 1),
            Err(MoveError::ReasonRequired)
        );
        l.advance(id, Failed, Some("sortie désactivée"), 1).unwrap();
        assert_eq!(
            l.get(id).unwrap().reason.as_deref(),
            Some("sortie désactivée")
        );
        assert!(l.advance(id, Sent, None, 2).is_err());
    }

    #[test]
    fn unknown_follows_sent_or_acknowledged_only() {
        let mut l = Ledger::new();
        let a = at(&mut l, true);
        let b = at(&mut l, true);
        for id in [a, b] {
            for s in [Ready, Triggered, Sent] {
                l.advance(id, s, None, 1).unwrap();
            }
        }
        l.advance(a, Unknown, Some("adapter perdu"), 2).unwrap();
        l.advance(b, Acknowledged, None, 2).unwrap();
        l.advance(b, Unknown, Some("retour contredit"), 3).unwrap();
        assert!(l.advance(a, Acknowledged, None, 4).is_err());
    }

    #[test]
    fn retry_is_a_new_record() {
        let mut l = Ledger::new();
        let a = at(&mut l, true);
        l.advance(a, Failed, Some("hors ligne"), 1).unwrap();
        let b = at(&mut l, true);
        assert_ne!(a, b);
        assert_eq!(l.records().len(), 2);
        assert_eq!(l.get(a).unwrap().state, Failed);
        assert_eq!(l.advance(99, Ready, None, 1), Err(MoveError::NoSuchCommand));
    }
}
