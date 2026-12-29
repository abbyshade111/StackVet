//! The access rules of the hosted backends AI-built apps use: Firebase's rules files and Supabase's
//! migrations (gap analysis, item 10).
//!
//! An app built with Lovable, Bolt, and the like often has no server code of its own between the
//! browser and the database: the browser talks to Firebase or Supabase directly, and these rules are
//! the whole of its access control. Nothing read them, so `allow read, write: if true;` and a table
//! with no row-level security drew no finding.
//!
//! Each check here only ever finds. A rules file that holds none of these shapes may still let one
//! user read another's data in a way a file cannot show, so a clean reading credits nothing.
//!
//! `conditions` reads whom a condition lets in, `migrations` what a Supabase project's migrations leave, `supabase` what
//! is said of that, and `buckets` the storage buckets that are public.

mod buckets;
mod conditions;
mod migrations;
mod supabase;

use crate::config::ConfigReport;
use crate::finding::{Confidence, Finding, Location, Severity};
use conditions::Lets;
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::OnceLock;
use sv_scan::files::Listing;
use sv_scan::text::line_of;

pub const FIREBASE_OPEN: &str = "config.firebase-rules-open";
pub const FIREBASE_ANY_SIGNED_IN: &str = "config.firebase-rules-any-signed-in";
pub const TABLE_WITHOUT_RLS: &str = "config.supabase-table-without-rls";
pub const POLICY_ALLOWS_ALL: &str = "config.supabase-policy-allows-all";
pub const POLICY_ANY_SIGNED_IN: &str = "config.supabase-policy-any-signed-in";
pub const POLICY_READS_ALL: &str = "config.supabase-policy-reads-all";
pub const PUBLIC_BUCKET: &str = "config.supabase-bucket-public";

/// Reads every rules file and migration in the app, and adds what it finds to `report`.
pub fn check(listing: &Listing, report: &mut ConfigReport) {
    // Each project's migrations, by the folder they are in and then by name, which is the order they run in.
    let mut projects: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut schemas: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut buckets = Vec::new();
    // A file of these kinds that is there and could not be read is said, each kind under the check that reads it
    // (backlog 0876): until 25 December 2026 it was passed over without a word.
    let mut unread_rules = crate::missed::Missed::default();
    let mut unread_migrations = crate::missed::Missed::default();
    let mut unread_config = crate::missed::Missed::default();
    for entry in listing.app_files() {
        let name = entry.file_name();
        let file = entry.relative.as_str();
        if name.ends_with(".sql")
            && let Some((folder, written_as)) = project_of(file)
        {
            if let Some(text) = unread_migrations.text(entry) {
                let projects = match written_as {
                    WrittenAs::Migration => &mut projects,
                    WrittenAs::Schema => &mut schemas,
                };
                projects
                    .entry(folder.to_owned())
                    .or_default()
                    .insert(entry.relative.clone(), without_sql_comments(&text));
            }
        } else if name.ends_with(".rules") {
            if let Some(text) = unread_rules.text(entry).filter(|t| is_firebase_rules(t)) {
                report.findings.extend(firebase(file, &text));
            }
        } else if name.ends_with("database.rules.json") {
            if let Some(text) = unread_rules.text(entry) {
                report.findings.extend(realtime(file, &text));
            }
        } else if (file == "supabase/config.toml" || file.ends_with("/supabase/config.toml"))
            && let Some(text) = unread_config.text(entry)
        {
            buckets.extend(buckets::in_config(file, &text));
        }
    }
    unread_rules.say(
        report,
        FIREBASE_OPEN,
        "whether it holds Firebase rules that let anyone read or write is not known",
    );
    unread_config.say(
        report,
        PUBLIC_BUCKET,
        "whether it makes a storage bucket public is not known",
    );
    // Which tables have row-level security is worked out across every migration: a table one file creates is often
    // protected by a later one. With a migration unread, a table named as unprotected may be protected there, and
    // a table it creates is not seen at all, so nothing is concluded about any table.
    let all_read = !unread_migrations.say(
        report,
        TABLE_WITHOUT_RLS,
        "which tables have row-level security switched on was not worked out: that file may create a table, or \
         switch it on for one",
    );
    // The migrations are made from the schema files and hold what they hold, so those are read only where there are no
    // migrations.
    for (folder, files) in schemas {
        projects.entry(folder).or_insert(files);
    }
    let made_in_code = buckets::in_code(listing);
    let public_elsewhere: Vec<String> = buckets
        .iter()
        .chain(&made_in_code)
        .map(|b| b.name.clone())
        .collect();
    let mut meant = supabase::MayBeMeant::default();
    for files in projects.values() {
        let mut project = migrations::Project::default();
        for (file, sql) in files {
            project.run(file, sql);
        }
        supabase::policies(&project, &public_elsewhere, report, &mut meant);
        if all_read {
            supabase::tables(&project, report);
        }
        buckets.append(&mut project.buckets);
    }
    meant.say(report);
    buckets.extend(made_in_code);
    buckets::judge(buckets, report);
}

/// How a Supabase project's tables are written: as steps, or as what they should be, from which the Supabase CLI makes the
/// steps (`supabase db diff`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WrittenAs {
    Migration,
    Schema,
}

/// The folder of the Supabase project a file of SQL is in, as the Supabase CLI lays it out: empty at the top.
fn project_of(path: &str) -> Option<(&str, WrittenAs)> {
    [
        ("supabase/migrations/", WrittenAs::Migration),
        ("supabase/schemas/", WrittenAs::Schema),
    ]
    .into_iter()
    .find_map(|(folder, written_as)| {
        if path.starts_with(folder) {
            return Some(("", written_as));
        }
        let at = path.find(&format!("/{folder}"))?;
        Some((&path[..at], written_as))
    })
}

/// Whether a `.rules` file is Firebase's: it names the service it guards.
fn is_firebase_rules(text: &str) -> bool {
    text.contains("service cloud.firestore") || text.contains("service firebase.storage")
}

/// The text with its comments made spaces, byte for byte, so every position and line is where it was.
fn blank(text: &str, pattern: &Regex) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for m in pattern.find_iter(text) {
        out.push_str(&text[from..m.start()]);
        out.extend(
            m.as_str()
                .bytes()
                .map(|b| if b == b'\n' { '\n' } else { ' ' }),
        );
        from = m.end();
    }
    out.push_str(&text[from..]);
    out
}

fn without_c_comments(text: &str) -> String {
    static COMMENT: OnceLock<Regex> = OnceLock::new();
    let comment =
        COMMENT.get_or_init(|| Regex::new(r"(?s)//[^\n]*|/\*.*?\*/").expect("a fixed pattern"));
    blank(text, comment)
}

fn without_sql_comments(text: &str) -> String {
    static COMMENT: OnceLock<Regex> = OnceLock::new();
    let comment =
        COMMENT.get_or_init(|| Regex::new(r"(?s)--[^\n]*|/\*.*?\*/").expect("a fixed pattern"));
    blank(text, comment)
}

/// Each `allow` in a Firestore or Storage rules file that lets anybody in, or anybody who has signed in: one with no
/// condition, `if true`, only the date "test mode" sets (`request.time < timestamp.date(...)`), which lets everybody in
/// until that day, or only that somebody is signed in.
fn firebase(file: &str, text: &str) -> Vec<Finding> {
    static ALLOW: OnceLock<Regex> = OnceLock::new();
    let allow = ALLOW.get_or_init(|| {
        Regex::new(r"(?s)\ballow\s+([a-z, ]+?)\s*(?::\s*if\s+([^;]*?))?\s*;")
            .expect("a fixed pattern")
    });
    let code = without_c_comments(text);
    let conditions = conditions::Firebase::of(&code);
    allow
        .captures_iter(&code)
        .filter_map(|c| {
            let what = c[1].trim().to_owned();
            let condition = c.get(2).map(|m| {
                m.as_str()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            });
            let at = c.get(0).map_or(0, |m| m.start());
            let line = line_of(&code, at);
            let named = format!("`allow {what}` at {}", firestore_path(&code, at));
            let Some(cond) = condition else {
                let what = format!("`allow {what}` with no condition at all");
                return Some(open_rule(file, line, &what, &named));
            };
            match conditions.lets(&cond) {
                Lets::Fewer => None,
                Lets::Anybody => {
                    let how = if cond == "true" {
                        "with `if true`".to_owned()
                    } else if cond.starts_with("request.time") {
                        format!(
                            "with only a date as its condition (`if {cond}`), as Firebase's test mode writes it"
                        )
                    } else {
                        format!("with a condition everybody meets (`if {cond}`)")
                    };
                    Some(open_rule(
                        file,
                        line,
                        &format!("`allow {what}` {how}"),
                        &named,
                    ))
                }
                Lets::SignedIn => {
                    let reach = Reach::of(what.split(',').map(str::trim))?;
                    let what = format!("`allow {what}` with `if {cond}`");
                    Some(signed_in_rule(file, line, &what, &named, reach))
                }
            }
        })
        .collect()
}

/// What a rule lets somebody do to a record that is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    Read,
    Change,
}

impl Reach {
    /// `None` for one that only adds a record, which reaches nobody else's.
    fn of<'a>(what: impl Iterator<Item = &'a str>) -> Option<Self> {
        what.filter_map(|one| match one {
            "write" | "update" | "delete" => Some(Self::Change),
            "read" | "get" | "list" => Some(Self::Read),
            _ => None,
        })
        .reduce(|a, b| if a == Self::Change { a } else { b })
    }
}

/// Each `.read` or `.write` in a Realtime Database rules file that lets anybody in, or anybody who has signed in.
fn realtime(file: &str, text: &str) -> Vec<Finding> {
    static RULE: OnceLock<Regex> = OnceLock::new();
    let rule = RULE.get_or_init(|| {
        Regex::new(r#""\.(read|write)"\s*:\s*(?:(true)\b|"([^"]*)")"#).expect("a fixed pattern")
    });
    let code = without_c_comments(text);
    rule.captures_iter(&code)
        .filter_map(|c| {
            let at = c.get(0).map_or(0, |m| m.start());
            let line = line_of(&code, at);
            let named = format!("`.{}` at {}", &c[1], realtime_path(&code, at));
            let condition = c.get(2).or(c.get(3)).map_or("", |m| m.as_str());
            match conditions::realtime(condition) {
                Lets::Fewer => None,
                Lets::Anybody => {
                    let what = if condition.starts_with("now") {
                        format!(
                            "`\".{}\": \"{condition}\"`, only a date, as Firebase's test mode writes it",
                            &c[1]
                        )
                    } else {
                        format!("`\".{}\": {condition}`", &c[1])
                    };
                    Some(open_rule(file, line, &what, &named))
                }
                Lets::SignedIn => {
                    let what = format!("`\".{}\": \"{condition}\"`", &c[1]);
                    let reach = Reach::of(std::iter::once(&c[1]))?;
                    Some(signed_in_rule(file, line, &what, &named, reach))
                }
            }
        })
        .collect()
}

#[track_caller]
fn base(rule_id: &str, title: &str, file: &str, line: usize, description: String) -> Finding {
    crate::finding::found(Finding {
        evidence: Vec::new(),
        also_reported_by: Vec::new(),
        fingerprint: String::new(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
        rule_id: rule_id.to_owned(),
        title: title.to_owned(),
        severity: Severity::High,
        confidence: Confidence::High,
        location: Location {
            file: file.to_owned(),
            line,
        },
        secret: None,
        // Data-level access first: these rules decide whose records anybody can reach.
        requirement_ids: vec!["V8.2.2".into(), "V8.2.1".into()],
        cwe: vec!["CWE-284".into()],
        description,
        impact: String::new(),
        fix: String::new(),
    })
}

/// A finding about whose records can be reached, and not about what a person's role lets them do: V8.2.2 alone.
fn only_data(mut f: Finding) -> Finding {
    f.requirement_ids = vec!["V8.2.2".into()];
    f.cwe = vec!["CWE-862".into()];
    f
}

/// The labels of the blocks that enclose `at` in `code`, outermost first. `opener` matches a block's opening with
/// its label as the first group, or a lone `{` or `}`; a `{` it gives no label for encloses without a name.
fn enclosing(code: &str, at: usize, opener: &Regex) -> Vec<String> {
    let mut open: Vec<Option<String>> = Vec::new();
    for found in opener.captures_iter(code) {
        let whole = found.get(0).expect("the whole match");
        if whole.start() >= at {
            break;
        }
        match (found.get(1), whole.as_str()) {
            (Some(label), _) => open.push(Some(label.as_str().to_owned())),
            (None, "}") => {
                open.pop();
            }
            (None, _) => open.push(None),
        }
    }
    open.into_iter().flatten().collect()
}

/// Where in a Firestore or Storage rules file the statement at `at` sits, for a title: the paths of the `match`
/// blocks around it, joined, without the `/databases/{database}/documents` every Firestore file begins with.
fn firestore_path(code: &str, at: usize) -> String {
    static OPENER: OnceLock<Regex> = OnceLock::new();
    static ROOT: OnceLock<Regex> = OnceLock::new();
    // A path's own `{name}` parts are inside the path, which has no space in it, so they are not taken for blocks.
    let opener =
        OPENER.get_or_init(|| Regex::new(r"\bmatch\s+(/\S*)\s*\{|[{}]").expect("a fixed pattern"));
    let root = ROOT
        .get_or_init(|| Regex::new(r"^/databases/\{[^}]*\}/documents").expect("a fixed pattern"));
    let path = enclosing(code, at, opener).concat();
    let path = root.replace(&path, "");
    if path.is_empty() {
        "the top of the rules".to_owned()
    } else {
        format!("`{path}`")
    }
}

/// Where in a Realtime Database rules file the key at `at` sits, for a title: the keys around it, below `rules`.
fn realtime_path(code: &str, at: usize) -> String {
    static OPENER: OnceLock<Regex> = OnceLock::new();
    let opener =
        OPENER.get_or_init(|| Regex::new(r#""([^"]+)"\s*:\s*\{|[{}]"#).expect("a fixed pattern"));
    let keys = enclosing(code, at, opener);
    let below: &[String] = match keys.split_first() {
        Some((first, rest)) if first == "rules" => rest,
        _ => &keys,
    };
    if below.is_empty() {
        "the top of the database".to_owned()
    } else {
        format!("`/{}`", below.join("/"))
    }
}

#[track_caller]
fn open_rule(file: &str, line: usize, what: &str, named: &str) -> Finding {
    let mut f = base(
        FIREBASE_OPEN,
        &crate::finding::naming("The Firebase rules let anybody in", named),
        file,
        line,
        format!(
            "`{file}` has {what}. These rules are the app's access control: the browser reads and \
             writes the database directly, and this rule lets anybody do so, signed in or not."
        ),
    );
    f.impact = "Anybody who finds the app's Firebase project (its settings are in the page every \
                visitor loads) can read every record it guards, and change or delete them."
        .into();
    f.fix = OWN_RECORDS.into();
    f
}

/// How to write a Firebase rule that ties a record to a person. Being signed in is said to be not enough: it was the first
/// thing this text offered until backlog 0888.
const OWN_RECORDS: &str = "Give each rule a condition that ties the record to the person asking. In Firestore, for a \
     record that is there: `if request.auth != null && request.auth.uid == resource.data.owner`, or compare with the \
     document's id; for one being added, `request.resource.data.owner`. In the Realtime Database: `auth != null && \
     auth.uid === $uid`. Asking only that somebody is signed in is not enough where anybody can make an account. \
     Firebase's rules simulator checks a rule before it is published.";

#[track_caller]
fn signed_in_rule(file: &str, line: usize, what: &str, named: &str, reach: Reach) -> Finding {
    let can = match reach {
        Reach::Read => "read",
        Reach::Change => "change or delete",
    };
    let mut f = only_data(base(
        FIREBASE_ANY_SIGNED_IN,
        &crate::finding::naming(
            "The Firebase rules let anybody who has signed in reach every record",
            named,
        ),
        file,
        line,
        format!(
            "`{file}` has {what}. That asks only that somebody has signed in, so any of them can {can} every record the \
             rule covers, not only their own. Signing in shows who somebody is, not what they may reach.{}",
            if reach == Reach::Read {
                " If these records are meant for everybody with an account, mark this as a false alarm in `sv review` \
                 and say so."
            } else {
                ""
            }
        ),
    ));
    if reach == Reach::Read {
        f.severity = Severity::Medium;
        f.confidence = Confidence::Medium;
    }
    f.impact = format!(
        "Where anybody can make an account, this lets in anybody who does: they can {can} other people's records."
    );
    f.fix = OWN_RECORDS.into();
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(file: &str, text: &str) -> Vec<(String, usize)> {
        let dir = sv_frameworks::scratch::Scratch::unmade(format!(
            "sv-hosted-rules-{}-{}",
            file.replace('/', "-"),
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).ok();
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        let mut report = ConfigReport::default();
        check(&Listing::of(&dir), &mut report);
        std::fs::remove_dir_all(&dir).ok();
        assert!(report.passed.is_empty(), "these checks never credit");
        report
            .findings
            .into_iter()
            .map(|f| (f.rule_id, f.location.line))
            .collect()
    }

    #[test]
    fn the_configuration_checks_read_them() {
        // The path `sv check` takes, so a check written here and never called is caught.
        let dir = sv_frameworks::scratch::Scratch::unmade(format!(
            "sv-hosted-rules-wired-{}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("supabase/migrations")).unwrap();
        std::fs::write(
            dir.join("firestore.rules"),
            "service cloud.firestore {\n  match /{doc=**} {\n    allow read, write: if true;\n  }\n}\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("supabase/migrations/1.sql"),
            "create table notes (id int);\n",
        )
        .unwrap();
        let report = crate::config::check_dir(&dir);
        std::fs::remove_dir_all(&dir).ok();
        let ids: Vec<&str> = report.findings.iter().map(|f| f.rule_id.as_str()).collect();
        assert!(ids.contains(&FIREBASE_OPEN), "{ids:?}");
        assert!(ids.contains(&TABLE_WITHOUT_RLS), "{ids:?}");
    }

    #[test]
    fn firebase_rules_that_let_anybody_in_are_found_at_their_line() {
        let head = "rules_version = '2';\nservice cloud.firestore {\n  match /databases/{db}/documents {\n";
        for allow in [
            "allow read, write: if true;",
            "allow read, write;",
            "allow read, write: if request.time < timestamp.date(2026, 11, 7);",
            "allow write:\n      if true;",
        ] {
            let text =
                format!("{head}    match /notes/{{id}} {{\n      {allow}\n    }}\n  }}\n}}\n");
            assert_eq!(
                found("firestore.rules", &text),
                [(FIREBASE_OPEN.to_owned(), 5)],
                "{allow}"
            );
        }
        // Storage is the same language.
        let storage = "service firebase.storage {\n  match /b/{bucket}/o {\n    allow read, write: if true;\n  }\n}\n";
        assert_eq!(
            found("storage.rules", storage),
            [(FIREBASE_OPEN.to_owned(), 3)]
        );
        // What a careful rule looks like is left alone, and so is a commented-out open one.
        for allow in [
            "allow read, write: if request.auth != null && request.auth.uid == resource.data.owner;",
            "// allow read, write: if true;",
            "/* allow read, write: if true; */",
            "allow read: if isOwner();",
        ] {
            let text =
                format!("{head}    match /notes/{{id}} {{\n      {allow}\n    }}\n  }}\n}}\n");
            assert!(found("firestore.rules", &text).is_empty(), "{allow}");
        }
        // A `.rules` file that is not Firebase's is not read as one.
        assert!(found("app.rules", "allow read, write: if true;\n").is_empty());
    }

    #[test]
    fn realtime_database_rules_set_to_true_are_found() {
        let text = "{\n  \"rules\": {\n    \".read\": true,\n    \".write\": \"true\"\n  }\n}\n";
        assert_eq!(
            found("database.rules.json", text),
            [(FIREBASE_OPEN.to_owned(), 3), (FIREBASE_OPEN.to_owned(), 4)]
        );
        let careful = "{\n  \"rules\": {\n    \".read\": \"auth.uid === 'the-owner'\",\n    \".write\": false\n  }\n}\n";
        assert!(found("database.rules.json", careful).is_empty());
    }

    #[test]
    fn a_supabase_table_without_row_level_security_is_found() {
        let without = "create table public.notes (\n  id uuid primary key,\n  body text\n);\n";
        assert_eq!(
            found("supabase/migrations/20260101_notes.sql", without),
            [(TABLE_WITHOUT_RLS.to_owned(), 1)]
        );
        // Turned on, in any of the ways it is written, it is not.
        for enable in [
            "alter table public.notes enable row level security;",
            "ALTER TABLE \"notes\" ENABLE ROW LEVEL SECURITY;",
            "alter table only notes force row level security;",
        ] {
            let text = format!("{without}{enable}\n");
            assert!(
                found("supabase/migrations/1_notes.sql", &text).is_empty(),
                "{enable}"
            );
        }
        // A table in another schema, a commented-out table, and SQL outside the migrations are not
        // read as the browser's.
        assert!(
            found(
                "supabase/migrations/2.sql",
                "create table private.keys (id int);\n"
            )
            .is_empty()
        );
        assert!(
            found(
                "supabase/migrations/3.sql",
                "-- create table notes (id int);\n"
            )
            .is_empty()
        );
        assert!(found("db/schema.sql", without).is_empty());
    }

    #[test]
    fn a_supabase_policy_that_lets_anybody_change_rows_is_found() {
        let table = "create table notes (id int);\nalter table notes enable row level security;\n";
        for policy in [
            "create policy \"edit\" on notes for update to anon using (true);",
            "create policy \"all\" on notes using (true) with check (true);",
            "create policy \"add\" on notes for insert to authenticated with check (true);",
        ] {
            let text = format!("{table}{policy}\n");
            assert_eq!(
                found("supabase/migrations/1.sql", &text),
                [(POLICY_ALLOWS_ALL.to_owned(), 3)],
                "{policy}"
            );
        }
        for policy in [
            "create policy \"read\" on notes for select using (true);",
            "create policy \"own\" on notes for update using (auth.uid() = user_id);",
        ] {
            let text = format!("{table}{policy}\n");
            assert!(
                found("supabase/migrations/1.sql", &text).is_empty(),
                "{policy}"
            );
        }
    }
}

#[cfg(test)]
#[path = "hosted_rules_unread_tests.rs"]
mod unread_tests;

#[cfg(test)]
#[path = "hosted_rules_signed_in_tests.rs"]
mod signed_in_tests;

#[cfg(test)]
#[path = "hosted_rules_supabase_tests.rs"]
mod supabase_tests;

#[cfg(test)]
#[path = "hosted_rules_storage_tests.rs"]
mod storage_tests;
