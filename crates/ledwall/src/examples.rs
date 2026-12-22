//! Sample projects shipped with the planner: the files ledwalltool publishes under `docs/samples/`
//! (MIT, see `docs/third-party/ledwalltool-LICENSE.txt`). They are imported on demand through the
//! normal `.ledwall` import, so they show exactly what a user's own file would.

/// (display name, file text).
pub const SAMPLES: [(&str, &str); 5] = [
    (
        "Demo Arena Set",
        include_str!("../tests/fixtures/ledwalltool/demo-arena-set.ledwall"),
    ),
    (
        "Brompton Arena Show",
        include_str!("../tests/fixtures/ledwalltool/brompton-arena-show.ledwall"),
    ),
    (
        "Brompton Simple Wall",
        include_str!("../tests/fixtures/ledwalltool/brompton-simple-wall.ledwall"),
    ),
    (
        "Novastar Concert Stage",
        include_str!("../tests/fixtures/ledwalltool/novastar-concert-stage.ledwall"),
    ),
    (
        "Novastar Simple Wall",
        include_str!("../tests/fixtures/ledwalltool/novastar-simple-wall.ledwall"),
    ),
];
