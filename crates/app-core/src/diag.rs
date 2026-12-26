//! Why the app went away: a crash log and an in-flight marker, both plain text files in the
//! app's log folder. Local only: nothing is sent anywhere.
//!
//! * A panic is appended to `stagebay-crash.log` with its place, thread and backtrace. Release
//!   builds have no console, so before this a panic left no trace at all.
//! * A heavy job (reading a big drawing) records itself in `stagebay-activity.txt` while it runs.
//!   A process the system kills (out of memory, a stack overflow, a task manager "End task")
//!   runs no code, so it cannot log itself. The next start finds the marker still there and
//!   writes "the last session ended during <job>" to the log, with the free memory at that time.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const CRASH_LOG: &str = "stagebay-crash.log";
pub const ACTIVITY_FILE: &str = "stagebay-activity.txt";
/// The log is cut to its newest half past this size.
const MAX_LOG_BYTES: u64 = 256 * 1024;

static DIR: OnceLock<PathBuf> = OnceLock::new();
static RUNNING: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());

/// Seconds since 1970 as `YYYY-MM-DD HH:MM:SSZ` (UTC).
pub fn utc_stamp(secs: u64) -> String {
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Civil date from a day count (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Appends one entry to the crash log of `dir` (created if needed). Never panics.
pub fn append_log(dir: &Path, text: &str) {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join(CRASH_LOG);
    if let Ok(meta) = std::fs::metadata(&path)
        && meta.len() > MAX_LOG_BYTES
        && let Ok(old) = std::fs::read(&path)
    {
        let keep = &old[old.len() / 2..];
        // Start at a line boundary.
        let from = keep.iter().position(|b| *b == b'\n').map_or(0, |i| i + 1);
        let _ = std::fs::write(&path, &keep[from..]);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] {text}", utc_stamp(now()));
    }
}

/// Fixes the log folder (once) and records a panic there from now on. Safe to call early
/// with a fallback folder; the first folder wins.
pub fn install(dir: PathBuf) {
    if DIR.set(dir).is_err() {
        return;
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(dir) = DIR.get() {
            let thread = std::thread::current();
            let place = info
                .location()
                .map_or("?".to_string(), |l| format!("{}:{}", l.file(), l.line()));
            let what = info.payload().downcast_ref::<&str>().map_or_else(
                || {
                    info.payload()
                        .downcast_ref::<String>()
                        .cloned()
                        .unwrap_or_else(|| "(no message)".to_string())
                },
                |s| (*s).to_string(),
            );
            let running = RUNNING
                .lock()
                .map(|r| {
                    r.iter()
                        .map(|(_, n)| n.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let trace = std::backtrace::Backtrace::force_capture();
            append_log(
                dir,
                &format!(
                    "PANIC in thread {:?} at {place}: {what}\n  running: [{running}]\n  free memory: {}\n{trace}",
                    thread.name().unwrap_or("?"),
                    crate::memory::describe()
                ),
            );
        }
        previous(info);
    }));
}

/// A heavy job in progress. The marker file is rewritten when it starts and when it ends; a
/// marker still on disk at the next start means the process died inside the job.
pub struct Activity {
    id: u64,
}

impl Activity {
    pub fn begin(name: &str, detail: &str) -> Activity {
        static NEXT: Mutex<u64> = Mutex::new(0);
        let id = {
            let mut n = NEXT.lock().unwrap_or_else(|e| e.into_inner());
            *n += 1;
            *n
        };
        let line = format!(
            "{} | {name} | {detail} | free memory {}",
            utc_stamp(now()),
            crate::memory::describe()
        );
        RUNNING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, line));
        write_marker();
        Activity { id }
    }
}

impl Drop for Activity {
    fn drop(&mut self) {
        RUNNING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(i, _)| *i != self.id);
        write_marker();
    }
}

fn write_marker() {
    let Some(dir) = DIR.get() else { return };
    let path = dir.join(ACTIVITY_FILE);
    let running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    if running.is_empty() {
        let _ = std::fs::remove_file(&path);
    } else {
        let _ = std::fs::create_dir_all(dir);
        let text: String = running.iter().map(|(_, l)| format!("{l}\n")).collect();
        let _ = std::fs::write(&path, text);
    }
}

/// At start: a marker left by a session that did not finish its job is written to the log
/// and removed. Returns the entries found (also for the caller to show).
pub fn report_previous_run(dir: &Path) -> Vec<String> {
    let path = dir.join(ACTIVITY_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let found: Vec<String> = text.lines().map(str::to_string).collect();
    if !found.is_empty() {
        append_log(
            dir,
            &format!(
                "PREVIOUS SESSION ENDED DURING A JOB (no panic recorded: the system ended the process, or it was closed during the job): {}",
                found.join(" || ")
            ),
        );
    }
    let _ = std::fs::remove_file(&path);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stamp_is_utc_iso() {
        assert_eq!(utc_stamp(0), "1970-01-01 00:00:00Z");
        assert_eq!(utc_stamp(1_782_000_000), "2026-06-21 00:00:00Z");
        assert_eq!(utc_stamp(951_782_400 + 86_399), "2000-02-29 23:59:59Z");
    }

    #[test]
    fn a_marker_left_behind_is_reported_once_and_removed() {
        let dir = std::env::temp_dir().join(format!("sb-diag-a-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(ACTIVITY_FILE),
            "t | open_dxf | big.dwg | free memory ?\n",
        )
        .unwrap();
        let found = report_previous_run(&dir);
        assert_eq!(found.len(), 1);
        let log = std::fs::read_to_string(dir.join(CRASH_LOG)).unwrap();
        assert!(log.contains("PREVIOUS SESSION ENDED DURING A JOB") && log.contains("open_dxf"));
        assert!(!dir.join(ACTIVITY_FILE).exists());
        assert!(report_previous_run(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_marker_means_a_clean_previous_run() {
        let dir = std::env::temp_dir().join(format!("sb-diag-b-{}", std::process::id()));
        assert!(report_previous_run(&dir).is_empty());
        assert!(!dir.join(CRASH_LOG).exists());
    }

    #[test]
    fn the_log_is_cut_to_its_newest_half_when_it_grows_too_large() {
        let dir = std::env::temp_dir().join(format!("sb-diag-c-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let big = "x".repeat(100) + "\n";
        std::fs::write(dir.join(CRASH_LOG), big.repeat(3_000)).unwrap();
        append_log(&dir, "NEWEST");
        let log = std::fs::read_to_string(dir.join(CRASH_LOG)).unwrap();
        assert!(log.len() < 200 * 1024 && log.contains("NEWEST"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
