//! `sv` held to the set of folders made to go wrong that `cv` and `av` are held to as well (backlog 0879).

use std::ffi::OsString;
use std::path::Path;
use sv_frameworks::hostile::{Held, hold};

fn held(command: &str, also: &[&str], names_unread: bool) {
    hold(&Held {
        program: env!("CARGO_BIN_EXE_sv"),
        args: &|app: &Path, _: &Path| {
            [OsString::from(command), app.into()]
                .into_iter()
                .chain(also.iter().map(OsString::from))
                .collect()
        },
        // 2 says something was not assessed; 3 is a failure of `sv`'s own.
        finished: &[0, 2],
        refused: 3,
        names_unread,
        prints_json: command == "sbom",
    });
}

#[test]
fn sv_check_holds_on_every_hostile_folder() {
    held("check", &[], true);
}

#[test]
fn sv_report_holds_on_every_hostile_folder() {
    held("report", &["--no-tools"], false);
}

#[test]
fn sv_sbom_holds_on_every_hostile_folder() {
    held("sbom", &[], false);
}

/// The lists beside the list of packages name the files they are from (backlog 1028).
#[test]
fn sv_sbom_crypto_holds_on_every_hostile_folder() {
    held("sbom", &["--crypto"], false);
}

#[test]
fn sv_sbom_models_holds_on_every_hostile_folder() {
    held("sbom", &["--models"], false);
}

#[test]
fn sv_sbom_services_holds_on_every_hostile_folder() {
    held("sbom", &["--services"], false);
}

#[test]
fn sv_doctor_holds_on_every_hostile_folder() {
    held("doctor", &[], false);
}
