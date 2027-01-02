//! Cable ID rule (migration 52, ADR-0022): an optional project pattern such
//! as `{DEPT}-{TYPE}-{nnn}` (`AUD-XLR-001`), with one counter per rendered
//! prefix. The counter is a high-water mark: a number is never issued twice,
//! even after its cable is deleted. An empty pattern keeps the old `C-nnn`
//! ids. Issued ids are never rewritten when the pattern changes.

use crate::{ProjectStore, StoreError};
use rusqlite::params;

const MAX_PATTERN_CHARS: usize = 40;

/// Check a pattern: empty (off) or text containing `{nnn}` exactly once, with
/// only letters, digits, `-`, `_`, `.` and the tokens `{DEPT}`, `{TYPE}`.
pub fn check_pattern(p: &str) -> Result<String, StoreError> {
    let p = p.trim();
    if p.is_empty() {
        return Ok(String::new());
    }
    let bad = |m: &str| StoreError::Corrupt(format!("règle d'identifiant : {m}"));
    if p.chars().count() > MAX_PATTERN_CHARS {
        return Err(bad("40 caractères au plus"));
    }
    if p.matches("{nnn}").count() != 1 {
        return Err(bad("« {nnn} » doit apparaître une seule fois"));
    }
    if p.split_once("{nnn}")
        .is_some_and(|(_, tail)| tail.contains('{'))
    {
        return Err(bad("après {nnn}, du texte simple seulement"));
    }
    let rest = p
        .replace("{nnn}", "")
        .replace("{DEPT}", "")
        .replace("{TYPE}", "");
    if !rest
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(bad(
            "lettres, chiffres, - _ . et {DEPT} {TYPE} {nnn} seulement",
        ));
    }
    Ok(p.to_string())
}

/// Upper-case ASCII letters and digits of `s`, at most `max` characters.
pub fn code_of(s: &str, max: usize) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .take(max)
        .collect()
}

/// The text before the number: `AUD-XLR-` for `{DEPT}-{TYPE}-{nnn}`.
/// `None` when the pattern needs a code that is empty (no department or type).
pub fn prefix_of(pattern: &str, dept: Option<&str>, ty: Option<&str>) -> Option<String> {
    let dept = dept.map(|d| code_of(d, 3)).filter(|c| !c.is_empty());
    let ty = ty.map(|t| code_of(t, 6)).filter(|c| !c.is_empty());
    let mut out = pattern.to_string();
    if out.contains("{DEPT}") {
        out = out.replace("{DEPT}", &dept?);
    }
    if out.contains("{TYPE}") {
        out = out.replace("{TYPE}", &ty?);
    }
    // Only the text before the number: `render` adds the text after it.
    Some(
        out.split_once("{nnn}")
            .map_or(out.clone(), |(head, _)| head.to_string()),
    )
}

/// The id for number `n` after `prefix` (3 digits at least).
pub fn render(pattern: &str, prefix: &str, n: u32) -> String {
    let (head, tail) = pattern.split_once("{nnn}").unwrap_or((pattern, ""));
    let _ = head;
    format!("{prefix}{n:03}{tail}")
}

impl ProjectStore {
    /// The project's pattern; empty = off (`C-nnn`).
    pub fn cable_id_pattern(&self) -> Result<String, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT pattern FROM cable_id_rule WHERE id = 1", [], |r| {
                r.get(0)
            })?)
    }

    pub fn set_cable_id_pattern(&mut self, pattern: &str) -> Result<String, StoreError> {
        let p = check_pattern(pattern)?;
        self.conn
            .execute("UPDATE cable_id_rule SET pattern = ?1 WHERE id = 1", [&p])?;
        Ok(p)
    }

    /// Issue the next number for `prefix`: above the stored high-water mark
    /// and above `floor` (the highest number already in use with that
    /// prefix). One transaction; never returns a number twice.
    pub fn issue_cable_number(&mut self, prefix: &str, floor: u32) -> Result<u32, StoreError> {
        let tx = self.conn.transaction()?;
        let last: i64 = tx
            .query_row(
                "SELECT last FROM cable_id_counter WHERE prefix = ?1",
                [prefix],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let n = (last.max(i64::from(floor)) + 1) as u32;
        tx.execute(
            "INSERT INTO cable_id_counter (prefix, last) VALUES (?1, ?2)
             ON CONFLICT(prefix) DO UPDATE SET last = excluded.last",
            params![prefix, i64::from(n)],
        )?;
        tx.commit()?;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_rules() {
        assert_eq!(check_pattern("").unwrap(), "");
        assert_eq!(
            check_pattern(" {DEPT}-{TYPE}-{nnn} ").unwrap(),
            "{DEPT}-{TYPE}-{nnn}"
        );
        assert!(check_pattern("{DEPT}-{TYPE}").is_err());
        assert!(check_pattern("{nnn}{nnn}").is_err());
        assert!(check_pattern("A B-{nnn}").is_err());
        assert!(check_pattern("{DEPT}/{nnn}").is_err());
        assert!(check_pattern(&format!("{}{{nnn}}", "A".repeat(40))).is_err());
    }

    #[test]
    fn text_after_the_number_is_written_once() {
        let p = "{DEPT}-{nnn}X";
        let prefix = prefix_of(p, Some("audio"), None).unwrap();
        assert_eq!(prefix, "AUD-");
        assert_eq!(render(p, &prefix, 1), "AUD-001X");
        // A token after the number would stay unexpanded: refused.
        assert!(check_pattern("{nnn}-{DEPT}").is_err());
        assert_eq!(check_pattern("{DEPT}-{nnn}X").unwrap(), "{DEPT}-{nnn}X");
    }

    #[test]
    fn audio_xlr_example() {
        let p = "{DEPT}-{TYPE}-{nnn}";
        let prefix = prefix_of(p, Some("audio"), Some("XLR")).unwrap();
        assert_eq!(prefix, "AUD-XLR-");
        assert_eq!(render(p, &prefix, 1), "AUD-XLR-001");
        assert_eq!(render(p, &prefix, 1000), "AUD-XLR-1000");
        assert_eq!(prefix_of(p, None, Some("XLR")), None);
        assert_eq!(prefix_of(p, Some("audio"), None), None);
        assert_eq!(
            prefix_of("{TYPE}-{nnn}", None, Some("Cat 6a")).unwrap(),
            "CAT6A-"
        );
    }
}
