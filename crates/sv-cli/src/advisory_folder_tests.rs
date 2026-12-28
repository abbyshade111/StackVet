//! Which folder is chosen, and what is said of a default that cannot be used.

use super::*;
use sv_frameworks::scratch::Scratch;

fn unusable(chosen: Chosen) -> String {
    match chosen {
        Chosen::Unusable(why) => why,
        other => panic!("{other:?}"),
    }
}

/// An app's folder and, beside it, a folder of data and the config file, holding `text` when there is any.
fn beside(name: &str, text: Option<&str>) -> (Scratch, PathBuf, PathBuf, PathBuf) {
    let dir = Scratch::new(name);
    let (app, osv, file) = (
        dir.path().join("app"),
        dir.path().join("osv"),
        dir.path().join(FILE),
    );
    std::fs::create_dir_all(app.join("osv")).unwrap();
    std::fs::create_dir_all(&osv).unwrap();
    if let Some(text) = text {
        std::fs::write(&file, text).unwrap();
    }
    (dir, app, osv, file)
}

fn by_default(path: &Path) -> Chosen {
    Chosen::Folder(AdvisoryFolder {
        path: path.to_path_buf(),
        by_default: true,
    })
}

#[test]
fn a_folder_named_for_the_run_is_taken_as_it_is() {
    let chosen = choose(Path::new("app"), Some(PathBuf::from("app/osv")));
    assert_eq!(
        chosen,
        Chosen::Folder(AdvisoryFolder {
            path: PathBuf::from("app/osv"),
            by_default: false,
        })
    );
}

#[test]
fn the_setting_comes_before_the_file_and_an_empty_one_is_no_setting() {
    let (dir, app, osv, file) = beside("advisory-folder-order", None);
    let other = dir.path().join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(&file, format!("{}\nanything after it\n", osv.display())).unwrap();
    let setting = |v: &Path| Some(v.as_os_str().to_owned());
    assert_eq!(
        the_default(&app, setting(&other), Some(file.clone())),
        by_default(&other)
    );
    assert_eq!(
        the_default(&app, Some("".into()), Some(file.clone())),
        by_default(&osv)
    );
    assert_eq!(the_default(&app, None, Some(file)), by_default(&osv));
}

#[test]
fn no_file_is_no_default_and_no_config_folder_is_none_either() {
    let (_dir, app, _, file) = beside("advisory-folder-none", None);
    assert_eq!(the_default(&app, None, Some(file)), Chosen::None);
    assert_eq!(the_default(&app, None, None), Chosen::None);
}

#[test]
fn a_default_inside_the_app_being_checked_is_not_used() {
    let (_dir, app, _, file) = beside("advisory-folder-inside", None);
    std::fs::write(&file, format!("{}\n", app.join("osv").display())).unwrap();
    let why = unusable(the_default(&app, None, Some(file.clone())));
    assert!(
        why.contains("inside the app being checked") && why.contains(FILE),
        "{why}"
    );
    // Written so that it only looks as if it were somewhere else.
    let round = app.join("..").join("app").join("osv");
    let why = unusable(the_default(&app, Some(round.into_os_string()), None));
    assert!(
        why.contains("inside the app being checked") && why.contains(VARIABLE),
        "{why}"
    );
}

#[cfg(unix)]
#[test]
fn a_link_outside_the_app_to_a_folder_inside_it_is_inside_it() {
    let (dir, app, _, _) = beside("advisory-folder-link", None);
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(app.join("osv"), &link).unwrap();
    let why = unusable(the_default(&app, Some(link.into_os_string()), None));
    assert!(why.contains("inside the app being checked"), "{why}");
}

#[test]
fn a_default_that_cannot_be_used_says_why() {
    let (dir, app, _, file) = beside("advisory-folder-wrong", None);
    for (text, said) in [
        ("osv\n", "does not name a folder by its whole path"),
        ("", "does not name a folder by its whole path"),
        ("\n/somewhere\n", "does not name a folder by its whole path"),
    ] {
        std::fs::write(&file, text).unwrap();
        let why = unusable(the_default(&app, None, Some(file.clone())));
        assert!(why.contains(said), "{text:?}: {why}");
    }
    let gone = dir.path().join("gone");
    let why = unusable(the_default(&app, Some(gone.into_os_string()), None));
    assert!(why.contains("there is no such folder"), "{why}");
    let why = unusable(the_default(&app, Some(file.clone().into_os_string()), None));
    assert!(why.contains("it is not a folder"), "{why}");
    // Not text at all, as a file saved by an old Windows program is.
    std::fs::write(&file, [0xff, 0xfe, b'C', 0]).unwrap();
    let why = unusable(the_default(&app, None, Some(file)));
    assert!(why.contains("could not be read"), "{why}");
}

#[test]
fn a_path_under_the_home_folder_may_be_written_short() {
    let home = std::env::current_dir().unwrap();
    assert!(home.is_absolute(), "the setup: {home:?}");
    let named = |text: &str| named_in(text, Some(home.clone()));
    assert_eq!(named("~/osv\n"), Some(home.join("osv")));
    assert_eq!(named("  ~/osv  \r\nmore"), Some(home.join("osv")));
    assert_eq!(named("\u{feff}~/osv"), Some(home.join("osv")));
    assert_eq!(named("~\\osv"), Some(home.join("osv")));
    assert_eq!(named("~osv"), None);
    assert_eq!(named_in("~/osv", None), None);
    assert_eq!(
        named(&home.join("osv").display().to_string()),
        Some(home.join("osv"))
    );
}

#[test]
fn what_is_said_is_the_command_s_words_or_what_is_wrong() {
    let folder = AdvisoryFolder {
        path: "x".into(),
        by_default: true,
    };
    assert_eq!(
        Chosen::Folder(folder.clone()).or_say("none"),
        (Some(folder), String::new())
    );
    assert_eq!(Chosen::None.or_say("none"), (None, "none".to_owned()));
    assert_eq!(
        Chosen::Unusable("wrong".into()).or_say("none"),
        (None, "wrong".to_owned())
    );
}
