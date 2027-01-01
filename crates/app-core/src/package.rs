//! One-click production package (ideas phase 4, slice S2).
//!
//! Runs the existing exporters, copies what they produced into
//! `<project>/exports/package-<stamp>/` and writes `MANIFEST.txt` with the size
//! and SHA-256 of every file. An exporter that has nothing to export (empty
//! list, no LED wall...) is listed as skipped with its own reason; nothing is
//! invented to fill a gap. Originals in `exports/` are left untouched and the
//! package folder is never overwritten. Each package gets the next revision
//! letter: the files carry their generation date, so "unchanged content" cannot
//! be told from the bytes, and no claim about unchanged data is made. The
//! per-document letters (see `docstamp`) are the data-based ones.

use crate::AppError;
use crate::workspace::ProjectWorkspace;
use cablepath_app_dto::ExportResultDto;
use cablepath_showfile::docstamp::revision_label;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const PACKAGE_DOC: &str = "package";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageReport {
    /// Folder holding the copies and `MANIFEST.txt`.
    pub folder: String,
    pub revision: String,
    /// (document, file name, bytes, sha256)
    pub included: Vec<(String, String, u64, String)>,
    /// (document, reason)
    pub skipped: Vec<(String, String)>,
}

fn sha_file(p: &Path) -> Result<(u64, String), AppError> {
    let bytes = std::fs::read(p).map_err(|e| AppError::Export(e.to_string()))?;
    let hex: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok((bytes.len() as u64, hex))
}

impl ProjectWorkspace {
    /// Build the production package from the documents the project can produce now.
    pub fn produce_package(&mut self, generated_at: &str) -> Result<PackageReport, AppError> {
        type Job<'a> = (
            &'a str,
            Box<dyn Fn(&mut ProjectWorkspace) -> Result<ExportResultDto, AppError> + 'a>,
        );
        let at = generated_at.to_string();
        let jobs: Vec<Job> = vec![
            ("pull-list", Box::new(|w| w.export_pull_list(&at))),
            ("cue-sheet", Box::new(|w| w.export_cue_sheet(&at))),
            ("gear-patch", Box::new(|w| w.export_gear_patch(&at))),
            ("racks", Box::new(|w| w.export_list("racks", &at))),
            ("ip-list", Box::new(|w| w.export_list("ip", &at))),
            ("gear-list", Box::new(|w| w.export_list("gearlist", &at))),
            (
                "patch-diagrams",
                Box::new(|w| w.export_patch_diagrams_pdf(&at)),
            ),
            ("documentation", Box::new(|w| w.export_documentation(&at))),
        ];
        let mut made: Vec<(String, PathBuf)> = Vec::new();
        let mut skipped = Vec::new();
        for (doc, job) in jobs {
            match job(self) {
                Ok(r) => made.push((doc.to_string(), PathBuf::from(r.path))),
                Err(e) => skipped.push((doc.to_string(), e.to_string())),
            }
        }
        if made.is_empty() {
            return Err(AppError::Export(
                "rien \u{e0} emballer : aucun document n'a pu \u{ea}tre produit".into(),
            ));
        }
        let mut included = Vec::new();
        for (doc, path) in &made {
            let (size, hash) = sha_file(path)?;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            included.push((doc.clone(), name, size, hash));
        }
        // Revision: same content (by document and hash) keeps the letter. File
        // names carry the date, so only document + hash enter the source text.
        let mut src: Vec<String> = included
            .iter()
            .map(|i| format!("{}:{}", i.0, i.3))
            .collect();
        src.sort();
        let stamp = self
            .store_mut()
            .record_doc_generation(
                PACKAGE_DOC,
                &src.join("\n"),
                generated_at,
                "",
                skipped.len() as u32,
            )
            .map_err(|e| AppError::Export(e.to_string()))?;
        let revision = revision_label(stamp.revision);

        let exports = self.dir().join("exports");
        let label: String = generated_at
            .chars()
            .filter(|c| c.is_ascii_digit())
            .take(14)
            .collect();
        let mut n = 0;
        let folder = loop {
            let name = if n == 0 {
                format!("package-{label}")
            } else {
                format!("package-{label}-{n}")
            };
            let p = exports.join(name);
            if !p.exists() {
                break p;
            }
            n += 1;
        };
        std::fs::create_dir_all(&folder).map_err(|e| AppError::Export(e.to_string()))?;
        for (_, path) in &made {
            if let Some(n) = path.file_name() {
                std::fs::copy(path, folder.join(n)).map_err(|e| AppError::Export(e.to_string()))?;
            }
        }
        let mut m = format!(
            "Project: {}\nPackage revision: {}\nGenerated: {}\n\nIncluded ({}):\n",
            self.name(),
            revision,
            generated_at,
            included.len()
        );
        for (doc, name, size, hash) in &included {
            m.push_str(&format!("  {doc}\t{name}\t{size} bytes\tsha256 {hash}\n"));
        }
        m.push_str(&format!("\nSkipped ({}):\n", skipped.len()));
        for (doc, why) in &skipped {
            m.push_str(&format!("  {doc}\t{why}\n"));
        }
        std::fs::write(folder.join("MANIFEST.txt"), m)
            .map_err(|e| AppError::Export(e.to_string()))?;
        Ok(PackageReport {
            folder: folder.to_string_lossy().into_owned(),
            revision,
            included,
            skipped,
        })
    }
}

impl From<PackageReport> for cablepath_app_dto::showfile::PackageReportDto {
    fn from(r: PackageReport) -> Self {
        use cablepath_app_dto::showfile::{PackageFileDto, PackageSkipDto};
        Self {
            folder: r.folder,
            revision: r.revision,
            included: r
                .included
                .into_iter()
                .map(|(document, file, bytes, sha256)| PackageFileDto {
                    document,
                    file,
                    bytes,
                    sha256,
                })
                .collect(),
            skipped: r
                .skipped
                .into_iter()
                .map(|(document, reason)| PackageSkipDto { document, reason })
                .collect(),
        }
    }
}

impl ProjectWorkspace {
    /// Which generated documents are up to date with the project data right
    /// now. Only documents whose source can be recomputed are listed (today:
    /// the documentation set); nothing is guessed for the others.
    pub fn document_states(
        &self,
    ) -> Result<Vec<cablepath_app_dto::showfile::DocStateDto>, AppError> {
        use cablepath_app_dto::showfile::DocStateDto;
        use cablepath_showfile::docstamp::DocState;
        let (state, revision) = match self.documentation_state()? {
            DocState::NeverGenerated => ("never", None),
            DocState::Current { revision } => ("current", Some(revision_label(revision))),
            DocState::Stale { revision } => ("stale", Some(revision_label(revision))),
        };
        Ok(vec![DocStateDto {
            document: "documentation".into(),
            state: state.into(),
            revision,
        }])
    }
}
