//! A compose service that mounts one of the host's own folders is a finding: High when it may change the folder, and
//! Medium when the mount is read-only and the folder holds what is private to the host. A read-only mount of a folder
//! that holds nothing private (`/proc`, `/sys`) is no finding and stays named as read past, as does a folder that is
//! not on the list; a mode `cv` cannot read is not assessed; and a volume the file binds to a path of the host is read
//! as that path (backlog 0928). Before, `cv check` named each of these mounts as read past and had no finding.

use crate::compose::{self, Mount};
use crate::defaults::Table;
use crate::outcome::{Assessed, Outcome};
use crate::rules::{COMPOSE_DOCKER_SOCKET, COMPOSE_HOST_READABLE, COMPOSE_HOST_WRITABLE};
use crate::{Checked, check};
use std::collections::BTreeMap;

fn run(test: &str, compose: &str) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-compose-host-folder-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("compose.yaml"),
        crate::sample_tests::hardened(compose),
    )
    .unwrap();
    let checked = check(&root, &Table::load().expect("the table of defaults loads"));
    let _ = std::fs::remove_dir_all(&root);
    checked
}

/// One service, `web`, with `volumes` (already indented under it) added, and `top` after the services.
fn file(volumes: &str, top: &str) -> String {
    format!("services:\n  web:\n    image: shop/web:1.4\n    user: \"1000\"\n{volumes}{top}")
}

fn of<'a>(checked: &'a Checked, rule: &str) -> Vec<&'a Assessed> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule)
        .collect()
}

fn past(checked: &Checked) -> Vec<&str> {
    checked
        .read_past
        .iter()
        .flat_map(|p| p.settings.iter().map(String::as_str))
        .collect()
}

/// What one short-form mount is read as.
fn mount(entry: &str) -> Mount {
    let text = file(&format!("    volumes:\n      - \"{entry}\"\n"), "");
    let document = sv_yaml::parse_marking_aliases(&text).unwrap();
    let web = document.get("services").unwrap().get("web").unwrap();
    let mounts = compose::mounts(web, &BTreeMap::new());
    assert_eq!(mounts.len(), 1, "{entry}: {mounts:?}");
    mounts[0].2
}

#[test]
fn the_control_ordinary_mounts_and_what_a_monitoring_agent_reads_are_no_finding_and_are_named_as_read_past()
 {
    // Without this, every "is a finding" below would pass on a rule that finds every mount from the host's top.
    let checked = run(
        "control",
        &file(
            "    volumes:\n      - ./data:/data\n      - /srv/shop/uploads:/uploads\n      - /etc/localtime:/etc/localtime:ro\n      \
             - /etc/nginx/conf.d:/etc/nginx/conf.d\n      - /home/ana/shop:/app\n      - /proc:/host/proc:ro\n      \
             - /sys:/host/sys:ro\n      - /etc/passwd:/etc/passwd:ro\n      - /var/lib/docker/volumes/shop/_data:/data2\n",
            "",
        ),
    );
    assert!(of(&checked, COMPOSE_HOST_WRITABLE.id).is_empty());
    assert!(of(&checked, COMPOSE_HOST_READABLE.id).is_empty());
    assert!(
        checked.evidence.findings.is_empty(),
        "{:?}",
        checked.evidence.findings
    );
    assert_eq!(
        past(&checked),
        [
            "volumes: ./data:/data",
            "volumes: /srv/shop/uploads:/uploads",
            "volumes: /etc/localtime:/etc/localtime:ro",
            "volumes: /etc/nginx/conf.d:/etc/nginx/conf.d",
            "volumes: /home/ana/shop:/app",
            "volumes: /proc:/host/proc:ro",
            "volumes: /sys:/host/sys:ro",
            "volumes: /etc/passwd:/etc/passwd:ro",
            "volumes: /var/lib/docker/volumes/shop/_data:/data2",
        ]
    );
}

#[test]
fn a_writable_mount_of_a_host_folder_is_a_high_finding_and_a_read_only_one_of_private_files_a_medium_one()
 {
    let checked = run(
        "both",
        &file(
            "    volumes:\n      - ./data:/data\n      - /etc:/host-etc\n      - /proc:/host/proc\n      \
             - /var/lib/docker/containers:/var/lib/docker/containers:ro\n      - /sys:/host/sys:ro\n",
            "",
        ),
    );
    let writable = of(&checked, COMPOSE_HOST_WRITABLE.id);
    assert_eq!(writable.len(), 1, "{writable:?}");
    let Outcome::SetUnsafe { value, at } = &writable[0].outcome else {
        panic!("{:?}", writable[0].outcome);
    };
    assert_eq!(
        value,
        "/etc:/host-etc (the host's settings, its accounts and passwords among them), /proc:/host/proc (the host's \
         kernel and its settings)"
    );
    assert_eq!((at.file.as_str(), at.line), ("compose.yaml", 7));
    let readable = of(&checked, COMPOSE_HOST_READABLE.id);
    assert_eq!(readable.len(), 1, "{readable:?}");
    let Outcome::SetUnsafe { value, at } = &readable[0].outcome else {
        panic!("{:?}", readable[0].outcome);
    };
    assert_eq!(
        value,
        "/var/lib/docker/containers:/var/lib/docker/containers:ro (the files of every container on the host)"
    );
    assert_eq!(at.line, 9);
    let mut findings: Vec<(&str, sv_core::Severity)> = checked
        .evidence
        .findings
        .iter()
        .map(|f| (f.rule_id.as_str(), f.severity))
        .collect();
    findings.sort_by_key(|f| f.0);
    assert_eq!(
        findings,
        [
            (COMPOSE_HOST_READABLE.id, sv_core::Severity::Medium),
            (COMPOSE_HOST_WRITABLE.id, sv_core::Severity::High),
        ]
    );
    assert!(
        checked
            .evidence
            .findings
            .iter()
            .all(|f| f.requirement_ids.is_empty()),
        "no requirement asks this of a container, so none is cited"
    );
    // What a rule spoke of is not said a second time; the app's own folder and the read-only `/sys` still are.
    assert_eq!(
        past(&checked),
        ["volumes: ./data:/data", "volumes: /sys:/host/sys:ro"]
    );
}

#[test]
fn a_mount_is_read_as_what_it_is_by_its_folder_and_its_mode() {
    // Private to the host: a finding read-only too.
    for private in [
        "/etc",
        "/etc/shadow",
        "/etc/gshadow",
        "/etc/ssh",
        "/etc/ssh/sshd_config",
        "/root",
        // Root's own keys are the key rule's since backlog 0929; what else is in the folder is still the host's.
        "/root/.ssh/known_hosts",
        "/home",
        "/var",
        "/var/lib",
        "/var/lib/docker",
        "/var/lib/docker/containers",
        "/var/lib/containerd",
        "/var/lib/kubelet/pods",
        "/etc/../etc/./shadow",
    ] {
        assert!(
            matches!(mount(&format!("{private}:/x")), Mount::HostWritable(_)),
            "{private}"
        );
        assert!(
            matches!(mount(&format!("{private}:/x:ro")), Mount::HostReadable(_)),
            "{private}, read-only"
        );
        assert!(
            matches!(mount(&format!("{private}:/x:z,ro")), Mount::HostReadable(_)),
            "{private}, read-only among other options"
        );
        assert!(
            matches!(mount(&format!("{private}:/x:rw")), Mount::HostWritable(_)),
            "{private}, said to be writable"
        );
        // A mode a variable fills in is never read as read-only.
        assert_eq!(
            mount(&format!("{private}:/x:${{MODE}}")),
            Mount::ModeUnclear,
            "{private}"
        );
    }
    // The host's, with nothing private in it: a finding only when it may be changed.
    for open in [
        "/proc",
        "/proc/sys/kernel",
        "/sys",
        "/sys/fs/cgroup",
        "/dev",
        "/boot",
        "/boot/efi",
        "/usr",
        "/usr/bin",
        "/usr/local",
        "/bin",
        "/sbin",
        "/lib",
        "/lib64",
        "/etc/passwd",
        "/etc/group",
        "/etc/sudoers",
        "/etc/sudoers.d/ops",
        "/etc/pam.d",
        "/etc/crontab",
        "/etc/cron.d",
        "/etc/cron.daily/backup",
        "/etc/systemd/system",
        "/etc/ld.so.preload",
        "/var/spool/cron/crontabs",
        // A list of public keys is not private, wherever it is (backlog 0930); changing it adds a way in.
        "/root/.ssh/authorized_keys",
    ] {
        assert!(
            matches!(mount(&format!("{open}:/x")), Mount::HostWritable(_)),
            "{open}"
        );
        assert_eq!(
            mount(&format!("{open}:/x:ro")),
            Mount::Other,
            "{open}, read-only"
        );
    }
    // Not on the list, writable or not: the app's own folders, a single file of `/etc` that is not one of those above,
    // a folder under a listed one that may be the app's, and a path that is not written whole from the host's top.
    for other in [
        "./etc",
        "etc",
        "/srv/etc",
        "/etc/localtime",
        "/etc/nginx",
        "/etc/letsencrypt",
        "/etc/ssl/certs",
        // A person's home folder whole is a finding since backlog 0930; a folder in it may be the app's own.
        "/home/ana/shop",
        "/home/ana/.ssh/known_hosts",
        "/root/app/data",
        "/usr/share/zoneinfo",
        "/usr/local/share/app",
        "/var/www",
        "/var/log",
        "/var/lib/postgresql",
        "/var/lib/docker/volumes/shop/_data",
        "/dev/shm",
        "/opt/app",
        "/tmp",
        "//etc",
        "${ROOT}/etc",
        "pgdata",
    ] {
        assert_eq!(mount(&format!("{other}:/x")), Mount::Other, "{other}");
    }
    // The socket's own rule still has the folders that hold the socket, whatever their mode.
    for holds in ["/", "/run", "/var/run"] {
        assert_eq!(
            mount(&format!("{holds}:/x:ro")),
            Mount::HoldsSocket,
            "{holds}"
        );
    }
    // A folder whose last part a variable fills in is not a path cv can read: the socket's rule says so.
    assert_eq!(mount("/etc/${NAME}:/x"), Mount::Unclear);
}

#[test]
fn the_long_form_is_read_the_same_way_with_read_only_as_its_mode() {
    let checked = run(
        "long",
        &file(
            "    volumes:\n      - type: bind\n        source: /etc\n        target: /host-etc\n        read_only: true\n      \
             - type: bind\n        source: /root\n        target: /host-root\n      - type: bind\n        source: /home\n        \
             target: /host-home\n        read_only: ${RO}\n      - type: bind\n        source: /sys\n        target: /host/sys\n        \
             read_only: yes\n",
            "",
        ),
    );
    let Outcome::SetUnsafe { value, at } = &of(&checked, COMPOSE_HOST_WRITABLE.id)[0].outcome
    else {
        panic!("the mount of `/root` says nothing of read-only, so it may be written to");
    };
    assert_eq!(
        value,
        "/root:/host-root (the home folder of the host's root user)"
    );
    assert_eq!(at.line, 10);
    let Outcome::SetUnsafe { value, at } = &of(&checked, COMPOSE_HOST_READABLE.id)[0].outcome
    else {
        panic!("the read-only mount of `/etc` is a finding of its own");
    };
    assert_eq!(
        value,
        "/etc:/host-etc:ro (the host's settings, its accounts and passwords among them)"
    );
    assert_eq!(at.line, 6);
    // Read-only, and nothing private: read past, in the words the short form would have.
    assert_eq!(past(&checked), ["volumes: /sys:/host/sys:ro"]);
}

#[test]
fn a_mode_cv_cannot_read_is_not_assessed_and_never_read_as_read_only() {
    for (name, volumes, said) in [
        (
            "short",
            "    volumes:\n      - /etc:/host-etc:${MODE}\n",
            "`/etc:/host-etc:${MODE}` (compose.yaml line 6)",
        ),
        (
            "long",
            "    volumes:\n      - type: bind\n        source: /var/lib/docker\n        target: /d\n        read_only: ${RO}\n",
            "`/var/lib/docker:/d` (compose.yaml line 6)",
        ),
    ] {
        let checked = run(name, &file(volumes, ""));
        let writable = of(&checked, COMPOSE_HOST_WRITABLE.id);
        assert_eq!(writable.len(), 1, "{name}: {writable:?}");
        let Outcome::Unknown { why } = &writable[0].outcome else {
            panic!("{name}: {:?}", writable[0].outcome);
        };
        assert!(
            why.contains(said) && why.contains("cannot read whether the mount is read-only"),
            "{name}: {why}"
        );
        assert!(of(&checked, COMPOSE_HOST_READABLE.id).is_empty(), "{name}");
        assert!(checked.evidence.findings.is_empty(), "{name}");
        assert!(past(&checked).is_empty(), "{name}: {:?}", past(&checked));
    }
    // A source a variable fills in is the socket rule's to say, now in words that cover both.
    let checked = run(
        "source",
        &file("    volumes:\n      - ${HOST_ETC}:/host-etc\n", ""),
    );
    let Outcome::Unknown { why } = &of(&checked, COMPOSE_DOCKER_SOCKET.id)[0].outcome else {
        panic!("a source from a variable is not assessed");
    };
    assert!(
        why.contains(
            "whether it is the Docker socket, one of the host's own folders, or a place where keys are kept"
        ),
        "{why}"
    );
}

#[test]
fn a_named_volume_the_file_binds_to_a_host_path_is_read_as_that_path() {
    let top = "volumes:\n  hostetc:\n    driver: local\n    driver_opts:\n      type: none\n      o: bind,rw\n      device: /etc\n  \
               sock:\n    driver_opts:\n      type: none\n      o: bind\n      device: /var/run/docker.sock\n  \
               appdata:\n    driver_opts:\n      type: none\n      o: bind\n      device: /srv/shop/data\n  \
               shared:\n    driver_opts:\n      type: nfs\n      o: addr=10.0.0.5,rw\n      device: \":/etc\"\n  plain: {}\n";
    let checked = run(
        "bound",
        &file(
            "    volumes:\n      - hostetc:/host-etc:ro\n      - type: volume\n        source: hostetc\n        target: /e\n      \
             - sock:/s\n      - appdata:/data\n      - shared:/shared\n      - plain:/p\n",
            top,
        ),
    );
    let Outcome::SetUnsafe { value, at } = &of(&checked, COMPOSE_HOST_WRITABLE.id)[0].outcome
    else {
        panic!("the long form says nothing of read-only");
    };
    assert_eq!(
        value,
        "hostetc:/e (a volume bound to /etc at the top of the file) (the host's settings, its accounts and passwords \
         among them)"
    );
    assert_eq!(at.line, 7);
    let Outcome::SetUnsafe { value, .. } = &of(&checked, COMPOSE_HOST_READABLE.id)[0].outcome
    else {
        panic!("the short form is read-only");
    };
    assert_eq!(
        value,
        "hostetc:/host-etc:ro (a volume bound to /etc at the top of the file) (the host's settings, its accounts and \
         passwords among them)"
    );
    // The socket's rule reads the path a volume is bound to, too.
    let Outcome::SetUnsafe { value, .. } = &of(&checked, COMPOSE_DOCKER_SOCKET.id)[0].outcome
    else {
        panic!("a volume bound to the socket is the socket");
    };
    assert_eq!(
        value,
        "sock:/s (a volume bound to /var/run/docker.sock at the top of the file)"
    );
    // A volume bound to the app's own folder, one on another computer, and a plain one are not the host's folders.
    assert_eq!(
        past(&checked),
        [
            "volumes: appdata:/data (a volume bound to /srv/shop/data at the top of the file)",
            "volumes: shared:/shared",
            "volumes: plain:/p",
        ]
    );
}
