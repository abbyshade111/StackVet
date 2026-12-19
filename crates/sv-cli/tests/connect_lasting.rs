//! `sv connect` names `sv` by a path that outlasts an upgrade, and `sv doctor` says when the hook's program is gone
//! (backlog 0818), run as a person runs them, with the real `sv` reached through a link on the `PATH` as Homebrew's
//! `bin/sv` reaches it.
#![cfg(unix)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Output;
use sv_frameworks::paths::Canonical;

struct Place {
    _dir: sv_frameworks::scratch::Scratch,
    app: PathBuf,
    bin: PathBuf,
}

fn place(name: &str) -> Place {
    let dir = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-connect-lasting-{name}-{}",
        std::process::id()
    ));
    let (app, bin) = (dir.join("app"), dir.join("bin"));
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&bin).unwrap();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_sv"), bin.join("sv")).unwrap();
    Place {
        _dir: dir,
        app,
        bin,
    }
}

fn sv(place: &Place, args: &[&str]) -> Output {
    sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .current_dir(&place.app)
        .args(args)
        .env(
            "PATH",
            std::env::join_paths([
                place.bin.as_path(),
                Path::new("/usr/bin"),
                Path::new("/bin"),
            ])
            .unwrap(),
        )
        .env_remove("SV_CONNECT_IN_CONTAINER")
        .output()
        .expect("sv runs")
}

fn ok(out: &Output) -> (Value, String) {
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        out.status.success(),
        "{}{err}",
        String::from_utf8_lossy(&out.stdout)
    );
    (
        serde_json::from_slice(&out.stdout).expect("standard output is the block alone"),
        err,
    )
}

#[test]
fn the_hook_and_the_server_name_the_link_on_the_path_and_say_so() {
    let place = place("named");
    let link = place.bin.join("sv");
    let real = PathBuf::from(env!("CARGO_BIN_EXE_sv")).canonical().unwrap();
    assert_ne!(link, real, "the setup reaches sv through a link");

    let (hook, said) = ok(&sv(&place, &["connect", "claude", "--hook"]));
    let command = hook["hooks"]["Stop"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        command.starts_with(&format!("'{}' hook-record", link.display())),
        "{command}"
    );
    assert!(said.contains("the copy your PATH finds"), "{said}");

    let (server, said) = ok(&sv(&place, &["connect", "claude"]));
    assert_eq!(
        server["mcpServers"]["stackvet"]["command"],
        link.display().to_string()
    );
    assert!(said.contains("the copy your PATH finds"), "{said}");
}

#[test]
fn doctor_says_when_the_program_the_hook_names_is_gone() {
    let place = place("gone");
    let (hook, _) = ok(&sv(&place, &["connect", "claude", "--hook"]));
    std::fs::create_dir_all(place.app.join(".claude")).unwrap();
    std::fs::write(
        place.app.join(".claude/settings.local.json"),
        hook.to_string(),
    )
    .unwrap();

    let answer = |place: &Place| {
        let out = sv(place, &["doctor", "."]);
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        text.lines()
            .find(|l| l.contains("hook:"))
            .map(str::to_owned)
            .unwrap_or_else(|| panic!("no hook line:\n{text}"))
    };
    let before = answer(&place);
    assert!(before.trim_start().starts_with("ready"), "{before}");

    // What an upgrade's cleanup does to a hook that names a program by a path it removes.
    std::fs::remove_file(place.bin.join("sv")).unwrap();
    let after = answer(&place);
    assert!(after.trim_start().starts_with("not ready"), "{after}");
}
