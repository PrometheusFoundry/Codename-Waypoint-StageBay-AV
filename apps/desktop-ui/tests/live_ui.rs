use cablepath_desktop_ui::live_ui::*;
use cablepath_timing::{Cue, schedule};

fn slots() -> Vec<cablepath_timing::Slot> {
    let c = |n: &str, ms| Cue {
        name: n.into(),
        duration_ms: ms,
    };
    // 09:00:00 start: A 10 min, marker, B 5 min.
    schedule(
        9 * 3_600_000,
        &[c("A", 600_000), c("Marker", 0), c("B", 300_000)],
    )
}

#[test]
fn before_the_first_cue_nothing_runs_and_the_first_is_next() {
    let st = live_state(&slots(), 8 * 3_600_000 + 59 * 60_000);
    assert_eq!(st.current, None);
    assert_eq!(st.next, Some(0));
    assert_eq!(st.until_next, Some(60_000));
}

#[test]
fn during_a_cue_the_countdown_and_the_next_cue_follow() {
    let st = live_state(&slots(), 9 * 3_600_000 + 60_000);
    assert_eq!(st.current, Some((0, 540_000)));
    // The marker (0 ms) starts when A ends and counts as the next cue.
    assert_eq!(st.next, Some(1));
    assert_eq!(st.until_next, Some(540_000));
}

#[test]
fn after_the_last_cue_nothing_runs_and_nothing_is_next() {
    let st = live_state(&slots(), 10 * 3_600_000);
    assert_eq!(
        st,
        LiveState {
            current: None,
            next: None,
            until_next: None
        }
    );
}
