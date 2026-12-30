//! A deployment file of a kind `cv` has no reader for is named (backlog 1036), and one that only has such a name, or
//! ending, is not.

use crate::no_reader::kind;
use crate::{check, defaults};
use sv_frameworks::scratch::Scratch;

const UNIT: &str = "[Unit]\nDescription=Shop\n\n[Service]\nExecStart=/usr/bin/node /srv/app.js\n";

#[test]
fn each_kind_is_known_by_what_makes_it_one() {
    for (file, text, is) in [
        (
            "wrangler.toml",
            "",
            Some("Cloudflare wrangler configuration"),
        ),
        (
            "edge/wrangler.jsonc",
            "",
            Some("Cloudflare wrangler configuration"),
        ),
        (
            "wrangler.json",
            "",
            Some("Cloudflare wrangler configuration"),
        ),
        ("my-wrangler.toml", "", None),
        ("shop.service", UNIT, Some("systemd service")),
        // D-Bus's own files end the same way, and one with no program to start says nothing of how one runs.
        (
            "org.shop.service",
            "[D-BUS Service]\nName=org.shop\nExec=/bin/false\n",
            None,
        ),
        ("shop.service", "export class Shop {}\n", None),
        (
            "traefik.yml",
            "entryPoints:\n  web:\n    address: \":80\"\n",
            Some("Traefik configuration"),
        ),
        (
            "config/edge.toml",
            "[entryPoints.web]\n  address = \":80\"\n",
            Some("Traefik configuration"),
        ),
        (
            "traefik.toml",
            "[api]\n  insecure = true\n",
            Some("Traefik configuration"),
        ),
        (
            "dynamic/shop.yaml",
            "http:\n  routers:\n    shop:\n      rule: Host(`shop.example`)\n",
            Some("Traefik configuration"),
        ),
        (
            "dynamic/shop.toml",
            "[http.routers.shop]\n  rule = \"Host(`shop.example`)\"\n",
            Some("Traefik configuration"),
        ),
        (
            "traefik/tls.yaml",
            "tls:\n  options: {}\n",
            Some("Traefik configuration"),
        ),
        ("app.yaml", "http:\n  port: 80\n", None),
        ("traefik/notes.yaml", "about: the proxy\n", None),
        ("Cargo.toml", "[package]\nname = \"traefik\"\n", None),
        ("api.toml", "[api]\nurl = \"x\"\n", None),
    ] {
        assert_eq!(kind(file, text), is, "{file}");
    }
}

#[test]
fn a_folder_with_one_names_it_and_one_among_test_code_is_left_out() {
    let root = Scratch::new("cv-no-reader");
    std::fs::create_dir_all(root.path().join("tests")).unwrap();
    std::fs::write(root.path().join("wrangler.toml"), "name = \"shop\"\n").unwrap();
    std::fs::write(root.path().join("tests/shop.service"), UNIT).unwrap();
    // Not text, so nothing of it can be read; its name alone says what it is.
    std::fs::create_dir_all(root.path().join("edge")).unwrap();
    std::fs::write(root.path().join("edge/wrangler.toml"), [0xff, 0xfe, 0x00]).unwrap();
    let checked = check(root.path(), &defaults::Table::load().unwrap());
    let mut named: Vec<&str> = checked.no_reader.iter().map(|n| n.file.as_str()).collect();
    named.sort_unstable();
    assert_eq!(named, ["edge/wrangler.toml", "wrangler.toml"]);
    assert!(
        checked.read.is_empty() && checked.unread.is_empty(),
        "{checked:?}"
    );
    let left: Vec<_> = checked
        .left_out
        .iter()
        .map(|l| (l.file.as_str(), &l.kind))
        .collect();
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(left[0].0, "tests/shop.service");
}
