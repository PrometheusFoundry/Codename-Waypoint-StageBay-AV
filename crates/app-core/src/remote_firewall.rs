//! Windows Firewall rule for the speaker remote. The operator clicks a button;
//! Windows then shows its own administrator prompt. Nothing here runs by
//! itself, and the rule it adds is narrow: inbound TCP to this program only,
//! from the local subnet only. Other systems need no rule and get `Unsupported`.

use std::process::Command;

/// The rule's name, so it can be found and removed again.
pub const RULE_NAME: &str = "StageBay speaker remote";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The rule exists for this program.
    Allowed,
    /// No rule for this program (or the rule points at another program).
    Missing,
    /// Not Windows: no rule is needed.
    Unsupported,
}

impl Status {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Allowed => "allowed",
            Self::Missing => "missing",
            Self::Unsupported => "unsupported",
        }
    }
}

/// Arguments of `netsh` that add the rule. `None` if the path holds a
/// character that could break out of the quoting.
#[must_use]
pub fn add_args(exe: &str) -> Option<String> {
    if exe.is_empty() || exe.contains(['"', '\'', '\n', '\r', '`', '$']) {
        return None;
    }
    Some(format!(
        "advfirewall firewall add rule name=\"{RULE_NAME}\" dir=in action=allow protocol=TCP \
         program=\"{exe}\" remoteip=LocalSubnet enable=yes"
    ))
}

/// Arguments of `netsh` that remove the rule (by its name only).
#[must_use]
pub fn delete_args() -> String {
    format!("advfirewall firewall delete rule name=\"{RULE_NAME}\"")
}

/// Does `netsh ... show rule` output describe a rule for this program,
/// limited to the local subnet?
#[must_use]
pub fn rule_matches(output: &str, exe: &str) -> bool {
    let value = |key: &str| {
        output
            .lines()
            .find_map(|l| l.trim().strip_prefix(key))
            .map(|v| v.trim().to_string())
    };
    value("Program:").is_some_and(|p| p.eq_ignore_ascii_case(exe))
        && value("RemoteIP:").is_some_and(|r| r.eq_ignore_ascii_case("LocalSubnet"))
        && value("Enabled:").is_some_and(|e| e.eq_ignore_ascii_case("Yes"))
}

/// The command line (run by `cmd /c`) for an add or a remove. An add removes
/// any older rule of the same name first, so a moved program never leaves a
/// stale one behind. `None` when the path cannot be quoted safely.
#[must_use]
pub fn command_line(add: bool, exe: &str) -> Option<String> {
    if add {
        Some(format!("netsh {} & netsh {}", delete_args(), add_args(exe)?))
    } else {
        Some(format!("netsh {}", delete_args()))
    }
}

/// The PowerShell command that runs `line` after Windows asks the operator
/// for permission.
#[must_use]
pub fn elevated_command(line: &str) -> String {
    format!(
        "Start-Process -FilePath cmd -ArgumentList '/c {}' -Verb RunAs -Wait -WindowStyle Hidden",
        line.replace('\'', "''")
    )
}

#[cfg(windows)]
fn this_program() -> Result<String, String> {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
fn run_elevated(args: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &elevated_command(args)])
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err("Windows a refus\u{e9} ou annul\u{e9} la demande d\u{2019}administrateur.".into())
    }
}

/// Is the rule in place for this program? Needs no administrator rights.
#[must_use]
pub fn status() -> Status {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let Ok(exe) = this_program() else {
            return Status::Missing;
        };
        let shown = Command::new("netsh")
            .args(["advfirewall", "firewall", "show", "rule", &format!("name={RULE_NAME}"), "verbose"])
            .creation_flags(0x0800_0000)
            .output();
        match shown {
            Ok(o) if o.status.success() && rule_matches(&String::from_utf8_lossy(&o.stdout), &exe) => {
                Status::Allowed
            }
            _ => Status::Missing,
        }
    }
    #[cfg(not(windows))]
    {
        Status::Unsupported
    }
}

/// Add the rule (`add`) or remove it. Only called from the operator's click.
pub fn set(add: bool) -> Result<Status, String> {
    #[cfg(windows)]
    {
        let line = command_line(add, &this_program()?)
            .ok_or("chemin du programme non pris en charge")?;
        run_elevated(&line).map(|()| status())
    }
    #[cfg(not(windows))]
    {
        let _ = add;
        Ok(Status::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Program Files\StageBay\stagebay.exe";

    #[test]
    fn rule_is_local_subnet_and_this_program_only() {
        let a = add_args(EXE).unwrap();
        assert!(a.contains("remoteip=LocalSubnet"));
        assert!(a.contains("protocol=TCP"));
        assert!(a.contains("dir=in"));
        assert!(a.contains(&format!("program=\"{EXE}\"")));
        assert!(!a.contains("any"));
    }

    #[test]
    fn unsafe_paths_are_refused() {
        for bad in ["", "C:\\a\"b.exe", "C:\\a'b.exe", "C:\\a$b.exe", "C:\\a`b.exe"] {
            assert!(add_args(bad).is_none(), "{bad}");
            assert!(command_line(true, bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn remove_touches_only_the_named_rule() {
        let l = command_line(false, EXE).unwrap();
        assert_eq!(l, format!("netsh advfirewall firewall delete rule name=\"{RULE_NAME}\""));
    }

    #[test]
    fn add_replaces_an_older_rule_in_one_prompt() {
        let l = command_line(true, EXE).unwrap();
        assert!(l.starts_with("netsh advfirewall firewall delete rule"));
        assert!(l.contains(" & netsh advfirewall firewall add rule"));
        assert!(elevated_command(&l).contains("-Verb RunAs"));
    }

    #[test]
    fn single_quotes_are_doubled_for_powershell() {
        assert!(elevated_command("a'b").contains("a''b"));
    }

    #[test]
    fn show_output_is_read() {
        let out = format!(
            "Rule Name:   {RULE_NAME}\nEnabled:     Yes\nProgram:     c:\\program files\\stagebay\\stagebay.exe\nRemoteIP:    LocalSubnet\n"
        );
        assert!(rule_matches(&out, EXE));
        assert!(!rule_matches(&out, r"C:\other.exe"));
        assert!(!rule_matches(&out.replace("LocalSubnet", "Any"), EXE));
        assert!(!rule_matches(&out.replace("Yes", "No"), EXE));
        assert!(!rule_matches("", EXE));
    }

    #[cfg(not(windows))]
    #[test]
    fn other_systems_need_no_rule() {
        assert_eq!(status(), Status::Unsupported);
        assert_eq!(set(true), Ok(Status::Unsupported));
    }
}
