//! `lasting::choose`, on folders laid out as Homebrew and Scoop lay them out, made of real links (backlog 0818).

use super::lasting::{Chosen, choose, versioned};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use sv_frameworks::paths::Canonical;

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-lasting-{name}-{}",
        std::process::id()
    ))
}

fn file(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"a program").unwrap();
}

#[cfg(unix)]
fn link(target: &str, at: &Path) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(target, at).unwrap();
}

fn path_of(dirs: &[&Path]) -> OsString {
    std::env::join_paths(dirs).unwrap()
}

/// Homebrew's layout: `Cellar/sv/<version>/libexec/sv`, `Cellar/sv/<version>/bin/sv` linked to it, `opt/sv` linked to
/// the version's folder, and `bin/sv` linked to the version's `bin/sv`. Returns the program's real place.
#[cfg(unix)]
fn homebrew(prefix: &Path, version: &str) -> PathBuf {
    let real = prefix.join(format!("Cellar/sv/{version}/libexec/sv"));
    file(&real);
    link(
        "../libexec/sv",
        &prefix.join(format!("Cellar/sv/{version}/bin/sv")),
    );
    link(&format!("../Cellar/sv/{version}"), &prefix.join("opt/sv"));
    link(
        &format!("../Cellar/sv/{version}/bin/sv"),
        &prefix.join("bin/sv"),
    );
    let real = real.canonical().unwrap();
    assert!(
        real.ends_with(format!("Cellar/sv/{version}/libexec/sv")),
        "{}",
        real.display()
    );
    real
}

#[cfg(unix)]
#[test]
fn homebrew_on_the_path_names_its_bin_link_not_the_version_folder() {
    let dir = scratch("brew-path");
    let real = homebrew(&dir, "0.4.0");
    let program = choose(
        &real,
        Some(&path_of(&[Path::new("/usr/bin"), &dir.join("bin")])),
    );
    assert_eq!(program.chosen, Chosen::OnPath);
    assert_eq!(program.path, dir.join("bin/sv"));
}

#[cfg(unix)]
#[test]
fn homebrew_off_the_path_names_its_opt_link() {
    let dir = scratch("brew-opt");
    let real = homebrew(&dir, "0.4.0");
    let program = choose(&real, Some(&path_of(&[Path::new("/usr/bin")])));
    assert_eq!(program.chosen, Chosen::Lasting("opt"));
    assert_eq!(program.path, dir.join("opt/sv/libexec/sv"));
    assert_eq!(program.path.canonical().unwrap(), real);
}

#[cfg(unix)]
#[test]
fn a_path_that_names_the_version_folder_itself_is_passed_over_for_the_lasting_link() {
    let dir = scratch("brew-versioned-path");
    let real = homebrew(&dir, "0.4.0");
    let program = choose(&real, Some(&path_of(&[&dir.join("Cellar/sv/0.4.0/bin")])));
    assert_eq!(program.chosen, Chosen::Lasting("opt"));
}

#[cfg(unix)]
#[test]
fn another_program_of_the_same_name_on_the_path_is_not_this_one() {
    let dir = scratch("other-sv");
    let real = homebrew(&dir, "0.4.0");
    // runit's `sv`, first on the PATH.
    file(&dir.join("runit/sv"));
    let program = choose(
        &real,
        Some(&path_of(&[&dir.join("runit"), &dir.join("bin")])),
    );
    assert_eq!(program.path, dir.join("bin/sv"));
}

#[cfg(unix)]
#[test]
fn after_the_upgrade_the_path_chosen_still_reaches_a_program() {
    let dir = scratch("upgrade");
    let real = homebrew(&dir, "0.3.1");
    let before = choose(&real, Some(&path_of(&[&dir.join("bin")]))).path;
    let opt = choose(&real, None).path;
    // What `brew upgrade` does: the new version's folder, the links moved, the old folder removed.
    std::fs::remove_file(dir.join("opt/sv")).unwrap();
    std::fs::remove_file(dir.join("bin/sv")).unwrap();
    let new = homebrew(&dir, "0.4.0");
    std::fs::remove_dir_all(dir.join("Cellar/sv/0.3.1")).unwrap();
    assert!(!real.exists(), "the setup removed the old version");
    assert_eq!(before.canonical().unwrap(), new);
    assert_eq!(opt.canonical().unwrap(), new);
}

#[cfg(unix)]
#[test]
fn scoop_names_its_current_link() {
    let dir = scratch("scoop");
    let real = dir.join("scoop/apps/sv/0.4.0/sv.exe");
    file(&real);
    link("0.4.0", &dir.join("scoop/apps/sv/current"));
    let real = real.canonical().unwrap();
    // Scoop's shim on the PATH is a little program of its own, not a link: it does not lead here.
    file(&dir.join("scoop/shims/sv.exe"));
    let program = choose(&real, Some(&path_of(&[&dir.join("scoop/shims")])));
    assert_eq!(program.chosen, Chosen::Lasting("current"));
    assert_eq!(program.path, dir.join("scoop/apps/sv/current/sv.exe"));
}

#[test]
fn a_copy_built_or_placed_by_hand_is_named_at_its_real_place() {
    let dir = scratch("by-hand");
    // A folder called `apps` that is no package manager's: no `current` link there, so the real place stays.
    let real = dir.join("apps/mine/target/release/sv");
    file(&real);
    let real = real.canonical().unwrap();
    let program = choose(&real, Some(&path_of(&[Path::new("/usr/bin")])));
    assert_eq!(program.chosen, Chosen::Real);
    assert_eq!(program.path, real);
    // A relative folder on the PATH means nothing in a settings file, even when it finds this program.
    let relative = choose(&real, Some(&OsString::from("apps/mine/target/release")));
    assert_eq!(relative.chosen, Chosen::Real);
}

#[test]
fn the_shapes_read_as_versioned_and_not() {
    let brew = versioned(Path::new("/opt/homebrew/Cellar/sv/0.4.0/libexec/sv")).unwrap();
    assert_eq!(
        brew,
        (PathBuf::from("/opt/homebrew/opt/sv/libexec/sv"), "opt")
    );
    let scoop = versioned(Path::new("/home/me/scoop/apps/sv/0.4.0/sv.exe")).unwrap();
    assert_eq!(
        scoop,
        (
            PathBuf::from("/home/me/scoop/apps/sv/current/sv.exe"),
            "current"
        )
    );
    assert_eq!(
        versioned(Path::new("/home/me/scoop/apps/sv/current/sv.exe")),
        None
    );
    assert_eq!(versioned(Path::new("/opt/homebrew/bin/sv")), None);
    assert_eq!(versioned(Path::new("/opt/homebrew/Cellar/sv")), None);
}
