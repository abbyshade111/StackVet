//! A compose service handed a disk of the host, the host's memory, or every device, by `devices` or by a
//! `device_cgroup_rules` entry, is a finding; an entry `cv` cannot read is not assessed; and every other device is
//! named as read past, one by one, since it may be what the app is for (backlog 0921). Before, `cv check` named
//! `devices` and `device_cgroup_rules` whole among what it read past and had no finding.

use crate::compose::{self, Device};
use crate::defaults::Table;
use crate::outcome::{Assessed, Outcome};
use crate::rules::COMPOSE_HOST_DEVICES;
use crate::{Checked, check};

fn run(test: &str, compose: &str) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-compose-devices-{test}-{}",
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

/// One service, `web`, with `more` (already indented under it) added.
fn service(more: &str) -> String {
    format!("services:\n  web:\n    image: shop/web:1.4\n    user: \"1000\"\n{more}")
}

fn devices(checked: &Checked) -> Vec<&Assessed> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == COMPOSE_HOST_DEVICES.id)
        .collect()
}

fn past(checked: &Checked) -> Vec<&str> {
    checked
        .read_past
        .iter()
        .flat_map(|p| p.settings.iter().map(String::as_str))
        .collect()
}

/// What each entry of `more` (a `devices` and a `device_cgroup_rules`, say) is read as, in the order written.
fn read(more: &str) -> Vec<(String, Device)> {
    let text = service(more);
    let document = sv_yaml::parse_marking_aliases(&text).unwrap();
    let web = document.get("services").unwrap().get("web").unwrap();
    compose::devices(web)
        .into_iter()
        .chain(compose::device_rules(web))
        .map(|(written, _, device)| (written, device))
        .collect()
}

#[test]
fn the_control_a_service_with_ordinary_devices_has_no_finding_and_each_is_named_as_read_past() {
    // Without this, every "is a finding" below would pass on a rule that finds every device.
    let checked = run(
        "control",
        &service(
            "    devices:\n      - /dev/ttyUSB0:/dev/ttyUSB0\n      - /dev/snd\n      - /dev/dri/renderD128:/dev/dri/renderD128:rw\n      \
             - vendor1.com/device=gpu\n      - source: /dev/video0\n        target: /dev/video0\n    device_cgroup_rules:\n      \
             - \"c 188:* rmw\"\n      - \"c 1:3 mr\"\n",
        ),
    );
    assert!(devices(&checked).is_empty(), "{:?}", devices(&checked));
    assert!(
        checked.evidence.findings.is_empty(),
        "{:?}",
        checked.evidence.findings
    );
    assert_eq!(
        past(&checked),
        [
            "devices: /dev/ttyUSB0:/dev/ttyUSB0",
            "devices: /dev/snd",
            "devices: /dev/dri/renderD128:/dev/dri/renderD128:rw",
            "devices: vendor1.com/device=gpu",
            "devices: /dev/video0:/dev/video0",
            "device_cgroup_rules: c 188:* rmw",
            "device_cgroup_rules: c 1:3 mr",
        ]
    );
    // And a service with no device at all is not spoken of, nor said to have read anything past.
    let checked = run("none", &service(""));
    assert!(devices(&checked).is_empty() && past(&checked).is_empty());
}

#[test]
fn a_service_handed_a_disk_is_a_finding_read_only_or_not_and_the_other_device_is_still_read_past() {
    let checked = run(
        "disk",
        &service(
            "    devices:\n      - /dev/ttyUSB0:/dev/ttyUSB0\n      - /dev/sda:/dev/xvda:r\n    device_cgroup_rules:\n      \
             - \"b 8:* rmw\"\n",
        ),
    );
    let found = devices(&checked);
    assert_eq!(found.len(), 1, "{found:?}");
    let Outcome::SetUnsafe { value, at } = &found[0].outcome else {
        panic!("{:?}", found[0].outcome);
    };
    assert_eq!(
        value,
        "devices: /dev/sda:/dev/xvda:r (a disk of the host), device_cgroup_rules: b 8:* rmw (a disk of the host)"
    );
    assert_eq!((at.file.as_str(), at.line), ("compose.yaml", 7));
    let findings = &checked.evidence.findings;
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule_id, COMPOSE_HOST_DEVICES.id);
    assert_eq!(findings[0].severity, sv_core::Severity::High);
    assert!(findings[0].requirement_ids.is_empty());
    // The serial port no rule looked at is still said; the disk, which a rule spoke of, is not.
    assert_eq!(past(&checked), ["devices: /dev/ttyUSB0:/dev/ttyUSB0"]);
}

#[test]
fn a_device_is_read_as_what_it_is() {
    let disks = [
        "/dev/sda",
        "/dev/sdb1:/dev/sdb1",
        "/dev/sdaa",
        "/dev/vda:/dev/vda:rwm",
        "/dev/xvdf",
        "/dev/hda",
        "/dev/nvme0n1p2",
        "/dev/mmcblk0",
        "/dev/dm-0",
        "/dev/md0",
        "/dev/loop0",
        "/dev/loop-control",
        "/dev/nbd0",
        "/dev/zd0",
        "/dev/mapper/vg-root",
        "/dev/disk/by-id/ata-example",
        "/dev/../dev/./sda",
    ];
    let memory = ["/dev/mem", "/dev/kmem:/dev/kmem", "/dev/port"];
    let all = ["/dev", "/dev/:/host-dev"];
    // Names that begin like a disk's and are not one, a path that is not under `/dev`, and one not from the host's top.
    let other = [
        "/dev/sdcard",
        "/dev/hdmi",
        "/dev/sd",
        "/dev/md",
        "/dev/loopback",
        "/dev/kmsg",
        "/dev/null",
        "/dev/input/event0",
        "/dev/bus/usb/001/002",
        "/data/sda",
        "dev/sda",
        "nvidia.com/gpu=all",
    ];
    let unclear = ["${DISK}:/dev/xvda", "/dev/${DISK}", "/dev/sd$LETTER"];
    for (entries, is) in [
        (&disks[..], Device::Disk),
        (&memory[..], Device::Memory),
        (&all[..], Device::All),
        (&other[..], Device::Other),
        (&unclear[..], Device::Unclear),
    ] {
        for entry in entries {
            let got = read(&format!("    devices:\n      - \"{entry}\"\n"));
            assert_eq!(got, [(format!("devices: {entry}"), is)], "{entry}");
        }
    }
    // The long form names its source, and one without is not a device cv can read.
    assert_eq!(
        read(
            "    devices:\n      - source: /dev/nvme0n1\n        target: /dev/disk0\n        permissions: r\n      - \
             target: /dev/x\n      - [a]\n"
        ),
        [
            ("devices: /dev/nvme0n1:/dev/disk0".to_owned(), Device::Disk),
            (
                "devices, with an entry that names no one source".to_owned(),
                Device::Unclear
            ),
            (
                "devices, with an entry that is neither text nor a map".to_owned(),
                Device::Unclear
            ),
        ]
    );
}

#[test]
fn a_device_rule_is_read_as_what_it_allows() {
    for (rule, is) in [
        ("a *:* rwm", Device::All),
        ("a 7:* rmw", Device::All),
        ("b *:* r", Device::Disk),
        ("b 259:0 rw", Device::Disk),
        ("c *:* rwm", Device::Memory),
        ("c 1:* r", Device::Memory),
        ("c 1:1 r", Device::Memory),
        ("c 1:2 r", Device::Memory),
        ("c 1:4 rw", Device::Memory),
        ("c 1:3 mr", Device::Other),
        ("c 1:9 r", Device::Other),
        ("c 188:* rmw", Device::Other),
        ("c ${MAJOR}:* rmw", Device::Unclear),
        ("a", Device::Unclear),
        ("c 1 rwm", Device::Unclear),
        ("x 1:1 r", Device::Unclear),
    ] {
        let got = read(&format!("    device_cgroup_rules:\n      - \"{rule}\"\n"));
        assert_eq!(
            got,
            [(format!("device_cgroup_rules: {rule}"), is)],
            "{rule}"
        );
    }
}

#[test]
fn every_kind_of_finding_says_what_the_device_is() {
    let checked = run(
        "kinds",
        &service(
            "    devices:\n      - /dev/mem\n      - /dev:/host-dev\n    device_cgroup_rules:\n      - \"a *:* rwm\"\n      - \
             \"c 1:1 r\"\n",
        ),
    );
    let found = devices(&checked);
    let Outcome::SetUnsafe { value, at } = &found[0].outcome else {
        panic!("{:?}", found[0].outcome);
    };
    assert_eq!(
        value,
        "devices: /dev/mem (the host's memory), devices: /dev:/host-dev (every device of the host), \
         device_cgroup_rules: a *:* rwm (every device of the host), device_cgroup_rules: c 1:1 r (the host's memory)"
    );
    assert_eq!(at.line, 6);
    assert!(past(&checked).is_empty(), "{:?}", past(&checked));
}

#[test]
fn an_entry_cv_cannot_read_is_not_assessed_and_never_passed_over() {
    for (name, more, said) in [
        (
            "variable",
            "    devices:\n      - /dev/ttyUSB0\n      - ${DISK}:/dev/xvda\n",
            "`devices: ${DISK}:/dev/xvda` (compose.yaml line 7)",
        ),
        (
            "not-a-list",
            "    devices: /dev/sda\n",
            "`devices, not written as a list` (compose.yaml line 5)",
        ),
        (
            "rule",
            "    device_cgroup_rules:\n      - \"b ${MAJOR}:* r\"\n",
            "`device_cgroup_rules: b ${MAJOR}:* r` (compose.yaml line 6)",
        ),
        (
            "rules-not-a-list",
            "    device_cgroup_rules: \"a *:* rwm\"\n",
            "`device_cgroup_rules, not written as a list` (compose.yaml line 5)",
        ),
    ] {
        let checked = run(name, &service(more));
        let found = devices(&checked);
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        let Outcome::Unknown { why } = &found[0].outcome else {
            panic!("{name}: {:?}", found[0].outcome);
        };
        assert!(why.contains(said), "{name}: {why}");
        assert!(checked.evidence.findings.is_empty(), "{name}");
        // What cv could not read is spoken of by the rule, so it is not also named as read past.
        assert!(
            !past(&checked)
                .iter()
                .any(|p| p.contains('$') || p.contains("not written")),
            "{name}: {:?}",
            past(&checked)
        );
    }
}
