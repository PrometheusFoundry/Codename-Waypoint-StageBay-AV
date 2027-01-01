//! Document stamps (ideas phase 4, slice S1). Pure: no I/O, no clock.
//!
//! A generated document carries a revision letter. The revision only moves
//! when the data the document is built from has changed since the last time it
//! was generated, so printing the same data twice never invents a revision. A
//! document is *stale* when its source data no longer matches the data of its
//! latest stamp.

/// Revision number to letters: 1 = A ... 26 = Z, 27 = AA, 28 = AB. 0 is "-"
/// (never generated).
pub fn revision_label(n: u32) -> String {
    if n == 0 {
        return "-".to_string();
    }
    let mut n = n;
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(b'A' + (n % 26) as u8);
        n /= 26;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// Revision to use now: the latest one when the source is unchanged, the next
/// one otherwise, 1 for a document never generated.
pub fn next_revision(latest: Option<(u32, &str)>, source_hash: &str) -> u32 {
    match latest {
        None => 1,
        Some((rev, hash)) if hash == source_hash => rev,
        Some((rev, _)) => rev.saturating_add(1),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocState {
    NeverGenerated,
    /// Latest revision still matches the source data.
    Current {
        revision: u32,
    },
    /// The source changed after this revision was generated.
    Stale {
        revision: u32,
    },
}

pub fn doc_state(latest: Option<(u32, &str)>, source_hash: &str) -> DocState {
    match latest {
        None => DocState::NeverGenerated,
        Some((revision, hash)) if hash == source_hash => DocState::Current { revision },
        Some((revision, _)) => DocState::Stale { revision },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_run_a_to_z_then_aa() {
        assert_eq!(revision_label(0), "-");
        assert_eq!(revision_label(1), "A");
        assert_eq!(revision_label(26), "Z");
        assert_eq!(revision_label(27), "AA");
        assert_eq!(revision_label(28), "AB");
        assert_eq!(revision_label(52), "AZ");
        assert_eq!(revision_label(53), "BA");
    }

    #[test]
    fn revision_moves_only_when_the_source_changes() {
        assert_eq!(next_revision(None, "h1"), 1);
        assert_eq!(next_revision(Some((1, "h1")), "h1"), 1);
        assert_eq!(next_revision(Some((1, "h1")), "h2"), 2);
    }

    #[test]
    fn state_is_stale_only_after_a_change() {
        assert_eq!(doc_state(None, "h"), DocState::NeverGenerated);
        assert_eq!(
            doc_state(Some((2, "h")), "h"),
            DocState::Current { revision: 2 }
        );
        assert_eq!(
            doc_state(Some((2, "h")), "x"),
            DocState::Stale { revision: 2 }
        );
    }
}
