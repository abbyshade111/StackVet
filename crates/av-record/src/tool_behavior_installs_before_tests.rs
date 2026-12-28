//! An install by a language's package manager with something before it (backlog 0968): a setting, an option of
//! `sudo`'s, a word that passes the next one on, or a word of the shell's own does not hide the install, and a
//! line that only names one is still no install.

use crate::ask_first::kinds;
use crate::tool_behavior::{installed, installs};

fn names(command: &str) -> Vec<String> {
    installed(command)
        .into_iter()
        .map(|(ecosystem, name)| format!("{ecosystem}:{name}"))
        .collect()
}

#[test]
fn what_stands_before_the_package_manager_does_not_hide_the_install() {
    // The setup: said plainly, it is read.
    assert_eq!(names("pip install requests"), ["Python:requests"]);
    for command in [
        "FOO=1 pip install requests",
        "PIP_INDEX_URL=https://example.test/simple PIP_NO_INPUT=1 pip install requests",
        "sudo pip install requests",
        "sudo -H pip install requests",
        "sudo -E -H FOO=1 pip install requests",
        "env X=1 pip install requests",
        "env -i PATH=/usr/bin pip install requests",
        "nohup pip install requests",
        "time pip install requests",
        "command pip install requests",
        "exec pip install requests",
        "sudo nohup env X=1 pip install requests",
        // Named with its folder, or in capitals as Windows allows.
        "./venv/bin/pip install requests",
        "/usr/local/bin/pip install requests",
        "'venv\\Scripts\\PIP' install requests",
        // After a word of the shell's own.
        "if true; then pip install requests; fi",
        "while ! pip install requests; do sleep 1; done",
        "{ pip install requests; }",
        "time { pip install requests; }",
        // An empty word before it, passed over as it is before a delete.
        "'' pip install requests",
    ] {
        assert_eq!(names(command), ["Python:requests"], "{command}");
        assert!(installs(command), "{command}");
        assert_eq!(kinds(command), ["install"], "{command}");
    }
}

#[test]
fn a_delete_and_a_push_are_read_from_the_same_place() {
    for (command, kind) in [
        ("'' rm old.txt", "delete"),
        ("FOO=1 sudo -n rm old.txt", "delete"),
        ("if ! git push; then echo no; fi", "push"),
        ("time { git push origin main; }", "push"),
    ] {
        assert_eq!(kinds(command), [kind], "{command}");
    }
    // The words after the program are taken as written: an empty word is not dropped from among them.
    assert!(kinds("git '' push").is_empty());
    assert!(kinds("brew '' install jq").is_empty());
}

#[test]
fn every_package_manager_is_read_the_same_way() {
    assert_eq!(names("CI=1 npm install left-pad"), ["npm:left-pad"]);
    assert_eq!(names("time yarn add left-pad"), ["npm:left-pad"]);
    assert_eq!(names("nohup cargo add serde"), ["Rust:serde"]);
    assert_eq!(names("sudo -H gem install rails"), ["Ruby:rails"]);
    assert_eq!(
        names("COMPOSER_MEMORY_LIMIT=-1 composer require monolog/monolog"),
        ["PHP:monolog/monolog"]
    );
    assert_eq!(
        names("GOFLAGS=-mod=mod go get github.com/gorilla/mux"),
        ["Go:github.com/gorilla/mux"]
    );
    assert_eq!(
        names("FOO=1 python3 -m pip install httpx"),
        ["Python:httpx"]
    );
    // Handed its packages by another program: an install, with no name this line shows.
    assert!(installs("cat names.txt | xargs pip install"));
    assert!(names("cat names.txt | xargs pip install").is_empty());
    assert!(installs("CI=1 npm install"));
}

#[test]
fn a_line_that_only_names_an_install_is_still_none() {
    for command in [
        // Another program is handed the words.
        "echo FOO=1 pip install requests",
        "FOO=1 echo pip install requests",
        "sudo echo pip install requests",
        "nohup echo npm install left-pad",
        "grep -r 'pip install' docs",
        // One word, in quotation marks.
        "git commit -m 'FOO=1 pip install requests'",
        "git commit -m \"sudo -H pip install is slow\"",
        // A setting whose value names one, and nothing run.
        "CMD='pip install requests'",
        "export SETUP=\"sudo pip install requests\"",
        // A word no shell takes as a setting is the program.
        "some-tool=1 pip install requests",
        // Only words that pass the next one on, and nothing passed.
        "sudo -H",
        "env FOO=1",
        // The package manager, and not its word for installing.
        "FOO=1 pip list",
        "sudo -H pip uninstall requests",
        "command -v pip",
        "nohup npm test",
    ] {
        assert!(!installs(command), "{command}");
        assert!(installed(command).is_empty(), "{command}");
        assert!(kinds(command).is_empty(), "{command}");
    }
}

#[test]
fn a_command_cut_short_after_a_setting_names_only_its_whole_words() {
    let cut = "FOO=1 pip install flask reque… (40 more characters)";
    assert_eq!(names(cut), ["Python:flask"]);
}
