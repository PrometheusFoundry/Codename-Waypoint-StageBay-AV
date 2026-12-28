//! Custom templates decide what is printed, and image and logo elements are drawn.
use cablepath_ledwall::label_svg::label_svg;
use cablepath_ledwall::labels::{self, Filter, ImageError, LabelElement, LabelShape};
use cablepath_ledwall::lengths::CableMedium;
use cablepath_ledwall::{LedProject, TitleRevision};

/// An 8-byte signature plus an IHDR chunk header: enough to read the size.
fn png_header(w: u32, h: u32) -> Vec<u8> {
    let mut v = vec![
        0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
    ];
    v.extend_from_slice(&w.to_be_bytes());
    v.extend_from_slice(&h.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0]);
    v
}

#[test]
fn a_template_chooses_the_cables_and_the_copies() {
    let mut t = labels::cable_flag().duplicate("custom-1", "Mine");
    t.media = vec![CableMedium::Power];
    t.copies = 3;
    let f = Filter::for_template(&t);
    assert_eq!(
        f.media.into_iter().collect::<Vec<_>>(),
        [CableMedium::Power]
    );
    assert_eq!(f.copies, 3);
    t.media.clear();
    assert_eq!(
        Filter::for_template(&t).media.len(),
        7,
        "no media = every cable"
    );
}

#[test]
fn images_and_the_logo_are_drawn() {
    let p = LedProject {
        company: "Acme <AV>".into(),
        ..Default::default()
    };
    let mut r = labels::sample(&p);
    let mut t = labels::LabelTemplate::new("custom-1", "T", 50_000, 25_000);
    let mut img = LabelElement::new(LabelShape::Image, 1_000, 1_000, 10_000, 10_000);
    img.image = Some(png_header(2, 2));
    t.elements.push(img);
    t.elements.push(LabelElement::new(
        LabelShape::Logo,
        20_000,
        1_000,
        20_000,
        10_000,
    ));
    let svg = label_svg(&t, &r);
    assert!(
        svg.contains("<image ") && svg.contains("data:image/png;base64,iVBORw0KGgo"),
        "{svg}"
    );
    assert!(
        svg.contains("Acme &lt;AV&gt;"),
        "no logo: the company name: {svg}"
    );
    r.logo = Some(png_header(4, 4));
    let svg = label_svg(&t, &r);
    assert_eq!(svg.matches("<image ").count(), 2, "{svg}");
    assert!(!svg.contains("Acme"), "{svg}");
}

#[test]
fn an_image_element_without_a_picture_shows_an_empty_box() {
    let mut t = labels::LabelTemplate::new("custom-1", "T", 50_000, 25_000);
    t.elements
        .push(LabelElement::new(LabelShape::Image, 0, 0, 10_000, 10_000));
    let svg = label_svg(&t, &labels::sample(&LedProject::default()));
    assert!(svg.contains("stroke-dasharray"), "{svg}");
}

#[test]
fn pictures_that_are_not_small_pngs_are_refused() {
    assert_eq!(labels::check_image(&png_header(400, 200)), Ok((400, 200)));
    assert_eq!(labels::check_image(b"GIF89a"), Err(ImageError::NotPng));
    assert_eq!(
        labels::check_image(&png_header(2000, 2000)),
        Err(ImageError::TooLarge)
    );
    let mut big = png_header(10, 10);
    big.resize(labels::MAX_IMAGE_BYTES + 1, 0);
    assert_eq!(labels::check_image(&big), Err(ImageError::TooLarge));
    assert_eq!(
        labels::check_image(&png_header(0, 10)),
        Err(ImageError::NotPng)
    );
}

#[test]
fn revisions_are_optional_in_saved_projects_and_the_last_one_is_current() {
    let mut p = LedProject::default();
    let mut v = serde_json::to_value(&p).unwrap();
    v.as_object_mut().unwrap().remove("revisions");
    let old: LedProject = serde_json::from_value(v).unwrap();
    assert!(old.revisions.is_empty());
    assert_eq!(old.current_revision(), "A");
    p.revisions = vec![
        TitleRevision::default(),
        TitleRevision {
            rev: "C".into(),
            ..Default::default()
        },
    ];
    assert_eq!(p.current_revision(), "C");
    assert_eq!(TitleRevision::next_letter(&[]), "A");
    assert_eq!(TitleRevision::next_letter(&p.revisions), "D");
}
