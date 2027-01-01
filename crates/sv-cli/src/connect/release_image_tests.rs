//! `sv connect --docker` names the image of the release this `sv` is a version of, from the first release whose image
//! has a tag of its own, and the image with no tag before that or when the newest is asked for (backlog 0826, the
//! owner's choice of 26 December 2026). The version is given here, so each side is tried whatever this build's is.

use super::*;

const IMAGE: &str = sv_frameworks::names::IMAGE;

#[test]
fn a_release_from_the_first_tagged_one_on_names_its_own_tag() {
    for (version, tag) in [
        ("0.5.0", "v0.5.0"),
        ("0.5.1", "v0.5.1"),
        ("0.6.0", "v0.6.0"),
        ("1.0.0", "v1.0.0"),
        // By its numbers, not its letters: 10 is past 5.
        ("0.10.2", "v0.10.2"),
        ("12.0.3", "v12.0.3"),
    ] {
        assert_eq!(release_tag(version).as_deref(), Some(tag), "{version}");
        assert_eq!(
            image_for(version, false),
            format!("{IMAGE}:{tag}"),
            "{version}"
        );
    }
}

#[test]
fn a_release_before_the_first_tagged_one_names_no_tag_because_none_was_made() {
    for version in ["0.4.0", "0.4.9", "0.3.1", "0.0.1", "0.4.99"] {
        assert_eq!(release_tag(version), None, "{version}");
        assert_eq!(image_for(version, false), IMAGE, "{version}");
    }
}

#[test]
fn anything_but_three_plain_numbers_names_no_tag() {
    // The release workflow tags an image only for three plain numbers after a `v`: any other version would name a
    // tag nobody made, and Docker could not start it.
    for version in [
        "",
        "0.5",
        "0.5.0.1",
        "0.5.0-rc1",
        "0.5.0-dev",
        "0.5.0+904046d",
        "v0.5.0",
        " 0.5.0",
        "0.5.0 ",
        "0.5.x",
        "0.+5.0",
        "0.-5.0",
        "0..0",
        "00.5.0",
        "0.05.0",
        "1.0.00",
        "0.5.0\n",
        "9999999999.0.0",
        "latest",
    ] {
        assert_eq!(release_tag(version), None, "{version:?}");
        assert_eq!(image_for(version, false), IMAGE, "{version:?}");
    }
}

#[test]
fn the_newest_is_the_image_with_no_tag_whatever_the_version() {
    for version in ["0.4.0", "0.5.0", "1.2.3", "0.5.0-rc1"] {
        assert_eq!(image_for(version, true), IMAGE, "{version}");
    }
}

#[test]
fn the_image_is_known_with_a_tag_a_digest_or_neither_and_nothing_else_is_taken_for_it() {
    for word in [
        IMAGE.to_owned(),
        format!("{IMAGE}:v0.5.0"),
        format!("{IMAGE}:latest"),
        format!("{IMAGE}@sha256:b440f3d2"),
    ] {
        assert!(is_image(&word), "{word}");
    }
    for word in [
        format!("{IMAGE}-other"),
        format!("{IMAGE}/more"),
        format!("x{IMAGE}"),
        format!("-v={IMAGE}"),
        "mcp".to_owned(),
        String::new(),
    ] {
        assert!(!is_image(&word), "{word}");
    }
}

fn runner(image: String, user: Option<&str>, keys: Option<&str>, notes: Option<&str>) -> Runner {
    Runner::Docker {
        docker: "/usr/local/bin/docker".to_owned(),
        user: user.map(str::to_owned),
        keys: keys.map(str::to_owned),
        notes: notes.map(str::to_owned),
        image,
        rules: None,
    }
}

#[test]
fn the_releases_image_goes_where_docker_reads_the_image_after_every_option_of_its_own() {
    let image = image_for("0.5.0", false);
    assert_eq!(image, format!("{IMAGE}:v0.5.0"), "the setup");
    for windows in [false, true] {
        let folder = if windows {
            Path::new(r"C:\Users\someone\app")
        } else {
            Path::new("/home/someone/app")
        };
        let (_, args) = command_and_args_on(
            &runner(
                image.clone(),
                Some("1000:1000"),
                Some("/home/someone/.config/stackvet"),
                Some("/home/someone/.local/state/stackvet"),
            ),
            folder,
            windows,
        );
        let at = args
            .iter()
            .position(|a| a == &image)
            .unwrap_or_else(|| panic!("the release's image: {args:?}"));
        // One image, and only this one: never the image with no tag beside it.
        assert_eq!(args.iter().filter(|a| is_image(a)).count(), 1, "{args:?}");
        // Everything before it is docker's own; what follows is `sv`'s.
        assert_eq!(&args[at + 1..at + 3], ["mcp", "--root"], "{args:?}");
        for option in ["--network", "-v", "-e", "--user"] {
            let last = args.iter().rposition(|a| a == option).expect(option);
            assert!(last < at, "{option} after the image: {args:?}");
        }
    }
}

fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn beside_a_releases_image_the_line_says_which_release_and_what_to_do_when_docker_cannot_find_it() {
    let said = plain(&image_said(
        IMAGE,
        "0.5.0",
        false,
        "sv 0.5.0 (commit abc1234)",
    ));
    for part in [
        &format!("These settings start {IMAGE}:v0.5.0, the image of StackVet's release 0.5.0"),
        "until you run `sv connect` again",
        "a `docker pull` of the image with no tag changes nothing for them",
        &format!("Run `docker pull {IMAGE}:v0.5.0` first"),
        "The sv that printed this is sv 0.5.0 (commit abc1234)",
        "the image is the release's and not that build's",
        &format!("If Docker cannot find {IMAGE}:v0.5.0"),
        "run `sv connect` with --newest",
        "After you update sv to a later release, run `sv connect` again",
    ] {
        assert!(said.contains(part), "{part}\n{said}");
    }
    // Nothing of what is said of the image with no tag: it would tell the person a pull updates these settings.
    for part in [
        "with no tag: the newest copy",
        "again whenever you update",
        &format!("docker pull {IMAGE}`"),
    ] {
        assert!(!said.contains(part), "{part}\n{said}");
    }
}

#[test]
fn beside_the_image_with_no_tag_the_line_says_it_can_be_a_later_build() {
    for (version, newest) in [("0.4.0", false), ("0.4.0", true), ("0.5.0", true)] {
        let said = plain(&image_said(
            IMAGE,
            version,
            newest,
            "sv 0.0.0 (commit abc1234)",
        ));
        for part in [
            &format!(
                "These settings start {IMAGE} with no tag: the newest copy already on your computer"
            ),
            &format!("Run `docker pull {IMAGE}` first, and again whenever you update"),
            "it can be a later build than the one that printed this (sv 0.0.0 (commit abc1234))",
            "`sv --version` in it says which it is",
        ] {
            assert!(said.contains(part), "{version} {newest}: {part}\n{said}");
        }
        assert!(!said.contains(":v"), "{version} {newest}: {said}");
    }
}

#[test]
fn this_build_names_the_image_its_own_version_gives() {
    // Whatever this build's version is: its release's image when that release has one, the bare image when not.
    let image = image_for(VERSION, false);
    match release_tag(VERSION) {
        Some(tag) => assert_eq!(image, format!("{IMAGE}:{tag}")),
        None => assert_eq!(image, IMAGE),
    }
    assert!(is_image(&image), "{image}");
}
