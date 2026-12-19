use std::process::Command;

/// `STAGEBAY_BUILD` = `<short commit> <commit date>` (or `dev` outside git),
/// shown in the window title so a user can tell which build is running.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let s = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !s.is_empty()).then_some(s)
}

fn main() {
    let sha = git(&["rev-parse", "--short=7", "HEAD"]);
    let date = git(&["show", "-s", "--format=%cs", "HEAD"]);
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some();
    let build = match (sha, date) {
        (Some(s), Some(d)) => format!("{s}{} {d}", if dirty { "+" } else { "" }),
        _ => "dev".to_string(),
    };
    println!("cargo:rustc-env=STAGEBAY_BUILD={build}");
    println!("cargo:rerun-if-changed=../../../.git/HEAD");
    println!("cargo:rerun-if-changed=../../../.git/index");
    tauri_build::build()
}
