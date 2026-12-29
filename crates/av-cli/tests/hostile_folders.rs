//! `av` held to the set of folders made to go wrong that `sv` and `cv` are held to as well (backlog 0879).

use std::path::Path;
use sv_frameworks::hostile::{Held, hold};

fn held(also: &[&str], prints_json: bool) {
    hold(&Held {
        program: env!("CARGO_BIN_EXE_av"),
        args: &|app: &Path, report: &Path| {
            let mut args = vec!["report".into(), app.into(), "--out".into(), report.into()];
            args.extend(also.iter().map(Into::into));
            args
        },
        // 2 says no record held anything about a tool; 3 is a failure of `av`'s own.
        finished: &[0, 2],
        refused: 3,
        // It reads the folder's records, and none of its other files.
        names_unread: false,
        prints_json,
    });
}

#[test]
fn av_report_holds_on_every_hostile_folder() {
    held(&["--timeline"], false);
}

#[test]
fn av_report_as_json_holds_on_every_hostile_folder() {
    held(&["--timeline", "--json"], true);
}
