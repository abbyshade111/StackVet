//! Who a systemd service runs as (backlog 1053). What systemd 255 makes of each file here is what its own
//! `systemd-analyze security` says of it, but for `+` and `!`, which are its manual's words.

use crate::outcome::Outcome;
use crate::unit::Layer;
use crate::{Checked, check, defaults};
use sv_frameworks::scratch::Scratch;

fn checked(files: &[(&str, &str)]) -> Checked {
    let root = Scratch::new("cv-systemd");
    for (path, text) in files {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    check(root.path(), &defaults::Table::load().unwrap())
}

fn of(checked: &Checked) -> Vec<(&str, &Outcome)> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == "cv.service-root")
        .map(|a| (a.unit.as_str(), &a.outcome))
        .collect()
}

/// A service that runs one command, with `more` in its `[Service]` section from line 5 on.
fn service(more: &str) -> String {
    format!("[Unit]\nDescription=Shop\n[Service]\nExecStart=/usr/bin/node app.js\n{more}\n")
}

/// What the rule says of `shop.service` with the drop-ins named beside it, as one line.
fn said(text: &str, drops: &[(&str, &str)]) -> String {
    let mut files = vec![("shop.service", text)];
    files.extend(drops);
    let checked = checked(&files);
    let all = of(&checked);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].0, "the systemd service shop.service");
    match all[0].1 {
        Outcome::SetSafe { value, at } => format!("credit {value} {}:{}", at.file, at.line),
        Outcome::SetUnsafe { value, at } => format!("root {value} {}:{}", at.file, at.line),
        Outcome::MissingDefaultUnsafe { defaults } => format!("root by {}", defaults[0].id),
        Outcome::Unknown { why } => format!("unknown: {why}"),
        other => panic!("{other:?}"),
    }
}

fn alone(more: &str) -> String {
    said(&service(more), &[])
}

#[test]
fn a_service_runs_as_root_unless_it_names_an_account() {
    for (more, is) in [
        ("", "root by systemd.user"),
        ("User=root", "root root shop.service:5"),
        ("User=0", "root 0 shop.service:5"),
        ("User=app", "credit app shop.service:5"),
        ("User=1000", "credit 1000 shop.service:5"),
        ("DynamicUser=yes", "credit DynamicUser=yes shop.service:5"),
        ("DynamicUser=no", "root by systemd.user"),
        // An account that is there already is the one it takes, and root always is.
        ("DynamicUser=yes\nUser=root", "root root shop.service:6"),
    ] {
        assert_eq!(alone(more), is, "{more}");
    }
}

/// The file is read as systemd reads it, so nothing beside the setting that counts is taken for it.
#[test]
fn only_the_setting_systemd_goes_by_counts() {
    for (more, is) in [
        ("User=app\nUser=root", "root root shop.service:6"),
        ("User=root\nUser=app", "credit app shop.service:6"),
        ("User=app\nUser=", "root by systemd.user"),
        ("#User=app", "root by systemd.user"),
        (" ; User=app", "root by systemd.user"),
        ("user=app", "root by systemd.user"),
        ("[Install]\nUser=app", "root by systemd.user"),
        ("[service]\nUser=app", "root by systemd.user"),
        (
            "[Install]\nAlias=x\n[Service]\nUser=app",
            "credit app shop.service:8",
        ),
        ("Environment=A=b \\\nUser=app", "root by systemd.user"),
        ("Environment=A=b\\\\\nUser=app", "credit app shop.service:6"),
        ("User=\\\n# User=root\n  app", "credit app shop.service:5"),
        ("  User = app  ", "credit app shop.service:5"),
        ("DynamicUser=yes\nDynamicUser=off", "root by systemd.user"),
        ("Environment=\"User=app\"", "root by systemd.user"),
    ] {
        assert_eq!(alone(more), is, "{more:?}");
    }
    let windows = service("User=app").replace('\n', "\r\n");
    assert_eq!(
        said(&format!("\u{feff}{windows}"), &[]),
        "credit app shop.service:5"
    );
}

/// Each of these looks like an account of its own at a glance, and none is one that cv can vouch for.
#[test]
fn an_account_cv_cannot_read_is_never_credited() {
    for more in [
        "User=00",
        "User=app:app",
        "User=\"app\"",
        "User=%i",
        "User=$APP_USER",
        "User=@USER@",
        "User=a b",
        "User=65535",
        "User=4294967296",
        "User=-1",
        // Refused where it stands, though a good one follows.
        "User=%i\nUser=app",
        "DynamicUser=maybe",
        "User=app\nDynamicUser=",
    ] {
        let said = alone(more);
        assert!(said.starts_with("unknown: "), "{more}: {said}");
    }
}

#[test]
fn a_service_with_an_account_that_holds_the_computer_all_the_same_is_never_credited() {
    let start = |command: &str| {
        let text = service("User=app").replace("/usr/bin/node app.js", command);
        assert!(text.contains(command));
        said(&text, &[])
    };
    assert_eq!(
        start("+/usr/bin/node app.js"),
        "root ExecStart=+/usr/bin/node shop.service:4"
    );
    assert_eq!(
        start("-@+/usr/bin/node node"),
        "root ExecStart=-@+/usr/bin/node shop.service:4"
    );
    assert_eq!(
        start("\"+/usr/bin/node\" app.js"),
        "root ExecStart=+/usr/bin/node shop.service:4"
    );
    assert_eq!(
        start("/bin/true ; +/usr/bin/node app.js"),
        "root ExecStart=+/usr/bin/node shop.service:4"
    );
    assert!(start("!/usr/bin/node app.js").contains("starts as root, whatever `User` says"));
    assert_eq!(
        start("!/usr/bin/one ; +/usr/bin/node app.js"),
        "root ExecStart=+/usr/bin/node shop.service:4"
    );
    assert_eq!(
        start("!/usr/bin/one\nExecStart=+/usr/bin/node app.js"),
        "root ExecStart=+/usr/bin/node shop.service:5"
    );
    // None of these is a mark: `!!` does nothing on a computer of today, and the others are the command's own words.
    for command in [
        "!!/usr/bin/node app.js",
        "-/usr/bin/node app.js",
        "/usr/bin/node app.js +x !y",
        "/bin/sh -c \"true ; +x\"",
        "/usr/bin/node a \\; +b",
        "/bin/sh -c \"echo \\\" ; +x\"",
    ] {
        assert_eq!(start(command), "credit app shop.service:5", "{command}");
    }
    for more in [
        "ExecStartPre=+/bin/mkdir /run/shop",
        "ExecStartPre=/bin/true\nExecStartPre=-!/bin/mkdir /run/shop",
        "PermissionsStartOnly=yes\nExecStartPre=/bin/mkdir /run/shop",
        "Group=docker",
        "SupplementaryGroups=www-data disk",
        "SupplementaryGroups=docker\nSupplementaryGroups=www-data",
        "Group=%i",
        "AmbientCapabilities=CAP_SYS_ADMIN",
        "AmbientCapabilities=~CAP_NET_ADMIN",
        "AmbientCapabilities=CAP_NET_BIND_SERVICE\nAmbientCapabilities=CAP_SETUID",
    ] {
        for user in ["User=app", "DynamicUser=yes"] {
            let said = alone(&format!("{user}\n{more}"));
            assert!(said.starts_with("unknown: "), "{user} {more}: {said}");
        }
    }
    for more in [
        "ExecStartPre=/bin/true",
        "ExecStartPre=+/bin/mkdir /run/shop\nExecStartPre=",
        "PermissionsStartOnly=yes",
        "Group=www-data",
        "SupplementaryGroups=docker\nSupplementaryGroups=\nSupplementaryGroups=www-data",
        "AmbientCapabilities=cap_net_bind_service",
    ] {
        assert_eq!(
            alone(&format!("User=app\n{more}")),
            "credit app shop.service:5",
            "{more}"
        );
    }
}

/// Who the app runs as is settled elsewhere, so neither root nor an account of its own says anything of it.
#[test]
fn a_service_that_starts_a_container_or_changes_user_itself_is_not_judged() {
    for command in [
        "/usr/bin/docker compose up",
        "/bin/sh -c 'cd /srv && docker run shop'",
        "/usr/bin/env podman run shop",
        "-/usr/sbin/runuser -u app -- node app.js",
        "/srv/venv/bin/gunicorn --user app shop",
        "/srv/venv/bin/gunicorn --user=app shop",
    ] {
        for user in ["", "User=root", "User=app"] {
            let text = service(user).replace("/usr/bin/node app.js", command);
            let said = said(&text, &[]);
            assert!(
                said.starts_with("unknown: it runs `"),
                "{user} {command}: {said}"
            );
        }
    }
    let none = said("[Service]\nType=oneshot\nUser=app\n", &[]);
    assert!(none.contains("names no command"), "{none}");
}

#[test]
fn a_service_a_person_runs_for_themselves_is_not_called_root() {
    let wanted = |by: &str| alone(&format!("[Install]\nWantedBy={by}"));
    assert!(wanted("default.target").contains("a person runs for themselves"));
    assert_eq!(wanted("multi-user.target"), "root by systemd.user");
    assert_eq!(
        wanted("default.target multi-user.target"),
        "root by systemd.user"
    );
    let root = alone("User=root\n[Install]\nWantedBy=default.target");
    assert_eq!(root, "root root shop.service:5");
    for folder in ["etc/systemd/user", "home/.config/systemd/user"] {
        let file = format!("{folder}/shop.service");
        let checked = checked(&[(&file, &service("User=root"))]);
        assert!(
            matches!(of(&checked)[0].1, Outcome::Unknown { .. }),
            "{folder}"
        );
    }
}

#[test]
fn a_drop_in_beside_a_service_changes_it_in_systemds_order() {
    let app = "[Service]\nUser=app\n";
    let root = "[Service]\nUser=root\n";
    let plain = service("");
    let one = |file: &str| said(&plain, &[(file, app)]);
    assert_eq!(
        one("shop.service.d/user.conf"),
        "credit app shop.service.d/user.conf:2"
    );
    assert_eq!(
        one("service.d/user.conf"),
        "credit app service.d/user.conf:2"
    );
    for not in [
        "shop.service.d/user.txt",
        "shop.d/user.conf",
        "web.service.d/user.conf",
        "shop@.service.d/user.conf",
    ] {
        assert_eq!(one(not), "root by systemd.user", "{not}");
    }
    // By the names of the files, whichever folder each is in.
    let two = |a: &str, b: &str| said(&plain, &[(a, app), (b, root)]);
    assert_eq!(
        two("service.d/20.conf", "shop.service.d/10.conf"),
        "credit app service.d/20.conf:2"
    );
    assert_eq!(
        two("shop.service.d/10.conf", "service.d/20.conf"),
        "root root service.d/20.conf:2"
    );
    assert_eq!(
        two("shop.service.d/20.conf", "service.d/10.conf"),
        "credit app shop.service.d/20.conf:2"
    );
    // Of two by one name, only the one in the service's own folder counts.
    assert_eq!(
        two("shop.service.d/a.conf", "service.d/a.conf"),
        "credit app shop.service.d/a.conf:2"
    );
    // One can take back what the service says.
    assert_eq!(
        said(
            &service("User=app"),
            &[("shop.service.d/a.conf", "[Service]\nUser=\n")]
        ),
        "root by systemd.user"
    );
}

#[test]
fn a_template_and_a_name_with_dashes_take_their_own_drop_ins() {
    let app = "[Service]\nUser=app\n";
    let plain = service("");
    for (file, drop, credited) in [
        ("shop@.service", "shop@.service.d/a.conf", true),
        ("shop@1.service", "shop@.service.d/a.conf", true),
        ("shop@1.service", "shop@1.service.d/a.conf", true),
        ("shop@.service", "shop@1.service.d/a.conf", false),
        ("a-b-c.service", "a-b-.service.d/a.conf", true),
        ("a-b-c.service", "a-.service.d/a.conf", true),
        ("a-b-c.service", "a-b.service.d/a.conf", false),
    ] {
        let checked = checked(&[(file, &plain), (drop, app)]);
        let is = matches!(of(&checked)[0].1, Outcome::SetSafe { .. });
        assert_eq!(is, credited, "{file} with {drop}");
        // One that changes no service here is said to.
        assert_eq!(
            checked.in_part.len(),
            usize::from(!credited),
            "{:?}",
            checked.in_part
        );
    }
}

/// What may change the service and was not taken in leaves its credit, and its finding, open.
#[test]
fn a_change_cv_did_not_take_in_leaves_the_service_open() {
    let elsewhere = [("over/shop.service.d/a.conf", "[Service]\nUser=root\n")];
    for more in ["User=app", "User=root", ""] {
        let said = said(&service(more), &elsewhere);
        assert!(
            said.contains("over/shop.service.d/a.conf changes a service by this name"),
            "{said}"
        );
    }
    // One that says nothing of the user changes nothing here.
    let other = [("over/shop.service.d/a.conf", "[Service]\nRestart=always\n")];
    assert_eq!(
        said(&service("User=app"), &other),
        "credit app shop.service:5"
    );

    let root = Scratch::new("cv-systemd-unread");
    std::fs::create_dir_all(root.path().join("shop.service.d")).unwrap();
    std::fs::write(root.path().join("shop.service"), service("User=app")).unwrap();
    std::fs::write(
        root.path().join("shop.service.d/a.conf"),
        [0xff, 0xfe, 0x00],
    )
    .unwrap();
    let unread = check(root.path(), &defaults::Table::load().unwrap());
    assert_eq!(unread.unread.len(), 1, "the drop-in was read: {unread:?}");
    assert!(matches!(of(&unread)[0].1, Outcome::Unknown { .. }));

    // A file another program fills in first: what it writes out stands, and what it leaves out or credits does not.
    for line in [
        "{% if user == 1 %}",
        "{{- with .User }}",
        "<% x = 1 %>",
        "a line of nothing",
    ] {
        for (more, is) in [
            ("User=app", "unknown"),
            ("", "unknown"),
            ("User=root", "root root"),
        ] {
            let said = alone(&format!("{line}\n{more}"));
            assert!(said.starts_with(is), "{line} {more}: {said}");
        }
    }
}

#[test]
fn a_file_of_another_kind_by_such_a_name_is_passed_over() {
    let checked = checked(&[
        (
            "org.shop.service",
            "[D-BUS Service]\nName=org.shop\nExec=/bin/false\nUser=root\n",
        ),
        ("cart.service", "export class Cart {}\n"),
        (
            "nginx.service.d/limits.conf",
            "[Service]\nLimitNOFILE=4096\n",
        ),
    ]);
    assert!(of(&checked).is_empty(), "{checked:?}");
    assert_eq!(
        checked.read,
        [(Layer::Systemd, "nginx.service.d/limits.conf".to_owned())]
    );
    assert!(checked.unread.is_empty(), "{:?}", checked.unread);
    assert!(checked.in_part[0].why.contains("not in the folder"));
}

#[test]
fn what_no_rule_speaks_of_is_named_as_read_past() {
    let checked = checked(&[(
        "shop.service",
        &service("User=app\nRestart=always\nProtectSystem=strict\nPrivateTmp=yes"),
    )]);
    assert_eq!(checked.read_past.len(), 1);
    assert_eq!(
        checked.read_past[0].settings,
        ["ProtectSystem", "PrivateTmp"]
    );
}

/// systemd is told to run no service by a name with a link that leads nowhere.
#[cfg(unix)]
#[test]
fn a_masked_service_is_none_and_another_link_is_not_read() {
    let root = Scratch::new("cv-systemd-links");
    std::os::unix::fs::symlink("/dev/null", root.path().join("off.service")).unwrap();
    std::os::unix::fs::symlink(
        "/usr/lib/systemd/system/x.service",
        root.path().join("x.service"),
    )
    .unwrap();
    let checked = check(root.path(), &defaults::Table::load().unwrap());
    let unread: Vec<&str> = checked.unread.iter().map(|u| u.file.as_str()).collect();
    assert_eq!(unread, ["x.service"]);
}

/// systemd names the account `DynamicUser=` makes after the service, and uses one that is there already.
#[test]
fn a_service_named_root_gets_no_account_of_its_own() {
    for file in ["root.service", "root@.service"] {
        let checked = checked(&[(file, &service("DynamicUser=yes"))]);
        assert!(
            matches!(of(&checked)[0].1, Outcome::Unknown { .. }),
            "{file}"
        );
    }
}

#[test]
fn a_drop_in_kept_in_a_folder_named_nginx_is_systemds() {
    let checked = checked(&[
        ("nginx/nginx.service", &service("")),
        (
            "nginx/nginx.service.d/user.conf",
            "[Service]\nUser=www-data\n",
        ),
    ]);
    assert!(
        matches!(of(&checked)[0].1, Outcome::SetSafe { .. }),
        "{checked:?}"
    );
    assert!(checked.unread.is_empty() && checked.in_part.is_empty());
}
