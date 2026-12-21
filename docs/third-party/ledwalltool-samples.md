# ledwalltool sample projects (test fixtures)

`crates/ledwall/tests/fixtures/ledwalltool/*.ledwall` are the five demo projects that ship in the
ledwalltool repository under `docs/samples/` (commit 58f0cfa29e97e9b92dca374b5c3aa9c3efb66127),
copied unchanged apart from lower-case, hyphenated file names. They are synthetic demo sets
("Demo Corporate", "Hotel Ballroom"), not client data. ledwalltool is MIT licensed, Copyright (c) 2026
Sam Anderson; see `ledwalltool-LICENSE.txt`. They are used only by `tests/import_ledwall.rs` and
`app-core/tests/led_project.rs`.
