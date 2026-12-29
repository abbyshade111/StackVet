//! `cv` held to the set of folders made to go wrong that `sv` and `av` are held to as well (backlog 0879).

use std::path::Path;
use sv_frameworks::hostile::{Held, hold};

#[test]
fn cv_check_holds_on_every_hostile_folder() {
    hold(&Held {
        program: env!("CARGO_BIN_EXE_cv"),
        args: &|app: &Path, _: &Path| vec!["check".into(), app.into(), "--no-tools".into()],
        // 2 says a file could not be read, or the folder holds none `cv` reads; 3 is a failure of `cv`'s own.
        finished: &[0, 2],
        refused: 3,
        names_unread: true,
        prints_json: false,
    });
}
