//! Document stamps (ideas phase 4, slice S1; migration 49). Append-only log of
//! what each generated document was built from: a SHA-256 of its source text,
//! its revision, date, units and unresolved count. The store never reads a
//! clock: the caller passes `generated_at`.

use crate::{ProjectStore, StoreError};
use cablepath_showfile::docstamp::{DocState, doc_state, next_revision};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocStamp {
    pub doc: String,
    pub revision: u32,
    pub source_hash: String,
    pub generated_at: String,
    pub units: String,
    pub unresolved: u32,
}

/// Lower-case hex SHA-256 of the source text.
pub fn source_hash(source: &str) -> String {
    Sha256::digest(source.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl ProjectStore {
    /// Latest stamp of a document, `None` if it was never generated.
    pub fn latest_doc_stamp(&self, doc: &str) -> Result<Option<DocStamp>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT doc, revision, source_hash, generated_at, units, unresolved
                 FROM doc_stamp WHERE doc = ?1 ORDER BY revision DESC LIMIT 1",
                params![doc],
                |r| {
                    Ok(DocStamp {
                        doc: r.get(0)?,
                        revision: r.get(1)?,
                        source_hash: r.get(2)?,
                        generated_at: r.get(3)?,
                        units: r.get(4)?,
                        unresolved: r.get(5)?,
                    })
                },
            )
            .optional()?)
    }

    /// Record that `doc` was generated from `source`. Same source as the latest
    /// stamp keeps its revision (nothing new is logged); changed source adds
    /// the next revision. Returns the stamp to print.
    pub fn record_doc_generation(
        &mut self,
        doc: &str,
        source: &str,
        generated_at: &str,
        units: &str,
        unresolved: u32,
    ) -> Result<DocStamp, StoreError> {
        let hash = source_hash(source);
        let latest = self.latest_doc_stamp(doc)?;
        let rev = next_revision(
            latest
                .as_ref()
                .map(|s| (s.revision, s.source_hash.as_str())),
            &hash,
        );
        if let Some(s) = latest.filter(|s| s.revision == rev) {
            return Ok(s);
        }
        let stamp = DocStamp {
            doc: doc.to_string(),
            revision: rev,
            source_hash: hash,
            generated_at: generated_at.to_string(),
            units: units.to_string(),
            unresolved,
        };
        self.conn.execute(
            "INSERT INTO doc_stamp (doc, revision, source_hash, generated_at, units, unresolved)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                stamp.doc,
                stamp.revision,
                stamp.source_hash,
                stamp.generated_at,
                stamp.units,
                stamp.unresolved
            ],
        )?;
        Ok(stamp)
    }

    /// Is the document still up to date with `source` (the data it would be
    /// built from right now)?
    pub fn doc_staleness(&self, doc: &str, source: &str) -> Result<DocState, StoreError> {
        let hash = source_hash(source);
        Ok(doc_state(
            self.latest_doc_stamp(doc)?
                .as_ref()
                .map(|s| (s.revision, s.source_hash.as_str())),
            &hash,
        ))
    }
}
