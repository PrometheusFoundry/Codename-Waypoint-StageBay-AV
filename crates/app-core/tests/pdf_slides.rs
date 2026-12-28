//! PDF to slide pictures, with a PDF written by the test (no client file).
use cablepath_app_core::pdf_slides::render_pdf;
use cablepath_showctl::graphics::png_info;

/// A small PDF: one page per (width, height), each with a red box and a word.
fn pdf(pages: &[(u32, u32)]) -> Vec<u8> {
    let kids: String = (0..pages.len())
        .map(|i| format!("{} 0 R ", 4 + i * 2))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    for (i, (w, h)) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /Font << /F 3 0 R >> >> /Contents {} 0 R >>",
            5 + i * 2
        ));
        let text = "1 0 0 rg 10 10 50 50 re f 0 g BT /F 24 Tf 20 100 Td (Gala) Tj ET";
        objects.push(format!(
            "<< /Length {} >>\nstream\n{text}\nendstream",
            text.len()
        ));
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut at = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        at.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for a in at {
        out.extend(format!("{a:010} 00000 n \n").bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    out
}

fn temp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("sb-pdf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn each_page_becomes_a_screen_sized_picture_and_the_pdf_is_kept() {
    let d = temp("ok");
    let file = d.join("Gala 2026.pdf");
    std::fs::write(&file, pdf(&[(960, 540), (540, 960)])).unwrap();
    let root = d.join("slides");
    let r = render_pdf(file.to_str().unwrap(), &root).unwrap();
    assert_eq!(r.deck, "Gala 2026");
    assert_eq!(r.files.len(), 2);
    let size = |p: &str| {
        let i = png_info(&std::fs::read(p).unwrap()).unwrap();
        (i.width, i.height)
    };
    assert_eq!(size(&r.files[0]), (1920, 1080));
    assert_eq!(size(&r.files[1]), (607, 1080));
    let folder = std::path::Path::new(&r.files[0]).parent().unwrap();
    assert_eq!(
        std::fs::read(folder.join("original.pdf")).unwrap(),
        pdf(&[(960, 540), (540, 960)])
    );
    // A second import never overwrites the first.
    let again = render_pdf(file.to_str().unwrap(), &root).unwrap();
    assert_ne!(again.files[0], r.files[0]);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_bad_file_is_refused_and_leaves_nothing() {
    let d = temp("bad");
    let file = d.join("broken.pdf");
    std::fs::write(&file, b"not a pdf at all").unwrap();
    let root = d.join("slides");
    assert!(render_pdf(file.to_str().unwrap(), &root).is_err());
    assert!(render_pdf(d.join("gone.pdf").to_str().unwrap(), &root).is_err());
    let left = std::fs::read_dir(&root).map(|r| r.count()).unwrap_or(0);
    assert_eq!(left, 0);
    std::fs::remove_dir_all(&d).unwrap();
}
