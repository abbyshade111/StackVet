//! Backlog 0604 and 0991 (ADR-174): ticking the checklist before going live in `sv review`. A tick is a sealed note the
//! next checklist shows as done, and never a check by hand, whatever is typed; a question, and a line about a finding,
//! are not offered; a check an older tick recorded credits nothing; and a note not sealed, or changed, is not done.

use super::super::tests::Scratch;
use super::*;

const MANIFEST: &str = "manifest-version = 1\n[app]\nname = \"Ticks\"\ndeployment = \"internet\"\n\
                        [stack]\nlanguages = [\"python\"]\n";

/// A scratch app with a report sealed where it was written, and the checklist lines that report holds.
/// The folder the report's own checker reads trusted keys from in this test process.
fn report_keys() -> &'static std::path::Path {
    sv_check::seal::key_folder_for_tests(sv_frameworks::scratch::removed_at_exit(format!(
        "sv-review-ticks-keys-{}",
        std::process::id()
    )))
}

/// Trusts the scratch app's review key where the report checks seals, as one key folder in a person's home does.
pub(in crate::review) fn trust_review_key(s: &Scratch) {
    // The setup (backlog 0816): `SV_TRUSTED_SEALS` comes before the folder this test fills, so on a computer that sets
    // it the review key is never trusted and the test fails far from why. A test cannot unset it for itself, since the
    // tests share one process and run side by side, so it says so here instead.
    assert!(
        std::env::var_os(sv_check::signed::TRUSTED_VARIABLE).is_none(),
        "the setup: {} is set on this computer, and it takes the place of the list of trusted keys this test \
         writes; run the test with it unset",
        sv_check::signed::TRUSTED_VARIABLE
    );
    let line = std::fs::read_to_string(
        s.0.join("config")
            .join("stackvet")
            .join(sv_check::signed::TRUSTED_FILE),
    )
    .expect("the setup: review made its trust line");
    std::fs::create_dir_all(report_keys()).unwrap();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(report_keys().join(sv_check::signed::TRUSTED_FILE))
        .unwrap();
    std::io::Write::write_all(&mut file, line.as_bytes()).unwrap();
}

pub(in crate::review) fn with_report(name: &str) -> (Scratch, Vec<Offered>) {
    report_keys();
    let s = Scratch::new(name);
    std::fs::write(s.app().join("app.py"), "def home():\n    return 'hi'\n").unwrap();
    std::fs::write(s.app().join("stackvet.toml"), MANIFEST).unwrap();
    write_report(&s);
    let lines = checklist_lines(&s.app().join(sv_frameworks::names::REPORT_DIR))
        .expect("the setup: the sealed report's checklist is read");
    assert!(!lines.is_empty(), "the setup: the checklist has lines");
    (s, lines)
}

pub(in crate::review) fn write_report(s: &Scratch) {
    let app = s.app();
    let folder = app.join(sv_frameworks::names::REPORT_DIR);
    let mut quiet = |_: &str| {};
    sv_cli::report_folder::write_report_folder(
        &app,
        &folder,
        "a test",
        "elsewhere",
        false,
        || {
            sv_cli::assemble_report(
                &app,
                &sv_cli::ReportOptions::reading_only("a test"),
                &sv_cli::Loaded::load()?,
            )
        },
        &mut quiet,
    )
    .unwrap();
}

/// The scratch app's own seal over a check by hand, as `sv review` made one from a tick before ADR-174.
pub(in crate::review) fn sealed_by_hand(s: &Scratch, id: &str, how: &str) -> String {
    let Some(sv_check::signed::Stored::Ready(key)) =
        sv_check::signed::SigningKey::load_from(&s.0.join("config").join("stackvet")).unwrap()
    else {
        panic!("the setup: the signing key the first run made, with no passphrase");
    };
    let mut entry = sv_manifest::HandCheck {
        reviewer: None,
        result: "done".into(),
        on: Some(Day::today().unwrap().show()),
        by: Some("owner".into()),
        how: Some(how.into()),
        confirmed: None,
        seal: None,
    };
    let app = App::of(&s.app()).unwrap();
    entry.seal = Some(
        key.for_app(&app)
            .seal(&sv_check::seal::as_strs(
                &sv_check::seal::hand_check_fields(id, &entry),
            ))
            .unwrap(),
    );
    format!(
        "{MANIFEST}\n[checked-by-hand.\"{id}\"]\nresult = \"done\"\non = \"{}\"\nby = \"owner\"\nhow = \"{how}\"\nseal = \"{}\"\n",
        entry.on.unwrap(),
        entry.seal.unwrap()
    )
}

pub(in crate::review) fn report_json(s: &Scratch) -> serde_json::Value {
    let path = s
        .app()
        .join(sv_frameworks::names::REPORT_DIR)
        .join("report.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The test made to fool it (ADR-174, ADR-169): one word, `owner`, at every question `sv review` asks.
#[test]
fn owner_typed_at_every_line_records_notes_and_no_check_by_hand() {
    let (s, lines) = with_report("ticked");
    let todo: Vec<&Offered> = lines.iter().filter(|l| l.tick).collect();
    let questions: Vec<&Offered> = lines.iter().filter(|l| l.question).collect();
    let by_hand =
        sv_check::human::HumanChecks::load(&sv_frameworks::data::file("human-checks.json"))
            .unwrap();
    let names_one = |l: &&&Offered| {
        l.requirements
            .iter()
            .any(|id| by_hand.checks.iter().any(|c| &c.id == id))
    };
    // The setup: things to do and questions, and among each a line whose requirement has a check by hand.
    assert!(todo.iter().any(|l| names_one(&l)), "{lines:?}");
    assert!(questions.iter().any(|l| names_one(&l)), "{lines:?}");
    assert!(questions.iter().all(|l| !l.tick), "{lines:?}");

    let (result, said) = s.run(&"owner\n".repeat(lines.len() + 20));
    result.unwrap();
    assert!(said.contains("Checks only you can make:"), "{said}");
    assert!(said.contains("The checklist before going live:"), "{said}");
    let manifest = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    assert!(
        manifest.checked_by_hand.is_empty(),
        "one word signed a check by hand: {:?}",
        manifest.checked_by_hand
    );
    // Every thing to do is noted, and nothing else is.
    let noted: std::collections::BTreeSet<&str> = manifest
        .checklist_done
        .iter()
        .map(|e| e.key.as_str())
        .collect();
    assert_eq!(noted, todo.iter().map(|l| l.key.as_str()).collect());
    // The questions are counted, with where they are answered, and none is shown.
    assert!(
        said.contains(&format!("{} question", questions.len()))
            && said.contains("answered in stackvet.toml"),
        "{said}"
    );
    for q in &questions {
        assert!(
            !said.contains(&shown(&q.what)),
            "offered a question: {}",
            q.what
        );
    }

    // The next report shows each noted line as done, credits nothing by hand, and offers nothing again.
    trust_review_key(&s);
    write_report(&s);
    let folder = s.app().join(sv_frameworks::names::REPORT_DIR);
    let again = checklist_lines(&folder).unwrap();
    for line in &todo {
        assert!(
            again.iter().any(|l| l.key == line.key && l.done),
            "{} done",
            line.what
        );
    }
    assert!(!report_json(&s).to_string().contains("\"by-hand\""));
    let markdown = std::fs::read_to_string(folder.join(sv_report::checklist::FILE)).unwrap();
    for words in [
        "- [x] ",
        "Ticked in `sv review` by the owner on",
        "It credits nothing",
    ] {
        assert!(markdown.contains(words), "{words}: {markdown}");
    }
    let (result, said) = s.run("\n");
    result.unwrap();
    assert!(!said.contains("The checklist before going live:"), "{said}");
}

/// The other test made to fool it: a check by hand an old tick recorded, whose seal holds and is trusted.
#[test]
fn a_sealed_check_from_an_old_tick_credits_nothing_and_the_report_says_why() {
    const ID: &str = "V12.2.2";
    let (s, _) = with_report("old-tick");
    s.run("").0.unwrap();
    trust_review_key(&s);
    let manifest = s.app().join("stackvet.toml");
    let status = |r: &serde_json::Value| -> String {
        let rows = r["requirements"]
            .as_array()
            .expect("the setup: requirements");
        let row = rows
            .iter()
            .find(|q| q["id"] == ID)
            .expect("the setup: it applies");
        row["status"].as_str().unwrap().to_owned()
    };
    // The setup: sealed the same way in a person's own words, it is the owner's check by hand.
    std::fs::write(
        &manifest,
        sealed_by_hand(&s, ID, "Opened the live site; the certificate is trusted."),
    )
    .unwrap();
    write_report(&s);
    assert_eq!(status(&report_json(&s)), "by-hand");

    let tick = "Ticked on the checklist before going live: Set up HTTPS at your host.";
    std::fs::write(&manifest, sealed_by_hand(&s, ID, tick)).unwrap();
    write_report(&s);
    let report = report_json(&s);
    assert_eq!(status(&report), "not-verified");
    let gaps = report["gaps"].to_string();
    assert!(
        gaps.contains("1 check by hand recorded from a tick on the checklist") && gaps.contains(ID),
        "{gaps}"
    );
    // A tick on a question signed the requirement it decides on. Where that one does not apply, there is nothing to check.
    const JAVA: &str = "V1.3.8";
    assert!(
        !report["requirements"]
            .to_string()
            .contains(&format!("\"{JAVA}\"")),
        "the setup: {JAVA} does not apply to this app"
    );
    let text = std::fs::read_to_string(&manifest).unwrap();
    let both = sealed_by_hand(&s, JAVA, tick);
    let other = &both[both.find("[checked-by-hand").expect("the setup: an entry")..];
    std::fs::write(&manifest, format!("{text}\n{other}")).unwrap();
    let held = sv_manifest::Manifest::load(&manifest).expect("the setup: it reads");
    assert_eq!(held.checked_by_hand.len(), 2, "the setup: two old ticks");
    write_report(&s);
    // The check itself is offered in its place, saying why, and never as an answer already given.
    let (result, said) = s.run("");
    result.unwrap();
    assert!(!said.contains("as stackvet.toml gives it"), "{said}");
    assert!(
        said.contains("(recorded from a tick before 28 December 2026, which no longer counts)"),
        "{said}"
    );
    assert!(said.contains(&format!("\n  {ID} ")), "{said}");
    assert!(!said.contains(JAVA), "{said}");
}

/// A line about something the report found is settled by the next report, so it is never offered, and a note written for
/// one before ADR-174 does not show it as done.
#[test]
fn a_line_about_a_finding_is_counted_and_not_offered() {
    let (s, _) = with_report("found");
    std::fs::write(
        s.app().join("app.py"),
        "from flask import Flask\napp = Flask(__name__)\napp.run(debug=True)\nx = eval(input())\n",
    )
    .unwrap();
    write_report(&s);
    let lines = checklist_lines(&s.app().join(sv_frameworks::names::REPORT_DIR)).unwrap();
    let found: Vec<&Offered> = lines.iter().filter(|l| !l.tick && !l.question).collect();
    assert!(
        !found.is_empty(),
        "the setup: a line about a finding: {lines:?}"
    );
    let (result, said) = s.run(&"owner\n".repeat(lines.len() + 20));
    result.unwrap();
    assert!(
        said.contains("about something the last report found"),
        "{said}"
    );
    let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    for line in &found {
        assert!(
            !m.checklist_done.iter().any(|e| e.key == line.key),
            "{}",
            line.what
        );
    }
}

#[test]
fn a_report_that_does_not_say_which_lines_are_things_to_do_offers_none() {
    let (s, lines) = with_report("older");
    assert!(lines.iter().any(|l| l.tick), "the setup: lines to offer");
    // As a report written before ADR-174 is: sealed, with a checklist and no `tick`. The seal is not what is tested,
    // so the file is read as it is.
    let mut report = report_json(&s);
    for line in report["checklist"].as_array_mut().unwrap() {
        line.as_object_mut().unwrap().remove("tick");
    }
    assert!(
        read_lines(&report)
            .unwrap_err()
            .contains("28 December 2026")
    );
}

#[test]
fn a_note_not_sealed_or_changed_since_is_not_shown_done() {
    let (s, lines) = with_report("unsealed");
    let line = lines
        .iter()
        .find(|l| l.tick)
        .expect("the setup: a line that can be ticked");
    // One with no seal, as the AI coding tool could write it, and one sealed by nobody.
    let manifest = format!(
        "{MANIFEST}\n[[checklist-done]]\nkey = \"{}\"\nwhat = \"{}\"\nby = \"owner\"\non = \"2026-10-16\"\n\n\
         [[checklist-done]]\nkey = \"{}\"\nwhat = \"{}\"\nby = \"owner\"\non = \"2026-10-16\"\nseal = \"v3:x:00\"\n",
        line.key,
        line.what.replace('"', "\\\""),
        line.key,
        line.what.replace('"', "\\\"")
    );
    std::fs::write(s.app().join("stackvet.toml"), manifest).unwrap();
    write_report(&s);
    let again = checklist_lines(&s.app().join(sv_frameworks::names::REPORT_DIR)).unwrap();
    assert!(
        again.iter().any(|l| l.key == line.key && !l.done),
        "an entry whose seal does not hold is not done"
    );
}

#[test]
fn with_no_report_yet_review_says_so_plainly() {
    // Backlog 0636: the owner's build was told its folder "holds no marker of sv's" before any report had made it.
    let s = Scratch::new("no-report");
    std::fs::write(s.app().join("app.py"), "x = 1\n").unwrap();
    std::fs::write(s.app().join("stackvet.toml"), MANIFEST).unwrap();
    assert!(
        !s.app().join("stackvet-report").exists(),
        "the setup: no report folder"
    );
    let (result, said) = s.run("");
    result.unwrap();
    assert!(
        said.contains("No report has been written for this app yet, so there is no checklist before going live"),
        "{said}"
    );
    assert!(!said.contains("holds no marker"), "{said}");
}

#[test]
fn a_report_folder_sv_did_not_mark_is_said_as_that() {
    let s = Scratch::new("unmarked-report");
    std::fs::write(s.app().join("app.py"), "x = 1\n").unwrap();
    std::fs::write(s.app().join("stackvet.toml"), MANIFEST).unwrap();
    std::fs::create_dir_all(s.app().join("stackvet-report")).unwrap();
    std::fs::write(s.app().join("stackvet-report/report.json"), "{}").unwrap();
    let (result, said) = s.run("");
    result.unwrap();
    assert!(
        said.contains("The checklist before going live was not offered")
            && said.contains("holds no marker of sv's"),
        "{said}"
    );
}
