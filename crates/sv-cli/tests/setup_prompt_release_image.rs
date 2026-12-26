//! Backlog 0826: from the first release whose image has a tag of its own, `sv connect --docker` prints settings that
//! start that release's image, which is not the newest image the setup prompt fetches. So prompt 3 has the AI coding
//! tool run the `docker pull` that `sv connect` names before the tools first start, and prompt 6 reads which image
//! the settings name before it says how that copy is updated: a pull for the image with no tag, `sv connect` again
//! for a release's, and nothing for one the person chose by hand. Each is held here to what `sv connect` prints and to
//! the forms of image it names (ADR-101, Later, 26 December 2026, the prompts).

use std::path::Path;
use std::process::Output;

const IMAGE: &str = sv_frameworks::names::IMAGE;

/// One prompt of the setup page as one line of words, as the AI tool reads it. The markers and the quoted lines are
/// asserted, so a renamed marker cannot leave a test reading nothing.
fn prompt(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let page = std::fs::read_to_string(root.join("docs/prompts/setup.md")).unwrap();
    let start = page
        .find(&format!("<!-- {name}:start -->"))
        .unwrap_or_else(|| panic!("{name}: start marker"));
    let end = page
        .find(&format!("<!-- {name}:end -->"))
        .unwrap_or_else(|| panic!("{name}: end marker"));
    assert!(start < end, "{name}: markers in order");
    let quoted: Vec<&str> = page[start..end]
        .lines()
        .filter(|l| l.starts_with('>'))
        .map(|l| l.trim_start_matches('>').trim())
        .collect();
    assert!(quoted.len() > 3, "{name}: a prompt between its markers");
    quoted
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// One step of a prompt: from "Step N." to the next step, or to the prompt's end.
fn step(text: &str, number: u32) -> String {
    let start = text
        .find(&format!("Step {number}. "))
        .unwrap_or_else(|| panic!("step {number}"));
    let rest = &text[start..];
    let end = rest
        .find(&format!(" Step {}. ", number + 1))
        .unwrap_or(rest.len());
    rest[..end].to_owned()
}

fn sv(folder: &Path, args: &[&str], in_container: bool) -> Output {
    let mut command = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"));
    command
        .current_dir(folder)
        .args(args)
        .env_remove("RUST_BACKTRACE");
    if in_container {
        command.env("SV_CONNECT_IN_CONTAINER", "1");
    } else {
        command.env_remove("SV_CONNECT_IN_CONTAINER");
    }
    command.output().expect("sv runs")
}

fn folder(name: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-prompt-release-{name}-{}",
        std::process::id()
    ))
}

/// What `sv connect` said beside the settings, as one line of words.
fn told(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stderr)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The examples of a release's tag a step gives, each written in backticks after `before`: `v0.5.0` for
/// `` `:v0.5.0` ``. The bare `` `:v` `` a step uses to say how such a tag starts is no example, and is left out.
fn release_examples(text: &str, before: &str) -> Vec<String> {
    text.split(&format!("`{before}:"))
        .skip(1)
        .map(|rest| rest.split('`').next().unwrap_or_default().to_owned())
        .filter(|tag| tag != "v")
        .collect()
}

/// A tag the prompts give as an example is one `sv connect` gives a release: the image it then names is the one the
/// example spells, so the tool is told to look for a form that is really printed.
fn is_a_releases_tag(tag: &str) {
    let version = tag
        .strip_prefix('v')
        .unwrap_or_else(|| panic!("{tag} does not start with v"));
    assert_eq!(
        sv_cli::connect::release_tag(version).as_deref(),
        Some(tag),
        "`sv connect` names no image by {tag}"
    );
    let image = sv_cli::connect::image_for(version, false);
    assert_eq!(image, format!("{IMAGE}:{tag}"));
    assert!(sv_cli::connect::is_image(&image), "{image}");
}

#[test]
fn prompt_three_fetches_the_image_the_settings_start_before_the_tools_first_start() {
    let text = prompt("setup-prompt");
    let six = step(&text, 6);
    // The setup: step 6 is the one that runs `sv connect`, and step 3 still fetches the image it is run from.
    assert!(six.contains("docker run") && six.contains(" connect --docker DOCKER_PATH"));
    assert!(step(&text, 3).contains(&format!("`docker pull {IMAGE}`")));
    for said in [
        "Read what it prints on standard error too.",
        "It also says which image the settings start, and to `docker pull` that one first.",
        "which is not the image you fetched in step 3",
        "run the `docker pull` it names now, before step 10",
        "Docker fetches that image when your tools first start",
        "If Docker cannot find the image, stop, tell me what `sv connect` said to do then, and let me choose.",
    ] {
        assert!(six.contains(said), "{said}: {six}");
    }
    // Only StackVet's own image is fetched on the word of a line a program printed.
    assert!(
        six.contains(&format!(
            "Run it only for an image whose name starts with `{IMAGE}`."
        )),
        "{six}"
    );
    // The pull comes after the settings are printed and before the step that has the tool load them.
    let ten = step(&text, 10);
    assert!(ten.contains("load the new settings"), "the setup: {ten}");
    // Its example of a release's image is one `sv connect` names.
    let examples = release_examples(&six, IMAGE);
    assert_eq!(examples.len(), 1, "one example in {six}");
    is_a_releases_tag(&examples[0]);

    // And the line the step sends the tool to is there, in the words the step leans on, when `sv connect` is run as
    // the prompt runs it: which image the settings start, and the pull to run first.
    let dir = folder("three");
    let out = sv(
        &dir,
        &[
            "connect",
            "--docker",
            "/usr/local/bin/docker",
            "--keys",
            "/home/someone/.config/stackvet",
        ],
        true,
    );
    let told = told(&out);
    let image = sv_cli::connect::image_for(env!("CARGO_PKG_VERSION"), false);
    assert!(
        told.contains(&format!("These settings start {image}")),
        "{told}"
    );
    assert!(
        told.contains(&format!("Run `docker pull {image}` first")),
        "{told}"
    );
    // For a release's image, it also says what to do when Docker cannot find it, which the step has the tool pass on.
    if sv_cli::connect::release_tag(env!("CARGO_PKG_VERSION")).is_some() {
        assert!(told.contains("If Docker cannot find"), "{told}");
        assert!(told.contains("--newest"), "{told}");
    }
}

#[test]
fn prompt_six_updates_the_image_the_settings_name_in_the_way_that_image_is_updated() {
    let text = prompt("setup-step-6");
    let three = step(&text, 3);
    for said in [
        "Read the `stackvet` entry in the settings file prompt 3 wrote, that entry only",
        &format!("tell me the image it names: the word that starts with `{IMAGE}`"),
        "or it is one file for my whole account, ask me first",
        // No tag: the pull, as before.
        &format!(
            "If nothing comes after it, the settings start the newest image on this computer: offer to fetch its latest with `docker pull {IMAGE}`."
        ),
        // A release's tag: the pull does nothing, and `sv connect` is run again.
        "that pull changes nothing for them",
        "they move to a later release only when `sv connect` prints new settings",
        "which writes nothing",
        "read on standard error which image its settings start",
        "run the `docker pull` it names",
        "show me the entry with the new image's name in place of the old one, and write it only after I say yes",
        "tell me what differs, and change none of it unless I say so",
        "If it is not a later release's image, change nothing, and tell me which image each names.",
        // Anything else: the person's own choice, left alone.
        "such as a commit, I chose that image on purpose: leave it, and tell me",
        "Don't stop or restart any container for any of this",
    ] {
        assert!(three.contains(said), "{said}: {three}");
    }
    // Its example of a release's tag is one `sv connect` gives.
    let examples = release_examples(&three, "");
    assert_eq!(examples.len(), 1, "one example in {three}");
    is_a_releases_tag(&examples[0]);
    // The three endings the step tells apart are all names of StackVet's image, as the settings can hold them: none,
    // a release's tag, and a commit's (`docs/INSTALL.md`, "To stay on one version on purpose"). Only the second is a
    // release's.
    let commit = format!("{IMAGE}:{}", "0123456789abcdef".repeat(3)[..40].to_owned());
    for name in [
        IMAGE.to_owned(),
        format!("{IMAGE}:{}", examples[0]),
        commit.clone(),
    ] {
        assert!(sv_cli::connect::is_image(&name), "{name}");
    }
    assert_eq!(
        sv_cli::connect::release_tag(&commit[IMAGE.len() + 1..]),
        None
    );

    // The command the step gives is one `sv` takes on the computer itself. Run with the paths put in, as the tool's
    // shell would, it prints settings that start one image, says which beside them, and writes nothing.
    let command = "`sv connect --docker \"$(command -v docker)\"`";
    assert!(three.contains(command), "{three}");
    assert!(
        three.contains("(on Linux, add `--user \"$(id -u):$(id -g)\"` at the end)"),
        "{three}"
    );
    let dir = folder("six");
    assert_eq!(
        std::fs::read_dir(&*dir).unwrap().count(),
        0,
        "the setup: an empty folder"
    );
    let out = sv(
        &dir,
        &[
            "connect",
            "--docker",
            "/usr/local/bin/docker",
            "--user",
            "1000:1000",
        ],
        false,
    );
    let told = told(&out);
    let server: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("the settings are JSON");
    let images: Vec<&str> = server["args"]
        .as_array()
        .expect("args")
        .iter()
        .filter_map(serde_json::Value::as_str)
        .filter(|a| sv_cli::connect::is_image(a))
        .collect();
    let image = sv_cli::connect::image_for(env!("CARGO_PKG_VERSION"), false);
    assert_eq!(images, [image.as_str()], "{server}");
    assert!(
        told.contains(&format!("These settings start {image}")),
        "{told}"
    );
    assert!(
        told.contains(&format!("Run `docker pull {image}` first")),
        "{told}"
    );
    assert_eq!(
        std::fs::read_dir(&*dir).unwrap().count(),
        0,
        "`sv connect` wrote into the folder"
    );
}
