//! What a person confirmed about a file counts in a fresh copy of the app, as a pipeline makes one, and stops counting there
//! when the file changed (ADR-187, backlog 1033).

use std::path::Path;
use std::process::Command;
use sv_check::advisories::Day;
use sv_check::test_support::{scratch, status_of};

const ID: &str = "V8.3.1";

fn git(dir: &Path, args: &[&str]) {
    let run = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn a_confirmed_answer_counts_in_a_clone_until_its_file_changes() {
    let root = scratch("clone");
    let app = root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("app.py"), "def home():\n    return 'hi'\n").unwrap();
    let example =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tested-notes/stackvet.toml");
    let manifest = std::fs::read_to_string(example).unwrap();
    std::fs::write(app.join("stackvet.toml"), &manifest).unwrap();
    // Signed on one computer, and reported on another that knows only the key's public half, as a pipeline does.
    let signing = sv_check::signed::SigningKey::make_in(&root.join("keys"), None).unwrap();
    let here = sv_check::seal::App::of(&app).unwrap();
    let trusted = signing.trusted_line(&here).unwrap();
    let key = signing.for_app(&here);
    // Two days ago, so every file of a copy made today is newer.
    let on = Day(Day::today().unwrap().0 - 2).show();
    let sign = |fingerprint: Option<String>| {
        let mut c = sv_manifest::Confirmed {
            by: Some("owner".into()),
            on: Some(on.clone()),
            how: Some("Sent a POST to the site and got 405.".into()),
            answer: Some("yes".into()),
            r#where: Some("app.py".into()),
            fingerprint,
            ..Default::default()
        };
        let fields = sv_check::seal::manifest_confirmation_fields("design", ID, &c);
        c.seal = Some(key.seal(&sv_check::seal::as_strs(&fields)).unwrap());
        let kept =
            (c.fingerprint.as_ref()).map_or(String::new(), |f| format!("fingerprint = \"{f}\", "));
        let entry = format!(
            "\n[design]\n\"{ID}\" = {{ answer = \"yes\", where = \"app.py\", by = \"ai-tool\", confirmed = {{ by = \"owner\", \
             on = \"{on}\", answer = \"yes\", where = \"app.py\", how = \"Sent a POST to the site and got 405.\", {kept}seal = \
             \"{}\" }} }}\n",
            c.seal.unwrap()
        );
        std::fs::write(app.join("stackvet.toml"), format!("{manifest}{entry}")).unwrap();
    };
    git(&app, &["init", "-q"]);
    let cloned = |name: &str| {
        git(&app, &["add", "-A"]);
        git(&app, &["commit", "-q", "-m", name]);
        let from = app.display().to_string();
        git(&root, &["clone", "-q", &from, name]);
        let out = root.join(format!("{name}-report"));
        let run = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("SV_TRUSTED_SEALS", &trusted)
            .arg("report")
            .arg(root.join(name))
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        let page = std::fs::read_to_string(out.join("compliance.md"));
        page.unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&run.stderr)))
    };
    const CONFIRMED: &str = "stated by the AI coding tool, confirmed through sv review";

    // As it was before what the file said was kept, so the fault is known to show here.
    sign(None);
    let before = cloned("before");
    assert!(!status_of(&before, ID).starts_with(CONFIRMED));
    assert!(
        before.contains("going by its date"),
        "{}",
        status_of(&before, ID)
    );

    sign(sv_check::review::file_fingerprint(&app, "app.py"));
    let kept = cloned("kept");
    let status = status_of(&kept, ID);
    assert!(status.starts_with(CONFIRMED), "{status}");

    std::fs::write(app.join("app.py"), "def home():\n    return 'bye'\n").unwrap();
    let changed = cloned("changed");
    assert!(!status_of(&changed, ID).starts_with(CONFIRMED));
    assert!(changed.contains(&format!(
        "{ID} (app.py has changed since it was confirmed on {on})"
    )));
}
