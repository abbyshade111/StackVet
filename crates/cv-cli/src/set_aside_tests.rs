//! What `[[finding-review]]` comes to in `cv` (backlog 0903), below the command: which entries are `cv`'s to judge, what
//! is said of one that matches nothing, and an outside tool's finding set aside. `tests/set_aside.rs` runs the command.

use super::*;
use crate::tools::ToolLine;
use sv_check::seal::{App, Key, as_strs, finding_review_fields};
use sv_core::Finding;

const TODAY_WHY: &str = "Read on the host: the runtime maps this user to one with no rights there.";

struct Set {
    _root: sv_frameworks::scratch::Scratch,
    app: std::path::PathBuf,
    keys: std::path::PathBuf,
    checked: Checked,
}

fn set(test: &str) -> Set {
    let root = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "cv-set-aside-unit-{test}-{}",
        std::process::id()
    ));
    let app = root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("Dockerfile"), "FROM alpine:3.20@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nUSER root\n").unwrap();
    std::fs::write(app.join("notes.yaml"), "a: b\n").unwrap();
    let table = cv_rules::defaults::Table::load().unwrap();
    let checked = cv_rules::check_declared(&app, &table, cv_rules::Declared::default());
    assert_eq!(
        checked.evidence.findings.len(),
        1,
        "the setup: the root user is found"
    );
    let keys = root.join("keys");
    Set {
        _root: root,
        app,
        keys,
        checked,
    }
}

fn tools(status: Status, findings: Vec<Finding>) -> Tools {
    Tools {
        tools: vec![ToolLine {
            id: "hadolint".into(),
            name: "hadolint".into(),
            status,
            version: None,
            said: vec!["because".into()],
            handed: vec!["Dockerfile".into()],
            findings: findings.len(),
            agreed: 0,
            measured: None,
        }],
        findings,
    }
}

fn entry(rule: &str, file: &str, fingerprint: &str, verdict: &str) -> FindingReview {
    FindingReview {
        rule: rule.into(),
        file: file.into(),
        fingerprint: fingerprint.into(),
        verdict: verdict.into(),
        why: TODAY_WHY.into(),
        by: Some("Sam Lee".into()),
        on: Some(Day::today().unwrap().show()),
        seal: None,
    }
}

impl Set {
    /// `entry`, sealed as `sv review` seals one.
    fn sealed(&self, mut entry: FindingReview) -> FindingReview {
        let (key, _) = Key::load_or_make_in(&self.keys).unwrap();
        let key = key.for_app(&App::of(&self.app).unwrap());
        entry.seal = Some(key.seal(&as_strs(&finding_review_fields(&entry))));
        entry
    }

    fn settle(&mut self, entries: &[FindingReview], tools: Option<&mut Tools>) -> Reviewed {
        let seals = Checker::in_folder(Some(&self.keys), &self.app);
        settle_by(&self.app, entries, &mut self.checked, tools, &seals)
    }
}

#[test]
fn every_rule_of_cvs_own_is_named_as_one_and_no_tools_family_is() {
    let set = set("names");
    assert!(set.checked.rules.len() > 10);
    for rule in &set.checked.rules {
        assert!(rule.id.starts_with(OWN), "{}", rule.id);
        assert!(sv_check::lapses::is_configvets(rule.id), "{}", rule.id);
    }
    let adapters = crate::tools::load().unwrap();
    let mut families: Vec<String> = (adapters.all().iter())
        .map(|a| format!("{}.", a.id))
        .collect();
    families.sort();
    let mut named = TOOLS.map(str::to_owned).to_vec();
    named.sort();
    assert_eq!(
        families, named,
        "an outside tool whose entries cv leaves to sv"
    );
}

#[test]
fn a_tools_finding_is_set_aside_from_its_own_list_and_cvs_stays() {
    let mut set = set("tool");
    let mut theirs = set.checked.evidence.findings[0].clone();
    theirs.rule_id = "hadolint.DL3002".into();
    let mut other = theirs.clone();
    other.rule_id = "hadolint.DL3018".into();
    let named = sv_check::review::fingerprint(&set.app, &theirs);
    let review = set.sealed(entry("hadolint.DL3002", "Dockerfile", &named, FALSE_ALARM));
    let mut tools = tools(Status::Ran, vec![theirs, other]);
    let reviewed = set.settle(&[review], Some(&mut tools));
    assert_eq!(reviewed.not_counted, Vec::<String>::new());
    assert_eq!(reviewed.false_alarms().count(), 1);
    let left: Vec<&str> = tools.findings.iter().map(|f| f.rule_id.as_str()).collect();
    assert_eq!(left, ["hadolint.DL3018"]);
    let own: Vec<&str> = (set.checked.evidence.findings.iter())
        .map(|f| f.rule_id.as_str())
        .collect();
    assert_eq!(own, ["cv.container-root"]);
}

#[test]
fn an_entry_that_matches_nothing_says_whether_anything_looked() {
    let gone = "no finding matches it any more";
    let not_looked = "not looked for this time";
    for (what, review, status, says, why) in [
        (
            "a file read, and no such finding in it",
            entry("cv.container-root", "Dockerfile", "v2-0", FALSE_ALARM),
            Status::Ran,
            gone,
            "",
        ),
        (
            "a file that is not there",
            entry("cv.container-root", "gone/Dockerfile", "v2-0", FALSE_ALARM),
            Status::Ran,
            gone,
            "",
        ),
        (
            "a file that is there and is not one cv reads",
            entry("cv.container-root", "notes.yaml", "v2-0", FALSE_ALARM),
            Status::Ran,
            not_looked,
            "did not read notes.yaml",
        ),
        (
            "a tool that ran over the file",
            entry("hadolint.DL3002", "Dockerfile", "v2-0", FALSE_ALARM),
            Status::Ran,
            gone,
            "",
        ),
        (
            "a tool that did not run",
            entry("hadolint.DL3002", "Dockerfile", "v2-0", FALSE_ALARM),
            Status::NotRun,
            not_looked,
            "hadolint not run: because",
        ),
        (
            "a tool that ran in part",
            entry("hadolint.DL3002", "Dockerfile", "v2-0", FALSE_ALARM),
            Status::InPart,
            not_looked,
            "because",
        ),
        (
            "a tool this run has no line for",
            entry("trivy.DS-0002", "Dockerfile", "v2-0", FALSE_ALARM),
            Status::Ran,
            not_looked,
            "was not run",
        ),
        (
            "a rule cv does not have",
            entry("cv.*", "Dockerfile", "v2-0", FALSE_ALARM),
            Status::Ran,
            "has no such rule",
            "not a sign the finding was fixed",
        ),
        (
            "a verdict for test code",
            entry("cv.container-root", "Dockerfile", "v2-0", COUNTS),
            Status::Ran,
            "every finding of `cv`'s counts already",
            "",
        ),
    ] {
        let mut set = set("unmatched");
        let review = set.sealed(review);
        let mut tools = tools(status, Vec::new());
        let reviewed = set.settle(&[review], Some(&mut tools));
        assert_eq!(set.checked.evidence.findings.len(), 1, "{what}");
        assert!(reviewed.set_aside.is_empty(), "{what}");
        let [said] = reviewed.not_counted.as_slice() else {
            panic!("{what}: {:?}", reviewed.not_counted);
        };
        assert!(said.contains(says) && said.contains(why), "{what}: {said}");
    }
}

#[test]
fn a_file_not_read_or_left_out_is_not_a_finding_gone() {
    let mut set = set("unread");
    let tests = set.app.join("tests");
    std::fs::create_dir_all(&tests).unwrap();
    std::fs::write(tests.join("Dockerfile"), "FROM alpine:3.20\n").unwrap();
    std::fs::write(set.app.join("compose.yaml"), "services: [\n").unwrap();
    let table = cv_rules::defaults::Table::load().unwrap();
    set.checked = cv_rules::check_declared(&set.app, &table, cv_rules::Declared::default());
    assert_eq!(set.checked.unread.len(), 1, "the setup");
    assert_eq!(set.checked.left_out.len(), 1, "the setup");
    let entries = [
        entry("cv.compose-privileged", "compose.yaml", "v2-0", FALSE_ALARM),
        entry("cv.container-root", "tests/Dockerfile", "v2-0", FALSE_ALARM),
    ];
    let reviewed = set.settle(&entries, None);
    assert!(
        reviewed.not_counted[0].contains("compose.yaml could not be read"),
        "{:?}",
        reviewed.not_counted
    );
    assert!(
        reviewed.not_counted[1].contains("tests/Dockerfile was left out"),
        "{:?}",
        reviewed.not_counted
    );
}

#[test]
fn an_entry_for_sv_is_counted_and_left_to_it() {
    let mut set = set("for-sv");
    let entries = [
        entry("ast.open-redirect", "app.py", "v2-0", FALSE_ALARM),
        entry(
            "config.security-contact",
            "SECURITY.md",
            "v2-0",
            ACCEPTED_RISK,
        ),
    ];
    let reviewed = set.settle(&entries, None);
    assert_eq!(reviewed.for_sv, 2);
    assert!(reviewed.not_counted.is_empty());
    assert!(reviewed.listing().contains("2 more entries"));
    // With no entry at all, nothing is said, and the findings are still named for a review.
    let none = set.settle(&[], None);
    assert_eq!(none.listing(), "");
    assert!(
        set.checked.evidence.findings[0]
            .fingerprint
            .starts_with("v2-")
    );
}
