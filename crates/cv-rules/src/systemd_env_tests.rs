//! `NODE_ENV` for an Express app a systemd service starts (backlog 1057).

use crate::outcome::Outcome;
use crate::systemd_env::{Word, assignments};
use crate::{Checked, check, defaults};
use sv_frameworks::scratch::Scratch;

const EXPRESS: &str = r#"{"dependencies":{"express":"^5.1.0"}}"#;
const NODE: &str = "/usr/bin/node app.js";

fn checked(files: &[(&str, &str)]) -> Checked {
    let root = Scratch::new("cv-systemd-env");
    for (path, text) in files {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    check(root.path(), &defaults::Table::load().unwrap())
}

/// What the rule says of the app, as one line for each thing it judged.
fn all(files: &[(&str, &str)]) -> Vec<String> {
    let checked = checked(files);
    let said: Vec<String> = checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == "cv.express-node-env")
        .map(|a| match &a.outcome {
            Outcome::SetSafe { at, .. } => format!("credit {}:{}", at.file, at.line),
            Outcome::SetUnsafe { value, at } => format!("dev {value} {}:{}", at.file, at.line),
            Outcome::MissingDefaultUnsafe { defaults } => {
                assert_eq!(
                    defaults.len(),
                    1,
                    "the image's default is none of a service's"
                );
                format!("dev by {}", defaults[0].id)
            }
            Outcome::Unknown { why } => format!("unknown: {why}"),
            other => panic!("{other:?}"),
        })
        .collect();
    said
}

fn service(command: &str, more: &str) -> String {
    format!("[Service]\nExecStart={command}\n{more}\n")
}

/// Of one service, whose settings after the command start on line 3.
fn said(command: &str, more: &str) -> String {
    with(EXPRESS, command, more)
}

fn with(package: &str, command: &str, more: &str) -> String {
    let service = service(command, more);
    let all = all(&[("package.json", package), ("shop.service", &service)]);
    assert_eq!(all.len(), 1, "{all:?}");
    // Said of the service, and not of an app that nothing is known to start.
    assert!(!all[0].contains("no Dockerfile, compose file"), "{command}");
    all[0].clone()
}

#[test]
fn a_service_that_starts_node_is_judged_by_the_environment_it_gives() {
    for (more, is) in [
        ("", "dev by express.env"),
        ("Environment=PORT=80", "dev by express.env"),
        ("Environment=NODE_ENV=production", "credit shop.service:3"),
        ("Environment=NODE_ENV=staging", "dev staging shop.service:3"),
        // Express compares it to the letter, and sends the stack trace for each of these.
        (
            "Environment=NODE_ENV=Production",
            "dev Production shop.service:3",
        ),
        ("Environment=NODE_ENV=", "dev  shop.service:3"),
        (
            "Environment=PORT=80 \"NODE_ENV=production\" 'A=b c'",
            "credit shop.service:3",
        ),
        (
            "Environment=\"A=x NODE_ENV=production\"",
            "dev by express.env",
        ),
        ("Environment=MY_NODE_ENV=production", "dev by express.env"),
        ("Environment=node_env=production", "dev by express.env"),
        ("Environment=NODE_ENV = production", "dev by express.env"),
        // The last counts, and an empty line takes back all before it.
        (
            "Environment=NODE_ENV=production\nEnvironment=NODE_ENV=test",
            "dev test shop.service:4",
        ),
        (
            "Environment=NODE_ENV=production\nEnvironment=PORT=80",
            "credit shop.service:3",
        ),
        (
            "Environment=NODE_ENV=production\nEnvironment=",
            "dev by express.env",
        ),
        (
            "[Unit]\nEnvironment=NODE_ENV=production",
            "dev by express.env",
        ),
        // systemd passes over the rest of a line from the word it cannot read.
        (
            "Environment=NODE_ENV=production A=\\q NODE_ENV=test",
            "credit shop.service:3",
        ),
        (
            "Environment=A=\\q NODE_ENV=production",
            "dev by express.env",
        ),
        ("Environment=\"NODE_ENV=production", "dev by express.env"),
        (
            "UnsetEnvironment=NODE_ENV\nEnvironment=NODE_ENV=production",
            "dev by express.env",
        ),
        (
            "UnsetEnvironment=NODE_ENV=production\nEnvironment=NODE_ENV=production",
            "dev by express.env",
        ),
        (
            "UnsetEnvironment=NODE_ENV=test\nEnvironment=NODE_ENV=production",
            "credit shop.service:4",
        ),
        (
            "UnsetEnvironment=NODE_ENV\nEnvironmentFile=/etc/shop.env",
            "dev by express.env",
        ),
        (
            "EnvironmentFile=/etc/shop.env\nEnvironmentFile=",
            "dev by express.env",
        ),
        ("PassEnvironment=PATH", "dev by express.env"),
        (
            "PassEnvironment=NODE_ENV\nEnvironment=NODE_ENV=test",
            "dev test shop.service:4",
        ),
    ] {
        assert_eq!(said(NODE, more), is, "{more:?}");
    }
}

/// Each looks settled and is decided by something no file here holds.
#[test]
fn what_no_file_here_settles_is_neither_a_credit_nor_a_finding() {
    for more in [
        // It takes the place of what `Environment=` says, wherever the two stand.
        "EnvironmentFile=/etc/shop.env\nEnvironment=NODE_ENV=production",
        "Environment=NODE_ENV=production\nEnvironmentFile=-/etc/shop.env",
        "EnvironmentFile=/etc/shop.env",
        "PassEnvironment=PATH NODE_ENV",
        "Environment=NODE_ENV=%i",
        "Environment=NODE_ENV=production\nEnvironment=NODE_ENV=%i",
        "Environment=NODE_ENV=${MODE}",
        "Environment=NODE_ENV=@MODE@",
        "Environment=\"NODE_ENV={{ mode }}\"",
        "Environment=\"NODE_ENV=production \"",
        "Environment=NODE_ENV=\\x70roduction",
        "Environment=NODE_ENV=production\nUnsetEnvironment=%i",
    ] {
        let said = said(NODE, more);
        assert!(said.starts_with("unknown: "), "{more}: {said}");
    }
}

#[test]
fn a_command_that_can_set_it_too_is_read_for_that() {
    let set = "Environment=NODE_ENV=production";
    for (command, more, is) in [
        (
            "/usr/bin/env NODE_ENV=production node app.js",
            "",
            "credit shop.service:2",
        ),
        (
            "/usr/bin/env NODE_ENV=test node app.js",
            set,
            "dev test shop.service:2",
        ),
        (
            "/usr/bin/env PORT=80 /usr/bin/node app.js",
            set,
            "credit shop.service:3",
        ),
        ("/usr/bin/env node app.js", "", "dev by express.env"),
        (
            "@/usr/bin/env NODE_ENV=production node app.js",
            "",
            "dev by express.env",
        ),
        ("-/usr/bin/node22 app.js", "", "dev by express.env"),
        ("/usr/bin/nodejs app.js", "", "dev by express.env"),
        ("/usr/bin/npm start", set, "credit shop.service:3"),
        (
            "/bin/sh -c 'cd /srv && node app.js'",
            set,
            "credit shop.service:3",
        ),
        ("/srv/start", set, "credit shop.service:3"),
        // One of two commands that runs without it is enough.
        (
            "/usr/bin/env NODE_ENV=production node a.js ; /usr/bin/node b.js",
            "",
            "dev by express.env",
        ),
        (
            "/usr/bin/env NODE_ENV=production node a.js\nExecStart=/usr/bin/node b.js",
            "",
            "dev by express.env",
        ),
    ] {
        assert_eq!(said(command, more), is, "{command} {more}");
    }
    for (command, more) in [
        ("/usr/bin/env -i node app.js", set),
        ("/usr/bin/env -u NODE_ENV node app.js", set),
        ("/bin/sh -c 'NODE_ENV=test node app.js'", set),
        ("/bin/bash -lc 'node app.js'", ""),
        ("|/usr/bin/node app.js", ""),
        ("/usr/bin/npm start", ""),
        (
            "/usr/bin/node /usr/lib/node_modules/npm/bin/npm-cli.js start",
            "",
        ),
        ("/usr/bin/pm2-runtime app.js", set),
        ("/usr/bin/pm2-runtime app.js", ""),
        ("/bin/sh -c 'exec pm2-runtime app.js'", ""),
        ("/usr/bin/node /usr/bin/pm2 start app.js", set),
        ("/usr/bin/docker compose up", set),
        ("/usr/bin/sudo -u app node app.js", set),
        ("/usr/bin/node --env-file=.env app.js", ""),
        ("/usr/bin/node -r dotenv/config app.js", ""),
    ] {
        let said = said(command, more);
        assert!(said.starts_with("unknown: "), "{command} {more}: {said}");
    }
}

#[test]
fn what_the_apps_own_package_says_leaves_it_open() {
    let start = |script: &str| {
        format!(r#"{{"dependencies":{{"express":"5"}},"scripts":{{"start":"{script}"}}}}"#)
    };
    let set = "Environment=NODE_ENV=production";
    let own = start("NODE_ENV=development node app.js");
    assert!(with(&own, "/usr/bin/npm start", set).contains("sets NODE_ENV itself"));
    assert_eq!(
        with(&start("node app.js"), "/usr/bin/npm start", set),
        "credit shop.service:3"
    );
    // The script is not what `node app.js` runs.
    assert_eq!(with(&own, NODE, set), "credit shop.service:3");
    assert_eq!(with(&own, NODE, ""), "dev by express.env");
    let dotenv = r#"{"dependencies":{"express":"5","dotenv":"17"}}"#;
    assert!(with(dotenv, NODE, "").contains("loads settings from a file"));
    // dotenv leaves what is set already.
    assert_eq!(with(dotenv, NODE, set), "credit shop.service:3");
    let any = r#"{"dependencies":{"express":">=4"}}"#;
    assert!(with(any, NODE, "").contains("not one major version"));
}

#[test]
fn a_drop_in_counts_and_one_kept_elsewhere_leaves_it_open() {
    let plain = service(NODE, "");
    let set = service(NODE, "Environment=NODE_ENV=production");
    let env = |value: &str| format!("[Service]\nEnvironment={value}\n");
    let two = |service: &str, file: &str, drop: &str| {
        let all = all(&[
            ("package.json", EXPRESS),
            ("shop.service", service),
            (file, drop),
        ]);
        assert_eq!(all.len(), 1, "{all:?}");
        all[0].clone()
    };
    let beside = "shop.service.d/a.conf";
    assert_eq!(
        two(&plain, beside, &env("NODE_ENV=production")),
        format!("credit {beside}:2")
    );
    assert_eq!(
        two(&set, beside, &env("NODE_ENV=test")),
        format!("dev test {beside}:2")
    );
    assert_eq!(two(&set, beside, &env("PORT=80")), "credit shop.service:3");
    let elsewhere = "over/shop.service.d/a.conf";
    for drop in [
        env("NODE_ENV=test"),
        env(""),
        "[Service]\nEnvironmentFile=/x\n".to_owned(),
    ] {
        assert!(
            two(&set, elsewhere, &drop).starts_with("unknown: "),
            "{drop}"
        );
        assert!(
            two(&plain, elsewhere, &drop).starts_with("unknown: "),
            "{drop}"
        );
    }
    assert_eq!(
        two(&set, elsewhere, &env("PORT=80")),
        "credit shop.service:3"
    );
    let strange = "[Service]\n{% if x %}\nRestart=always\n";
    assert!(two(&set, elsewhere, strange).starts_with("unknown: "));
    // A file another program fills in first.
    let filled = service(NODE, "{% if x %}\nEnvironment=NODE_ENV=production");
    assert!(all(&[("package.json", EXPRESS), ("shop.service", &filled)])[0].starts_with("unknown"));
}

#[test]
fn a_service_that_starts_something_else_is_none_of_the_rules() {
    let other = service(
        "/usr/bin/python3 worker.py",
        "EnvironmentFile=/etc/worker.env",
    );
    let app = service(NODE, "Environment=NODE_ENV=production");
    let both = [
        ("package.json", EXPRESS),
        ("worker.service", &other),
        ("shop.service", &app),
    ];
    assert_eq!(all(&both), ["credit shop.service:3"]);
    // Alone, it leaves the app with nothing that is known to start it, which is said once.
    let alone = all(&both[..2]);
    assert!(
        alone.len() == 1 && alone[0].contains("starts Node.js, or sets NODE_ENV"),
        "{alone:?}"
    );
    // With no Express app there is nothing to ask.
    assert!(all(&[("shop.service", &app)]).is_empty());
}

#[test]
fn a_container_and_a_service_are_each_judged() {
    let app = service(NODE, "");
    let docker = "FROM node:22\nENV NODE_ENV=production\nUSER 1000\n";
    let said = all(&[
        ("package.json", EXPRESS),
        ("Dockerfile", docker),
        ("shop.service", &app),
    ]);
    assert_eq!(said, ["credit Dockerfile:2", "dev by express.env"]);
}

#[test]
fn a_line_is_taken_apart_as_systemd_does() {
    let read = |words: &[&str]| -> Vec<Word> {
        words.iter().map(|w| Word::Read((*w).to_owned())).collect()
    };
    for (line, words) in [
        (
            r#"A=b "C=d e" 'F=g "h"'"#,
            &["A=b", "C=d e", "F=g \"h\""][..],
        ),
        (r"A=b\sc D\\=\'", &["A=b c", r"D\='"]),
        (r#"A="b c"d "" E"#, &["A=b cd", "", "E"]),
        (r"A=1 B=\q C=2", &["A=1"]),
        (r#"A=1 "B=2"#, &["A=1"]),
        (r"A=1 B=2\", &["A=1"]),
    ] {
        assert_eq!(assignments(line), read(words), "{line}");
    }
    let open = [Word::Read("A=1".to_owned()), Word::Unsure];
    assert_eq!(assignments(r"A=1 B=\x41 C=2"), open);
}
