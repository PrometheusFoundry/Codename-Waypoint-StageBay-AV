//! DWG adapter (spike, ADR pending). Pure: bytes in, bytes out.
//!
//! A DWG is read with `acadrust` (MPL-2.0, pure Rust) and re-written as DXF
//! bytes, which the one existing, tested DXF parser then reads. Nothing here
//! measures or guesses: what `acadrust` cannot read is an error, and what the
//! DXF parser cannot trace stays in `Plan::unsupported`. The stored original
//! is always the DWG itself.

use crate::CadError;
use acadrust::{DwgReader, DxfWriter};
use std::collections::BTreeMap;
use std::io::Cursor;

/// What the DWG reader found, by entity kind (before the DXF parser).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DwgConversion {
    /// `AC1032`-style version tag from the file header.
    pub version: String,
    /// Entities read from model space, by kind, sorted by kind.
    pub entities: Vec<(String, usize)>,
}

/// True when the bytes start with a DWG version tag (`AC10xx`).
pub fn is_dwg(bytes: &[u8]) -> bool {
    bytes.len() > 6 && bytes.starts_with(b"AC10")
}

/// Read a DWG and return the same drawing as DXF bytes.
pub fn dwg_to_dxf(bytes: &[u8]) -> Result<(Vec<u8>, DwgConversion), CadError> {
    if !is_dwg(bytes) {
        return Err(CadError::Parse("pas un fichier DWG".into()));
    }
    let version = String::from_utf8_lossy(&bytes[..6]).into_owned();
    // The third-party reader may panic on a damaged file: refuse it instead.
    let doc = std::panic::catch_unwind(|| {
        let mut reader = DwgReader::from_stream(Cursor::new(bytes.to_vec()));
        reader.read()
    })
    .map_err(|_| CadError::Parse("DWG illisible ou endommagé".into()))?
    .map_err(|e| CadError::Parse(format!("DWG illisible : {e}")))?;
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for e in doc.entities() {
        let dbg = format!("{e:?}");
        let kind = dbg.split(['(', ' ', '{']).next().unwrap_or("?").to_string();
        *counts.entry(kind).or_default() += 1;
    }
    let out = DxfWriter::new(&doc)
        .write_to_vec()
        .map_err(|e| CadError::Write(format!("{e}")))?;
    Ok((
        out,
        DwgConversion {
            version,
            entities: counts.into_iter().collect(),
        },
    ))
}
