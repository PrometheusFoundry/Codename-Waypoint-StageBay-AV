//! A panic leaves a trace in the crash log, and a job in flight leaves a marker that the next
//! start reports. One test only: the panic hook is process-wide.

use cablepath_app_core::diag::{self, Activity};

#[test]
fn a_panic_is_logged_with_the_job_that_was_running() {
    let dir = std::env::temp_dir().join(format!("sb-diag-panic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    diag::install(dir.clone());

    let job = Activity::begin("read_drawing", "synthetic.dwg, 88 Mo");
    assert!(dir.join(diag::ACTIVITY_FILE).exists());
    let r = std::thread::Builder::new()
        .name("worker-x".into())
        .spawn(|| panic!("reader exploded"))
        .unwrap()
        .join();
    assert!(r.is_err());
    let log = std::fs::read_to_string(dir.join(diag::CRASH_LOG)).unwrap();
    assert!(log.contains("PANIC in thread \"worker-x\""), "{log}");
    assert!(log.contains("reader exploded") && log.contains("read_drawing"), "{log}");

    // Finished job: marker gone. A killed process would have left it.
    drop(job);
    assert!(!dir.join(diag::ACTIVITY_FILE).exists());
    let _ = std::fs::remove_dir_all(&dir);
}
