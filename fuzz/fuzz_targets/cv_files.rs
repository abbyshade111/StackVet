//! A file `cv check` reads, in a folder that turns every framework's own check on.
#![no_main]

use libfuzzer_sys::fuzz_target;
use std::sync::LazyLock;
use sv_fuzz::{App, BESIDE_CV, CV, deep, named};

static APP: LazyLock<App> = LazyLock::new(|| App::new("cv", BESIDE_CV));
static TABLE: LazyLock<cv_rules::defaults::Table> =
    LazyLock::new(|| cv_rules::defaults::Table::load().unwrap());

fuzz_target!(|data: &[u8]| {
    if let Some((name, text)) = named(CV, data) {
        let text = text.to_owned();
        deep(move || {
            APP.with(name, &text, |app| {
                let _ = cv_rules::check(app, &TABLE);
            });
        });
    }
});
