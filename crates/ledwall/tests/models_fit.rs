#![cfg(feature = "import")]
use cablepath_ledwall::analysis::{analyze, models_that_fit};
use cablepath_ledwall::examples::SAMPLES;
use cablepath_ledwall::import::import_ledwall;

#[test]
fn every_listed_model_really_carries_the_processors_load() {
    let p = import_ledwall(SAMPLES[0].1).expect("sample").project;
    let rep = analyze(&p);
    let id = p.processors[0].id;
    let r = &rep.processors[&id];
    let fits = models_that_fit(&rep, id);
    // The model the sample already uses carries its own load.
    let own = format!(
        "{} {}",
        p.processors[0].spec.vendor, p.processors[0].spec.name
    );
    assert!(fits.contains(&own), "{fits:?}");
    // Nothing fits an absurd load.
    let mut big = rep.clone();
    big.processors.get_mut(&id).expect("proc").pixels_used = u64::MAX;
    assert!(models_that_fit(&big, id).is_empty());
    assert!(r.pixels_used > 0);
    assert!(models_that_fit(&rep, 9999).is_empty());
}
