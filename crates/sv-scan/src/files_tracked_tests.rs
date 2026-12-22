//! A folder left out as installed or built code that holds files git tracks is named, with how many (backlog 0847),
//! so a folder named `venv`, or one given a `pyvenv.cfg`, cannot take the app's code out of grading unsaid.

use super::Listing;
use std::path::Path;

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn tracked_files_in_a_left_out_folder_are_counted_by_folder() {
    let root =
        sv_frameworks::scratch::Scratch::unmade(format!("sv-scan-tracked-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    let files = [
        "app.py",
        "src/ok.py",
        "venv/app.py",
        "env/pyvenv.cfg",
        "env/routes.py",
        "web/.venv/lib/x.py",
        "package.json",
        "dist/bundle.js",
        ".vscode/settings.json",
        ".stackvet/build-loop.jsonl",
        "lib/notes.py",
    ];
    for f in files {
        write(&root.join(f), "x = 1\n");
    }
    let mut listing = Listing::of(&root);
    // The setup: the walk left these out, and read the rest.
    let read: Vec<&str> = listing.files.iter().map(|f| f.relative.as_str()).collect();
    for left in [
        "venv/app.py",
        "env/routes.py",
        "web/.venv/lib/x.py",
        "dist/bundle.js",
    ] {
        assert!(!read.contains(&left), "{left} was read: {read:?}");
    }
    assert!(
        read.contains(&"src/ok.py") && read.contains(&"lib/notes.py"),
        "{read:?}"
    );

    let tracked: Vec<String> = files.iter().map(|f| (*f).to_owned()).collect();
    listing.note_tracked(&tracked);
    std::fs::remove_dir_all(&root).ok();
    assert_eq!(
        listing.skipped_tracked,
        [
            ("dist".to_owned(), 1),
            ("env".to_owned(), 2),
            ("venv".to_owned(), 1),
            ("web/.venv".to_owned(), 1),
        ],
        "editor settings, sv's own record, and folders read are not counted, nor folders the walk read"
    );
}

#[test]
fn nothing_tracked_names_nothing() {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-scan-untracked-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&root).ok();
    write(&root.join("venv/lib/site.py"), "x = 1\n");
    let mut listing = Listing::of(&root);
    listing.note_tracked(&["app.py".to_owned()]);
    std::fs::remove_dir_all(&root).ok();
    assert!(
        listing.skipped_tracked.is_empty(),
        "{:?}",
        listing.skipped_tracked
    );
}
