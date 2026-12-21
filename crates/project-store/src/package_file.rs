//! Department package files (`.stagebay-dept`, ADR-0010 phase 3): a zip with
//! `package.json` and a manifest holding its SHA-256. A file is read back and
//! checked before it is trusted; a changed byte is refused. Offline, no
//! network. Never overwrites an existing file.

use crate::StoreError;
use cablepath_showfile::package::Package;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;

pub const PACKAGE_EXT: &str = "stagebay-dept";
const BODY: &str = "package.json";
const MANIFEST: &str = "manifest.txt";
const HEADER: &str = "stagebay-dept package v1";
/// A package larger than this is refused unread.
const MAX_BODY: u64 = 64 * 1024 * 1024;

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn zip_err(e: zip::result::ZipError) -> StoreError {
    StoreError::Corrupt(format!("paquet illisible ou invalide : {e}"))
}

/// Write a package to a new file; returns the SHA-256 of its JSON body.
pub fn write_package_file(path: &Path, pkg: &Package) -> Result<String, StoreError> {
    pkg.validate()
        .map_err(|e| StoreError::Corrupt(format!("paquet invalide : {e}")))?;
    let body = pkg.to_json();
    let sha = hex(&Sha256::digest(body.as_bytes()));
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file(BODY, opts).map_err(zip_err)?;
    zip.write_all(body.as_bytes())?;
    zip.start_file(MANIFEST, opts).map_err(zip_err)?;
    zip.write_all(format!("{HEADER}\nsha256={sha}\n").as_bytes())?;
    zip.finish().map_err(zip_err)?.sync_all()?;
    Ok(sha)
}

/// Read and verify a package file. Returns the package and the SHA-256 of
/// its body. A missing entry, a size over the limit or a hash that does not
/// match the manifest is an error.
pub fn read_package_file(path: &Path) -> Result<(Package, String), StoreError> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path)?).map_err(zip_err)?;
    let mut manifest = String::new();
    zip.by_name(MANIFEST)
        .map_err(zip_err)?
        .take(4096)
        .read_to_string(&mut manifest)?;
    let mut lines = manifest.lines();
    if lines.next() != Some(HEADER) {
        return Err(StoreError::Corrupt(
            "ce fichier n'est pas un paquet de département".into(),
        ));
    }
    let want = lines
        .find_map(|l| l.strip_prefix("sha256="))
        .ok_or_else(|| StoreError::Corrupt("manifeste sans empreinte".into()))?
        .to_string();
    let mut entry = zip.by_name(BODY).map_err(zip_err)?;
    if entry.size() > MAX_BODY {
        return Err(StoreError::Corrupt("paquet trop volumineux".into()));
    }
    let mut bytes = Vec::new();
    (&mut entry).take(MAX_BODY + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BODY {
        return Err(StoreError::Corrupt("paquet trop volumineux".into()));
    }
    let got = hex(&Sha256::digest(&bytes));
    if got != want {
        return Err(StoreError::Corrupt(
            "empreinte du paquet incorrecte : fichier modifié ou corrompu".into(),
        ));
    }
    let text =
        String::from_utf8(bytes).map_err(|_| StoreError::Corrupt("paquet non UTF-8".into()))?;
    let pkg = Package::from_json(&text)
        .map_err(|e| StoreError::Corrupt(format!("paquet refusé : {e}")))?;
    Ok((pkg, got))
}
