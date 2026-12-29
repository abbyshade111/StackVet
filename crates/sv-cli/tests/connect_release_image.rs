//! `sv connect --docker`, run as the real program, names the image its own version gives: its release's, by the
//! release's tag, from the first release whose image has one; and the image with no tag before that, or with
//! `--newest` (backlog 0826, the owner's choice of 26 December 2026). The two forms are tried for chosen versions in
//! `crates/sv-cli/src/connect/release_image_tests.rs`; here the program's own words and settings are held to its own
//! version, and the tag's form to the one the release workflow makes.

use serde_json::Value;
use std::path::Path;
use std::process::Output;

const IMAGE: &str = sv_frameworks::names::IMAGE;
const DOCKER: [&str; 4] = ["connect", "claude", "--docker", "/usr/local/bin/docker"];

fn sv(folder: &Path, args: &[&str]) -> Output {
    sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .current_dir(folder)
        .args(args)
        .env("SV_CONNECT_IN_CONTAINER", "1")
        .env_remove("RUST_BACKTRACE")
        .output()
        .expect("sv runs")
}

fn folder(name: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-connect-release-{name}-{}",
        std::process::id()
    ))
}

/// The one word of the printed settings that is StackVet's image.
fn image_in(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let block: Value = serde_json::from_slice(&out.stdout).expect("the settings are JSON");
    let args = block["mcpServers"]["stackvet"]["args"]
        .as_array()
        .expect("args");
    let images: Vec<&str> = args
        .iter()
        .filter_map(Value::as_str)
        .filter(|a| sv_cli::connect::is_image(a))
        .collect();
    assert_eq!(images.len(), 1, "one image in {args:?}");
    images[0].to_owned()
}

fn told(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn the_settings_and_the_line_beside_them_name_the_image_this_version_gives() {
    let dir = folder("own");
    let out = sv(&dir, &DOCKER);
    let version = env!("CARGO_PKG_VERSION");
    let expected = sv_cli::connect::image_for(version, false);
    assert_eq!(image_in(&out), expected);
    let told = told(&out);
    assert!(
        told.contains(&format!("These settings start {expected}")),
        "{told}"
    );
    assert!(
        told.contains(&format!("Run `docker pull {expected}` first")),
        "{told}"
    );
    match sv_cli::connect::release_tag(version) {
        Some(tag) => {
            assert_eq!(expected, format!("{IMAGE}:{tag}"));
            assert!(told.contains(&format!("release {version}")), "{told}");
            assert!(told.contains("--newest"), "{told}");
        }
        None => {
            assert_eq!(expected, IMAGE);
            assert!(told.contains("with no tag"), "{told}");
        }
    }
}

#[test]
fn with_newest_the_settings_name_the_image_with_no_tag_and_the_line_says_so() {
    let dir = folder("newest");
    let mut args = DOCKER.to_vec();
    args.push("--newest");
    let out = sv(&dir, &args);
    assert_eq!(image_in(&out), IMAGE);
    let told = told(&out);
    assert!(
        told.contains(&format!("These settings start {IMAGE} with no tag")),
        "{told}"
    );
    assert!(
        told.contains(&format!("Run `docker pull {IMAGE}` first")),
        "{told}"
    );
}

#[test]
fn newest_is_refused_without_docker_since_only_the_container_has_an_image() {
    let dir = folder("alone");
    let out = sv(&dir, &["connect", "claude", "--newest"]);
    assert!(!out.status.success(), "refused");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("--newest is for the container"), "{err}");
    assert!(out.stdout.is_empty(), "no settings are printed");
}

/// The tag `sv connect` names is the one the release workflow gives a release's image: `v` and three plain numbers,
/// made once from the image of the released commit. If the workflow's form changes, the settings would name an image
/// nobody published, and Docker could not start it.
#[test]
fn the_tag_named_is_the_form_the_release_workflow_gives_a_releases_image() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let workflow = std::fs::read_to_string(root.join(".github/workflows/release.yml")).unwrap();
    let job = workflow
        .split("\n  image:\n")
        .nth(1)
        .expect("the release workflow has an image job");
    assert!(
        job.contains("- ghcr.io/abbyshade111/stackvet-sv\n")
            && job.contains("IMAGE: ${{ matrix.image }}\n"),
        "{job}"
    );
    assert_eq!(IMAGE, "ghcr.io/abbyshade111/stackvet-sv", "the setup");
    assert!(job.contains("TAG: ${{ github.ref_name }}"), "{job}");
    assert!(
        job.contains(r"version='^v[0-9]+\.[0-9]+\.[0-9]+$'"),
        "the workflow tags an image for another form of version than `sv connect` names: {job}"
    );
    assert!(
        job.contains(r#"docker buildx imagetools create -t "$IMAGE:$TAG" "$IMAGE:$SHA""#),
        "{job}"
    );
    // And the workflow runs for a tag that starts with `v`, the form `release_tag` gives.
    assert!(workflow.contains("tags: [\"v*\"]"), "{workflow}");
    assert_eq!(
        sv_cli::connect::release_tag("0.5.0").as_deref(),
        Some("v0.5.0")
    );
    // A version the workflow would give no tag gets none here: its own example.
    assert!(job.contains("`v0.5.0-rc1`"), "{job}");
    assert_eq!(sv_cli::connect::release_tag("0.5.0-rc1"), None);
}
