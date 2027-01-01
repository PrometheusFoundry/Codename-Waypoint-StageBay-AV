//! Route type of a traced route (migration 51, ADR-0022): how the cable
//! travels. Display and reporting only: no length depends on it. `None` =
//! not set, which never blocks a cable.

use crate::StoreError;

/// The fixed keys. `other:<text>` carries a free-text type.
pub const ROUTE_TYPES: [&str; 4] = ["tray", "conduit", "rack_to_rack", "room_to_room"];

const OTHER_MAX_CHARS: usize = 40;

/// Validate and normalise a route type. `""` and `None` both mean "not set".
/// Known keys are lowercased; `other:<text>` keeps the text trimmed
/// (1 to 40 characters, no control characters).
pub fn check_route_type(value: Option<&str>) -> Result<Option<String>, StoreError> {
    let v = match value.map(str::trim) {
        None | Some("") => return Ok(None),
        Some(v) => v,
    };
    let lower = v.to_ascii_lowercase();
    if ROUTE_TYPES.contains(&lower.as_str()) {
        return Ok(Some(lower));
    }
    if let Some(text) = v
        .strip_prefix("other:")
        .or_else(|| v.strip_prefix("Other:"))
    {
        let text = text.trim();
        if text.is_empty()
            || text.chars().count() > OTHER_MAX_CHARS
            || text.chars().any(char::is_control)
        {
            return Err(StoreError::Corrupt(
                "type de parcours « autre » : 1 à 40 caractères".into(),
            ));
        }
        return Ok(Some(format!("other:{text}")));
    }
    Err(StoreError::Corrupt(format!(
        "type de parcours inconnu : {v}"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_and_normalises() {
        assert_eq!(check_route_type(None).unwrap(), None);
        assert_eq!(check_route_type(Some("  ")).unwrap(), None);
        assert_eq!(
            check_route_type(Some("Tray")).unwrap().as_deref(),
            Some("tray")
        );
        assert_eq!(
            check_route_type(Some("other: Plafond "))
                .unwrap()
                .as_deref(),
            Some("other:Plafond")
        );
        assert!(check_route_type(Some("other:")).is_err());
        assert!(check_route_type(Some(&format!("other:{}", "x".repeat(41)))).is_err());
        assert!(check_route_type(Some("pipe")).is_err());
    }
}
