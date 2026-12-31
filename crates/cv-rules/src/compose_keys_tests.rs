//! A compose service that mounts a folder or file where keys or sign-ins are kept (`~/.ssh`, `~/.aws/credentials`,
//! `~/.kube/config`) is a High finding, read-only or not, since reading a key is the harm. The place is read by its
//! names, in whatever home it is; a file beside the keys that holds none, a home folder whole, and a file that only
//! looks alike are not findings and stay named as read past; and a source `cv` cannot read as a path is not assessed
//! (backlog 0929). Before, `cv check` named each of these mounts as read past and had no finding.

use crate::compose::{self, Mount};
use crate::defaults::Table;
use crate::outcome::{Assessed, Outcome};
use crate::rules::{
    COMPOSE_DOCKER_SOCKET, COMPOSE_HOST_READABLE, COMPOSE_HOST_WRITABLE, COMPOSE_KEYS,
};
use crate::{Checked, check};
use std::collections::BTreeMap;

fn run(test: &str, compose: &str) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-compose-keys-{test}-{}",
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

/// One service, `deploy`, with `volumes` (already indented under it) added, and `top` after the services.
fn file(volumes: &str, top: &str) -> String {
    format!("services:\n  deploy:\n    image: shop/deploy:1.4\n    user: \"1000\"\n{volumes}{top}")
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
    let deploy = document.get("services").unwrap().get("deploy").unwrap();
    let mounts = compose::mounts(deploy, &BTreeMap::new());
    assert_eq!(mounts.len(), 1, "{entry}: {mounts:?}");
    mounts[0].2
}

#[test]
fn the_control_what_sits_beside_the_keys_and_what_only_looks_alike_is_no_finding_and_is_named_as_read_past()
 {
    // Without this, every "is a finding" below would pass on a rule that finds every mount from a home folder.
    let checked = run(
        "control",
        &file(
            "    volumes:\n      - ./data:/data\n      - ~/.ssh/known_hosts:/home/app/.ssh/known_hosts:ro\n      \
             - ~/.aws/config:/home/app/.aws/config:ro\n      - ~/.gitconfig:/home/app/.gitconfig:ro\n      \
             - ~/projects/shop:/app\n      - ./ssh:/keys\n      - ~/.kube/cache:/home/app/.kube/cache\n      \
             - keys:/home/app/.ssh\n",
            "volumes:\n  keys: {}\n",
        ),
    );
    assert!(of(&checked, COMPOSE_KEYS.id).is_empty());
    assert!(
        checked.evidence.findings.is_empty(),
        "{:?}",
        checked.evidence.findings
    );
    assert_eq!(
        past(&checked),
        [
            "volumes: ./data:/data",
            "volumes: ~/.ssh/known_hosts:/home/app/.ssh/known_hosts:ro",
            "volumes: ~/.aws/config:/home/app/.aws/config:ro",
            "volumes: ~/.gitconfig:/home/app/.gitconfig:ro",
            "volumes: ~/projects/shop:/app",
            "volumes: ./ssh:/keys",
            "volumes: ~/.kube/cache:/home/app/.kube/cache",
            // A volume of the app's own, mounted where the container keeps its keys, is not a key from outside.
            "volumes: keys:/home/app/.ssh",
        ]
    );
}

#[test]
fn a_mount_of_a_place_where_keys_are_kept_is_a_high_finding_read_only_or_not() {
    let checked = run(
        "keys",
        &file(
            "    volumes:\n      - ./data:/data\n      - ~/.ssh:/home/app/.ssh:ro\n      \
             - ${HOME}/.aws:/home/app/.aws:ro\n      - /home/ana/.kube/config:/kube/config\n      \
             - ~/.ssh/known_hosts:/known_hosts:ro\n",
            "",
        ),
    );
    let keys = of(&checked, COMPOSE_KEYS.id);
    assert_eq!(keys.len(), 1, "{keys:?}");
    let Outcome::SetUnsafe { value, at } = &keys[0].outcome else {
        panic!("{:?}", keys[0].outcome);
    };
    assert_eq!(
        value,
        "~/.ssh:/home/app/.ssh:ro (SSH keys), ${HOME}/.aws:/home/app/.aws:ro (the keys to an AWS account), \
         /home/ana/.kube/config:/kube/config (the sign-in to Kubernetes clusters)"
    );
    assert_eq!((at.file.as_str(), at.line), ("compose.yaml", 7));
    assert_eq!(checked.evidence.findings.len(), 1);
    let finding = &checked.evidence.findings[0];
    assert_eq!(finding.rule_id, COMPOSE_KEYS.id);
    assert_eq!(finding.severity, sv_core::Severity::High);
    assert!(
        finding.requirement_ids.is_empty(),
        "no requirement asks this of a container, so none is cited"
    );
    // What the rule spoke of is not said a second time; the rest still is.
    assert_eq!(
        past(&checked),
        [
            "volumes: ./data:/data",
            "volumes: ~/.ssh/known_hosts:/known_hosts:ro"
        ]
    );
}

#[test]
fn a_place_is_read_by_its_names_in_whatever_home_it_is() {
    for (source, what) in [
        ("~/.ssh", "SSH keys"),
        ("$HOME/.ssh", "SSH keys"),
        ("${HOME}/.ssh", "SSH keys"),
        ("${USERPROFILE}/.ssh", "SSH keys"),
        ("/home/ana/.ssh", "SSH keys"),
        ("/Users/ana/.ssh", "SSH keys"),
        ("/root/.ssh", "SSH keys"),
        ("./deploy/.ssh", "SSH keys"),
        ("~/.ssh/id_ed25519", "SSH keys"),
        ("~/.ssh/deploy_key", "SSH keys"),
        ("/root/.ssh/id_rsa", "SSH keys"),
        ("~/x/../.ssh/./id_rsa", "SSH keys"),
        ("./keys/id_rsa", "an SSH private key"),
        ("./keys/id_ed25519", "an SSH private key"),
        ("~/.aws", "the keys to an AWS account"),
        ("~/.aws/credentials", "the keys to an AWS account"),
        ("~/.aws/sso/cache", "the keys to an AWS account"),
        ("~/.kube", "the sign-in to Kubernetes clusters"),
        ("~/.kube/config", "the sign-in to Kubernetes clusters"),
        ("~/.azure", "the sign-in to an Azure account"),
        ("~/.gnupg", "GnuPG's private keys"),
        ("~/.gnupg/private-keys-v1.d", "GnuPG's private keys"),
        ("~/.docker", "Docker's sign-ins to registries"),
        ("~/.docker/config.json", "Docker's sign-ins to registries"),
        ("~/.config/gcloud", "the sign-in to a Google Cloud account"),
        (
            "~/.config/gcloud/application_default_credentials.json",
            "the sign-in to a Google Cloud account",
        ),
        ("~/.config/gh", "the sign-in to GitHub"),
        ("~/.config/gh/hosts.yml", "the sign-in to GitHub"),
        ("~/.netrc", "saved passwords or sign-in tokens"),
        ("~/.git-credentials", "saved passwords or sign-in tokens"),
        ("~/.pypirc", "saved passwords or sign-in tokens"),
        ("~/.pgpass", "saved passwords or sign-in tokens"),
    ] {
        // Read-only, writable, and a mode a variable fills in are all the same finding: the key can be read.
        for mode in ["", ":ro", ":rw", ":${MODE}"] {
            assert_eq!(
                mount(&format!("{source}:/x{mode}")),
                Mount::Keys(what),
                "{source}{mode}"
            );
        }
    }
    // Beside the keys, and holding none; a home folder whole, which may hold none; and names that only look alike.
    for other in [
        "~/.ssh/known_hosts",
        "~/.ssh/config",
        "~/.ssh/authorized_keys",
        "~/.ssh/id_ed25519.pub",
        "~/.aws/config",
        "~/.kube/cache",
        "~/.gnupg/pubring.kbx",
        "~/.docker/cli-plugins",
        "~/.config/gcloud/configurations",
        "~/.config",
        // A home folder whole holds no key cv can name; it is the host-folder rules' since backlog 0930.
        "~/projects",
        "/home/ana/shop",
        "~/ssh",
        "~/.sshd",
        "~/aws",
        "~/.npmrc",
        "./certs/server.key",
        "./id_rsa.pub",
        "./netrc",
        "sshkeys",
    ] {
        assert_eq!(mount(&format!("{other}:/x:ro")), Mount::Other, "{other}");
    }
    // The socket's rule comes first, and a last part a variable fills in is not a path cv can read.
    assert_eq!(mount("~/.ssh/docker.sock:/s"), Mount::Socket);
    assert_eq!(mount("~/.ssh/${KEY}:/key"), Mount::Unclear);
    assert_eq!(mount("~/${KEYS}:/keys"), Mount::Unclear);
    // A home folder whole is not this rule's, by its variable or by `~`: it is the host-folder rules' (backlog 0930).
    for home in ["${HOME}", "$HOME/", "~"] {
        assert!(
            matches!(mount(&format!("{home}:/home/app")), Mount::HostWritable(_)),
            "{home}"
        );
    }
}

#[test]
fn roots_own_keys_are_this_rules_and_the_rest_of_roots_folder_is_still_the_hosts() {
    // Backlog 0928 read `/root/.ssh` as a folder of the host: Medium when read-only. A key is a key in whatever home it
    // is kept, so it is this rule's now, and High read-only too.
    let checked = run(
        "root",
        &file(
            "    volumes:\n      - /root/.ssh:/root/.ssh:ro\n      - /root:/host-root:ro\n      \
             - /root/.ssh/authorized_keys:/a\n",
            "",
        ),
    );
    let Outcome::SetUnsafe { value, .. } = &of(&checked, COMPOSE_KEYS.id)[0].outcome else {
        panic!("root's keys, read-only, are a finding");
    };
    assert_eq!(value, "/root/.ssh:/root/.ssh:ro (SSH keys)");
    let Outcome::SetUnsafe { value, .. } = &of(&checked, COMPOSE_HOST_READABLE.id)[0].outcome
    else {
        panic!("root's home folder whole is still the host's");
    };
    assert_eq!(
        value,
        "/root:/host-root:ro (the home folder of the host's root user)"
    );
    let Outcome::SetUnsafe { value, .. } = &of(&checked, COMPOSE_HOST_WRITABLE.id)[0].outcome
    else {
        panic!("the list of who may sign in as root, writable, is still the host's");
    };
    assert!(
        value.starts_with("/root/.ssh/authorized_keys:/a ("),
        "{value}"
    );
    assert!(past(&checked).is_empty(), "{:?}", past(&checked));
}

#[test]
fn the_long_form_and_a_volume_bound_to_a_place_of_keys_are_read_the_same_way() {
    let checked = run(
        "long",
        &file(
            "    volumes:\n      - type: bind\n        source: ~/.aws/credentials\n        target: /aws/credentials\n        \
             read_only: true\n      - sshkeys:/home/app/.ssh\n      - plain:/p\n",
            "volumes:\n  sshkeys:\n    driver_opts:\n      type: none\n      o: bind,ro\n      device: /home/ana/.ssh\n  \
             plain: {}\n",
        ),
    );
    let Outcome::SetUnsafe { value, at } = &of(&checked, COMPOSE_KEYS.id)[0].outcome else {
        panic!("both mounts hand over keys");
    };
    assert_eq!(
        value,
        "~/.aws/credentials:/aws/credentials:ro (the keys to an AWS account), sshkeys:/home/app/.ssh (a volume bound \
         to /home/ana/.ssh at the top of the file) (SSH keys)"
    );
    assert_eq!(at.line, 6);
    assert_eq!(past(&checked), ["volumes: plain:/p"]);
}

#[test]
fn a_source_cv_cannot_read_as_a_path_is_not_assessed_and_never_passed_over() {
    let checked = run(
        "variable",
        &file("    volumes:\n      - ${KEY_DIR}:/home/app/.ssh:ro\n", ""),
    );
    assert!(of(&checked, COMPOSE_KEYS.id).is_empty());
    // One line says it, in the socket rule's name, for all the rules a mount's source decides.
    let Outcome::Unknown { why } = &of(&checked, COMPOSE_DOCKER_SOCKET.id)[0].outcome else {
        panic!("a source from a variable is not assessed");
    };
    assert!(
        why.contains("`${KEY_DIR}:/home/app/.ssh:ro` (compose.yaml line 6)")
            && why.contains(
                "whether it is the Docker socket, one of the host's own folders, or a place where keys are kept"
            ),
        "{why}"
    );
    assert!(checked.evidence.findings.is_empty());
    assert!(past(&checked).is_empty(), "{:?}", past(&checked));
}
