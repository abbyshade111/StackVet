//! The home folder's rule (backlog 0731): `HOME`, else `USERPROFILE`, and each `XDG_*` folder before either.

use super::{folder_from, under_from};
use std::ffi::OsString;
use std::path::PathBuf;

/// An absolute folder on this system, built from a name.
fn abs(name: &str) -> String {
    if cfg!(windows) {
        format!("C:\\{name}")
    } else {
        format!("/{name}")
    }
}

fn settings(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + use<> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    move |name: &str| {
        pairs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| OsString::from(v))
    }
}

#[test]
fn home_is_used_when_set() {
    let get = settings(&[("HOME", &abs("home")), ("USERPROFILE", &abs("profile"))]);
    assert_eq!(folder_from(&get), Some(PathBuf::from(abs("home"))));
}

#[test]
fn the_profile_folder_stands_in_for_a_home_that_is_not_set() {
    let get = settings(&[("USERPROFILE", &abs("Users/ana"))]);
    assert_eq!(folder_from(&get), Some(PathBuf::from(abs("Users/ana"))));
    assert_eq!(
        under_from(&get, "XDG_CONFIG_HOME", &[".config"]),
        Some(PathBuf::from(abs("Users/ana")).join(".config"))
    );
    assert_eq!(
        under_from(&get, "XDG_STATE_HOME", &[".local", "state"]),
        Some(PathBuf::from(abs("Users/ana")).join(".local").join("state"))
    );
}

#[test]
fn an_empty_or_relative_home_falls_to_the_profile_folder() {
    for home in ["", "relative/home"] {
        let get = settings(&[("HOME", home), ("USERPROFILE", &abs("profile"))]);
        assert_eq!(
            folder_from(&get),
            Some(PathBuf::from(abs("profile"))),
            "HOME={home:?}"
        );
    }
}

#[test]
fn nothing_set_is_no_folder() {
    let get = settings(&[("USERPROFILE", "relative"), ("XDG_STATE_HOME", "")]);
    assert_eq!(folder_from(&get), None);
    assert_eq!(
        under_from(&get, "XDG_STATE_HOME", &[".local", "state"]),
        None
    );
}

#[test]
fn an_xdg_folder_comes_before_either_home() {
    let get = settings(&[
        ("XDG_DATA_HOME", &abs("data")),
        ("USERPROFILE", &abs("profile")),
    ]);
    assert_eq!(
        under_from(&get, "XDG_DATA_HOME", &[".local", "share"]),
        Some(PathBuf::from(abs("data")))
    );
    // A relative one is passed over, as a home is.
    let get = settings(&[("XDG_DATA_HOME", "data"), ("USERPROFILE", &abs("profile"))]);
    assert_eq!(
        under_from(&get, "XDG_DATA_HOME", &[".local", "share"]),
        Some(PathBuf::from(abs("profile")).join(".local").join("share"))
    );
}
