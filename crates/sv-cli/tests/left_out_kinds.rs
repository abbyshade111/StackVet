//! A gap left out names which of the six it is and every path it is about (backlog 0751; ADR-099, Later, 10 December
//! 2026), so a program reading `report.json` need not match the sentence in `what`, nor stop at the five paths `why`
//! names.

use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-left-out-kinds-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("config")).unwrap();
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[cfg(unix)]
#[test]
fn each_left_out_gap_says_its_kind_and_every_path() {
    let root = scratch("e2e");
    let app = root.join("app");
    write(&app.join("app.py"), "print('hello')\n");
    // Seven links, two more than the sentence names.
    for i in 0..7 {
        std::os::unix::fs::symlink("/etc/hosts", app.join(format!("link-{i}"))).unwrap();
    }
    // Installed code: a Python virtual environment under a name of its own, the case backlog 0751 names.
    write(&app.join("env/pyvenv.cfg"), "home = /usr/bin\n");
    write(&app.join("env/lib/site.py"), "x = 1\n");
    // A folder named as not the app, and one `[[left-out]]` leaves out (not yet confirmed, so still a gap).
    write(&app.join("examples/demo.py"), "print('demo')\n");
    write(&app.join("fixtures/old.py"), "x = 2\n");
    write(
        &app.join("stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"Shop\"\n[stack]\nlanguages = [\"python\"]\n[capabilities]\n\
         auth = false\n[repository]\nnot-the-app = [\"examples\"]\n[[left-out]]\nfolder = \"fixtures\"\n\
         why = \"Recorded answers kept to replay in tests.\"\n",
    );
    let out = root.join("report");
    let ran = Command::new(env!("CARGO_BIN_EXE_sv"))
        .arg("report")
        .arg(&app)
        .arg("--out")
        .arg(&out)
        .arg("--no-tools")
        .env("XDG_CONFIG_HOME", root.join("config"))
        .output()
        .unwrap();
    let text = std::fs::read_to_string(out.join("report.json")).unwrap_or_else(|e| {
        panic!(
            "no report.json ({e}): {}",
            String::from_utf8_lossy(&ran.stderr)
        )
    });
    let report: serde_json::Value = serde_json::from_str(&text).unwrap();
    let gaps = report["gaps"].as_array().expect("gaps");

    let mut kinds = std::collections::BTreeMap::new();
    for gap in gaps {
        let left_out = gap["reason"] == "left-out";
        assert_eq!(
            gap.get("kind").is_some(),
            left_out,
            "a kind belongs on a left-out gap, and only there: {gap}"
        );
        if left_out {
            kinds.insert(gap["kind"].as_str().unwrap().to_owned(), gap.clone());
        }
    }
    for kind in ["link", "installed-code", "not-the-app", "left-out-folder"] {
        assert!(kinds.contains_key(kind), "no {kind} gap among {kinds:?}");
    }
    let paths = |kind: &str| -> Vec<String> {
        kinds[kind]["paths"]
            .as_array()
            .unwrap_or_else(|| panic!("{kind} has no paths"))
            .iter()
            .map(|p| p.as_str().unwrap().to_owned())
            .collect()
    };
    let links = paths("link");
    assert_eq!(links.len(), 7, "{links:?}");
    assert!(
        kinds["link"]["why"]
            .as_str()
            .unwrap()
            .contains("and 2 more"),
        "the sentence still names five"
    );
    let installed = paths("installed-code");
    assert_eq!(installed, ["env"]);
    assert_eq!(paths("not-the-app"), ["examples"]);
    assert_eq!(paths("left-out-folder"), ["fixtures"]);
    let _ = std::fs::remove_dir_all(&root);
}

/// Each `Gap { ... }` built in `sv`'s own code (tests aside), as its file and its body.
fn gap_literals() -> Vec<(PathBuf, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    let mut stack = vec![crates];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "tests" && name != "target" {
                    stack.push(path);
                }
            } else if name.ends_with(".rs")
                && !name.ends_with("_tests.rs")
                && name != "tests.rs"
                && path.components().any(|c| c.as_os_str() == "src")
            {
                files.push(path);
            }
        }
    }
    let mut found = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let mut from = 0;
        while let Some(at) = text[from..].find("Gap {") {
            let start = from + at;
            from = start + 5;
            let before = &text[..start];
            // `Gap` alone as a name: not `struct Gap {`, nor `LowGap {` and the like.
            if before.ends_with("struct ")
                || before
                    .chars()
                    .last()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                continue;
            }
            if let Some(end) = closing(&text, start + 5) {
                found.push((file.clone(), text[start + 5..end].to_owned()));
            }
        }
    }
    found
}

/// Where the brace opened just before `from` closes, reading over strings and character literals.
fn closing(text: &str, from: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let (mut depth, mut i) = (1usize, from);
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                // A raw string's hashes are counted back from the quote.
                let hashes = text[..i].bytes().rev().take_while(|b| *b == b'#').count();
                let raw = hashes > 0 || text[..i].ends_with('r');
                i += 1;
                while i < bytes.len() {
                    if !raw && bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'"' && text[i + 1..].bytes().take(hashes).all(|b| b == b'#') {
                        i += hashes;
                        break;
                    }
                    i += 1;
                }
            }
            b'\'' if text[i..].starts_with("'{'") || text[i..].starts_with("'}'") => i += 2,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

#[test]
fn every_gap_built_as_left_out_names_its_kind() {
    let literals = gap_literals();
    // The reading worked: `sv` builds gaps in dozens of places, and six of them as left out.
    assert!(literals.len() >= 60, "found only {} gaps", literals.len());
    let left_out: Vec<&(PathBuf, String)> = literals
        .iter()
        .filter(|(_, body)| body.contains("GapReason::LeftOut"))
        .collect();
    assert!(
        left_out.len() >= 6,
        "found only {} left-out gaps",
        left_out.len()
    );
    for (file, body) in left_out {
        assert!(
            body.contains("kind:") && !body.contains("kind: None"),
            "{} builds a left-out gap with no kind:\n{body}",
            file.display()
        );
    }
}
