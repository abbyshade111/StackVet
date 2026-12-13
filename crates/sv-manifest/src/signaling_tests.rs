//! Backlog 0625 part 4, ADR-149: `signaling` under `[stack.run]`, the WebRTC signaling WebSocket, a message the app
//! answers, and a word its answer holds.

use super::*;

const HEAD: &str = "manifest-version = 1\n[app]\nname = \"R\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\nstart = \"python app.py\"\n";

fn parsed(text: &str) -> anyhow::Result<Option<Signaling>> {
    Ok(Manifest::parse(
        &format!("{HEAD}{text}"),
        std::path::Path::new("stackvet.toml"),
    )?
    .stack
    .run
    .signaling)
}

#[test]
fn the_starter_s_line_is_read_as_written_and_left_out_it_is_none() {
    let line = sv_manifest_starter_line();
    let read = parsed(line.trim_start_matches("# "))
        .expect("the starter's line, uncommented, is read")
        .expect("and names the entry");
    assert_eq!(
        read,
        Signaling {
            path: "/ws".into(),
            message: "{\"type\":\"ping\"}".into(),
            answer: "pong".into(),
        }
    );
    assert_eq!(parsed("").expect("read"), None);
}

#[test]
fn each_of_its_three_fields_is_needed_and_a_wrong_one_is_named_with_its_place() {
    for missing in [
        "signaling = { message = \"m\", answer = \"a\" }\n",
        "signaling = { path = \"/ws\", answer = \"a\" }\n",
        "signaling = { path = \"/ws\", message = \"m\" }\n",
    ] {
        assert!(parsed(missing).is_err(), "{missing}");
    }
    let message = format!(
        "{:#}",
        parsed("signaling = { path = \"/ws\", message = \"m\", answer = \"a\", reply = \"b\" }\n")
            .expect_err("a field of its own is refused")
    );
    assert!(message.contains("`reply`"), "{message}");
    assert!(message.contains("signaling"), "{message}");
}

/// The starter file's `signaling` line, as the owner's AI tool reads it.
fn sv_manifest_starter_line() -> String {
    let line = crate::spec::STARTER_MANIFEST
        .lines()
        .find(|l| l.starts_with("# signaling = "))
        .expect("the starter names the entry");
    line.split("   #").next().unwrap_or(line).to_owned()
}
