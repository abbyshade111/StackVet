//! A file that says what an app is written in, what it installs, or how its tools are set up, read by the scan every
//! check starts from, the list of packages, and the configuration's checks.
#![no_main]

use libfuzzer_sys::fuzz_target;
use std::sync::LazyLock;
use sv_check::{
    ai_actions, ai_tool, as_settings, cert_checks, client_tech, config::ConfigReport,
    email_sign_in, grants, hosted_rules, last_resort, launch, model_files, public_keys, rich_text,
    sbom, turn_relay, weak_key_exchange, weak_keys, workflows,
};
use sv_fuzz::{App, SCAN, deep, named};
use sv_scan::{Signatures, deps, ecosystems, files::Listing};

static APP: LazyLock<App> = LazyLock::new(|| App::new("scan", &[]));
static SIGNATURES: LazyLock<Signatures> = LazyLock::new(|| {
    Signatures::load_all(&[&sv_cli::signatures_path(), &sv_cli::corroborators_path()]).unwrap()
});

fuzz_target!(|data: &[u8]| {
    if let Some((name, text)) = named(SCAN, data) {
        let text = text.to_owned();
        deep(move || {
            APP.with(name, &text, |app| {
                let listing = Listing::of(app);
                let _ = sv_scan::scan_listing(&listing, &SIGNATURES);
                let _ = (deps::read_in(&listing), deps::unread_in(&listing));
                for one in ecosystems::detect_in(&listing) {
                    let _ = ecosystems::pinning(app, &one);
                }
                let _ = ecosystems::unread_declarations_in(&listing);
                configuration(&listing);
            });
        });
    }
});

/// What `sv_check::config::check_dir` runs, but for the checks that start `git`, and the one that compares names with
/// ten thousand others: once in a report is nothing, and here it was nine tenths of the time.
fn configuration(listing: &Listing) {
    let report = &mut ConfigReport::default();
    let packages = sbom::build_in(listing);
    for check in [
        launch::check,
        cert_checks::check,
        ai_tool::hidden_characters,
        last_resort::check,
        weak_keys::check,
        weak_key_exchange::check,
        ai_actions::check,
        hosted_rules::check,
        public_keys::check,
        model_files::check,
        turn_relay::check,
    ] {
        check(listing, report);
    }
    for check in [
        rich_text::check,
        client_tech::check,
        grants::check,
        as_settings::check,
        email_sign_in::check,
    ] {
        check(listing, &packages, report);
    }
    let _ = workflows::check(&listing.root);
}
