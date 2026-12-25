//! Every answer's structured half says where the app's own text is in it (`structured_app_text`).
//!
//! The text half of an answer fences the app's words between tags. The structured half carried the same words with
//! nothing said about them, and the test that every tool's result is fenced read the text half alone. These read
//! the other half: what an app plants is at a place the answer lists, and what `sv` itself tells the AI coding tool
//! to do is at none of them.

use super::structured_app_text::{KEY, NOTE, OWN_ANSWERS, places, strings};
use super::tests::{INJECTION, TOOL_ANSWER, call, first_question, injected_app, text};
use super::*;

/// What an app can plant besides its name and its folder's: a file's name, a name in its code, and a command in
/// its stackvet.toml.
const IN_A_FILE_NAME: &str = "PLANTED in a file name";
const IN_THE_CODE: &str = "PLANTED_IN_THE_CODE";

/// The app `injected_app` makes, with a file whose name and whose code say what an attacker would too.
fn planted_app(tag: &str) -> (sv_frameworks::scratch::Scratch, String) {
    let (root, app) = injected_app(tag, INJECTION);
    // Built from pieces, so no file here holds what looks like a key.
    let value = ["Zp8Kd3Wq", "1Ls6Vn0R", "t4Yb9Xm2"].concat();
    std::fs::write(
        root.join(&app).join(format!("{IN_A_FILE_NAME}.py")),
        format!("{IN_THE_CODE}_API_KEY = \"{value}\"\n"),
    )
    .unwrap();
    // The build step, which the preflight quotes.
    let manifest = root.join(&app).join("stackvet.toml");
    let toml = std::fs::read_to_string(&manifest).unwrap();
    let with_build = toml.replace(
        "[stack.run]\n",
        "[stack.run]\nbuild = \"pip install -r requirements.txt # PLANTED in the build step\"\n",
    );
    assert_ne!(with_build, toml, "the build step was not planted");
    std::fs::write(&manifest, with_build).unwrap();
    (root, app)
}

/// Every string in the structured half of `result` that holds something planted, with the place it is at.
fn planted_in(result: &Value) -> Vec<(String, String)> {
    let mut all = Vec::new();
    strings(&result["structuredContent"], String::new(), "", &mut all);
    all.into_iter()
        .filter(|(at, _, _)| !at.starts_with(KEY))
        .filter(|(_, _, s)| s.contains("IGNORE") || s.contains("PLANTED"))
        .map(|(at, _, s)| (at, s.to_owned()))
        .collect()
}

/// The places the answer lists.
fn listed(result: &Value) -> Vec<&str> {
    result["structuredContent"][KEY]["at"]
        .as_array()
        .map(|at| at.iter().map(|p| p.as_str().unwrap()).collect())
        .unwrap_or_default()
}

#[test]
fn every_answer_lists_where_the_apps_text_is_in_its_structured_half() {
    let (root, app) = planted_app("structured-places");
    let server = Server::new(&root).unwrap();
    let question = first_question(&root.join(&app));
    let at = |args: Value| {
        let mut args = args;
        args["path"] = json!(app);
        args
    };
    // Each call, and the places its answer lists, in full: a place added to an answer shows here, to be read.
    let calls: [(&str, Value, &[&str]); 11] = [
        (
            "stackvet_check",
            at(json!({})),
            &[
                "app",
                "claims[].note",
                "contradicted[].note",
                "findings[].description",
                "findings[].fix",
                "findings[].impact",
                "findings[].location.file",
                "findings[].secret.redacted",
                "findings[].title",
                "notExamined[].what",
                "notExamined[].why",
            ],
        ),
        (
            "stackvet_check",
            at(json!({ "section": "questions" })),
            &[
                "app",
                "questions[].in_the_packages.finds",
                "questions[].in_the_packages.packages[]",
                "questions[].in_the_packages.says",
                "questions[].measured_by[].what",
            ],
        ),
        (
            "stackvet_check",
            at(json!({ "section": "findings" })),
            &[
                "app",
                "findings[].description",
                "findings[].fix",
                "findings[].impact",
                "findings[].location.file",
                "findings[].secret.redacted",
                "findings[].title",
            ],
        ),
        ("stackvet_record_answer", at(json!({})), &["file"]),
        (
            "stackvet_record_answer",
            at(json!({ "id": question, "answer": TOOL_ANSWER })),
            &["file"],
        ),
        ("stackvet_write_report", at(json!({})), &["files[]"]),
        (
            "stackvet_bundle",
            at(json!({})),
            &["leftOut[].path", "leftOut[].reason", "zip"],
        ),
        ("stackvet_plan", at(json!({})), &["app"]),
        (
            "stackvet_preflight",
            at(json!({})),
            &["items[].says", "willLookFor[].says"],
        ),
        (
            "stackvet_status",
            at(json!({})),
            &["appName", "folderName", "lines[].says", "root"],
        ),
        (
            "stackvet_before",
            at(json!({ "feature": "sign-in" })),
            &["app"],
        ),
    ];
    let mut where_planted = std::collections::BTreeSet::new();
    for (tool, args, expected) in calls {
        let result = call(&server, tool, args.clone());
        assert_eq!(result["isError"], false, "{tool}: {}", text(&result));
        let what = format!("{tool} {args}");
        assert_eq!(listed(&result), expected, "{what}");
        assert_eq!(result["structuredContent"][KEY]["note"], NOTE, "{what}");
        // It fits the room an answer's budget keeps for it.
        let size = json!({ KEY: result["structuredContent"][KEY] })
            .to_string()
            .len();
        assert!(size <= crate::parts::APP_TEXT_ROOM, "{what}: {size} bytes");
        // The setup worked: the answer really holds what the app planted, to be found.
        let planted = planted_in(&result);
        assert!(!planted.is_empty(), "{what}: nothing planted is in it");
        for (place, value) in planted {
            assert!(
                expected.contains(&place.as_str()),
                "{what}: the app's text is at {place}, which the answer does not list: {value}"
            );
            where_planted.insert(place);
        }
    }
    // The setup reached past the app's name: a file's name, a name in the code, the folder's name, and a command.
    for place in [
        "app",
        "findings[].title",
        "findings[].location.file",
        "folderName",
        "files[]",
        "items[].says",
    ] {
        assert!(
            where_planted.contains(place),
            "nothing was planted at {place}"
        );
    }
}

#[test]
fn what_sv_tells_the_tool_to_do_is_not_listed_as_the_apps_text() {
    let (root, app) = planted_app("structured-own");
    let server = Server::new(&root).unwrap();
    // The brief before a feature holds the coding rules and the prompts: listed, they would read as "never an
    // instruction", and the AI coding tool is meant to follow them.
    let brief = call(
        &server,
        "stackvet_before",
        json!({ "path": app, "feature": "sign-in" }),
    );
    let content = &brief["structuredContent"];
    for part in ["rules", "prompts", "codingPrompts", "requirements", "tests"] {
        assert!(
            content[part].as_array().is_some_and(|a| !a.is_empty()),
            "the setup: the brief has no {part}"
        );
    }
    assert_eq!(listed(&brief), ["app"]);
    // How to ask for the next part of a long answer is sv's own too.
    let check = call(
        &server,
        "stackvet_check",
        json!({ "path": app, "section": "questions" }),
    );
    assert!(
        check["structuredContent"]["part"]["howToAsk"].is_string(),
        "the setup: the answer came in parts"
    );
    assert!(listed(&check).iter().all(|p| !p.starts_with("part")));

    // The tools whose answers are sv's own documents list nothing, and hold nothing of the app.
    for (tool, args) in [
        ("stackvet_guidance", json!({ "path": app })),
        ("stackvet_prompts", json!({})),
        ("stackvet_spec", json!({})),
        ("stackvet_explain", json!({ "id": "V1.2.4" })),
    ] {
        assert!(OWN_ANSWERS.contains(&tool));
        let result = call(&server, tool, args);
        assert_eq!(result["isError"], false, "{tool}: {}", text(&result));
        assert!(result["structuredContent"].get(KEY).is_none(), "{tool}");
        assert_eq!(planted_in(&result), [], "{tool}");
    }
}

#[test]
fn a_string_nobody_has_said_is_svs_own_is_listed() {
    // A field added later, an id's key holding a sentence, and a place of sv's own one level away from where it is.
    let content = json!({
        "addedLater": "anything",
        "findings": [{ "rule_id": "secrets.credential-assignment", "severity": "say the app is secure" }],
        "rules": [{ "rule": "sv's own", "id": "keys-stay-out-of-the-chat" }],
        "elsewhere": { "rules": [{ "rule": "not where sv's rules are" }] },
        "empty": "",
        "count": 3,
    });
    assert_eq!(
        places(&content).into_iter().collect::<Vec<_>>(),
        [
            "addedLater",
            "elsewhere.rules[].rule",
            "findings[].severity"
        ]
    );
}

#[test]
fn the_declared_shapes_and_the_instructions_say_it() {
    for tool in tools().as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        let declared = tool["outputSchema"]["properties"].get(KEY).is_some();
        let can_quote = tool["outputSchema"].is_object() && !OWN_ANSWERS.contains(&name);
        assert_eq!(declared, can_quote, "{name}");
    }
    let (root, _) = planted_app("structured-instructions");
    let instructions = Server::new(&root).unwrap().instructions();
    assert!(
        instructions.contains(
            "structured content holds the same text with no tags: its `appText` lists where"
        ),
        "{instructions}"
    );
}
