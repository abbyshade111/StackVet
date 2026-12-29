//! Backlog 0933: two things one rule reports in one file are two findings with two fingerprints, so one `sv review`
//! verdict sets aside one of them and not the other.
//!
//! A finding that is not on a line of code is named by its rule, its file, and its title (`review::fingerprint`).
//! Until 26 December 2026 twelve rules gave every finding the same title, so every finding of one of them in one
//! file had one fingerprint: a verdict on one table with no row-level security set aside every table in that
//! migration, and any added to it later. Backlog 0824 found the first such rule; this is the test that would have
//! caught all thirteen. Each rule's title now names what the finding is about (ADR-168).

use std::collections::BTreeSet;
use std::path::Path;

use sv_check::config::ConfigReport;
use sv_check::finding::Finding;
use sv_check::test_support::scratch;
use sv_scan::files::Listing;

/// An app with two things for each rule to find, in one file each.
const FILES: &[(&str, &str)] = &[
    (
        "mcp_config.json",
        "{\"mcpServers\": {\n  \"one\": {\"serverUrl\": \"http://mcp.example.org/mcp\"},\n  \
         \"two\": {\"serverUrl\": \"http://tools.example.com/mcp\"},\n  \
         \"gh\": {\"command\": \"npx\", \"args\": [\"-y\", \"@modelcontextprotocol/server-github\"]},\n  \
         \"files\": {\"command\": \"npx\", \"args\": [\"-y\", \"@modelcontextprotocol/server-filesystem\"]}\n}}\n",
    ),
    (
        "Dockerfile",
        "FROM node:22\nENV NODE_TLS_REJECT_UNAUTHORIZED=0\nENV PYTHONHTTPSVERIFY=0\nCMD [\"node\", \"server.js\"]\n",
    ),
    (
        "package.json",
        "{\"name\": \"x\", \"dependencies\": {\n  \"angular\": \"^1.8.3\",\n  \"vue\": \"^2.7.16\"\n}}\n",
    ),
    (
        "requirements.txt",
        "django-sesame==3.2.2\ndjango-magiclink==1.3.0\n",
    ),
    (
        "firestore.rules",
        "service cloud.firestore {\n  match /databases/{database}/documents {\n    match /notes/{note} {\n      \
         allow read, write: if true;\n    }\n    match /people/{person} {\n      allow read, write: if true;\n    \
         }\n  }\n}\n",
    ),
    (
        "database.rules.json",
        "{\n  \"rules\": {\n    \"notes\": {\n      \".read\": true\n    },\n    \"people\": {\n      \
         \".read\": true\n    }\n  }\n}\n",
    ),
    (
        "supabase/migrations/1.sql",
        "create table notes (id int);\ncreate table people (id int);\n",
    ),
    (
        "supabase/migrations/2.sql",
        "create table visits (id int);\nalter table visits enable row level security;\n\
         create policy \"anyone adds\" on visits for insert with check (true);\n\
         create policy \"anyone changes\" on visits for update using (true);\n",
    ),
    (
        "signed-in/firestore.rules",
        "service cloud.firestore {\n  match /databases/{database}/documents {\n    match /notes/{note} {\n      \
         allow read, write: if request.auth != null;\n    }\n    match /people/{person} {\n      \
         allow read, write: if request.auth != null;\n    }\n  }\n}\n",
    ),
    (
        "signed-in/database.rules.json",
        "{\n  \"rules\": {\n    \"notes\": {\n      \".read\": \"auth != null\"\n    },\n    \"people\": {\n      \
         \".read\": \"auth != null\"\n    }\n  }\n}\n",
    ),
    (
        "supabase/migrations/3.sql",
        "create table members (id int, email text);\nalter table members enable row level security;\n\
         create policy \"all read\" on members for select using (true);\n\
         create policy \"all read too\" on members for select using (true);\n\
         create policy \"some read\" on members for select to authenticated using (true);\n\
         create policy \"some change\" on members for update using (auth.uid() is not null);\n\
         insert into storage.buckets (id, name, public) values ('invoices', 'invoices', true),\n  \
         ('contracts', 'contracts', true);\n",
    ),
    (
        ".env.example",
        "NEXT_PUBLIC_STRIPE_SECRET_KEY=\nNEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY=\n",
    ),
    (
        "docker-compose.yml",
        "services:\n  turn:\n    image: coturn/coturn:4.6\n    command: --listening-port=3478\n  \
         turn-two:\n    image: coturn/coturn:4.6\n    command: --listening-port=3479\n",
    ),
];

/// The rules, each with the file its two findings are in.
const RULES: &[(&str, &str)] = &[
    ("config.mcp-transport-unencrypted", "mcp_config.json"),
    ("config.mcp-server-unpinned", "mcp_config.json"),
    ("config.certificate-checks-off", "Dockerfile"),
    ("config.client-tech-unsupported", "package.json"),
    ("config.email-sign-in-package", "requirements.txt"),
    ("config.firebase-rules-open", "firestore.rules"),
    ("config.firebase-rules-open", "database.rules.json"),
    (
        "config.supabase-table-without-rls",
        "supabase/migrations/1.sql",
    ),
    (
        "config.supabase-policy-allows-all",
        "supabase/migrations/2.sql",
    ),
    (
        "config.firebase-rules-any-signed-in",
        "signed-in/firestore.rules",
    ),
    (
        "config.firebase-rules-any-signed-in",
        "signed-in/database.rules.json",
    ),
    (
        "config.supabase-policy-any-signed-in",
        "supabase/migrations/3.sql",
    ),
    (
        "config.supabase-policy-reads-all",
        "supabase/migrations/3.sql",
    ),
    ("config.supabase-bucket-public", "supabase/migrations/3.sql"),
    ("config.secret-under-public-name", ".env.example"),
    (
        "config.turn-relay-reaches-reserved-addresses",
        "docker-compose.yml",
    ),
    ("config.turn-relay-unlimited", "docker-compose.yml"),
    ("config.session-timeout-differs-from-policy", "settings.py"),
];

/// Writes the app into `dir`, each file as written or, with `moved`, a blank line lower.
fn write(dir: &Path, moved: bool) {
    for (name, text) in FILES {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().expect("a folder")).unwrap();
        let text = if moved {
            format!("\n{text}")
        } else {
            (*text).to_owned()
        };
        std::fs::write(path, text).unwrap();
    }
}

/// Every finding the twelve rules' checks give for the app in `dir`.
fn findings(dir: &Path, moved: bool) -> Vec<Finding> {
    let listing = Listing::of(dir);
    let sbom = sv_check::sbom::build_in(&listing);
    let mut report = ConfigReport::default();
    sv_check::launch::check(&listing, &mut report);
    sv_check::cert_checks::check(&listing, &mut report);
    sv_check::client_tech::check(&listing, &sbom, &mut report);
    sv_check::email_sign_in::check(&listing, &sbom, &mut report);
    sv_check::hosted_rules::check(&listing, &mut report);
    sv_check::public_keys::check(&listing, &mut report);
    sv_check::turn_relay::check(&listing, &mut report);
    let line = usize::from(moved);
    let setting = |name: &str, at: usize| sv_check::session_settings::Setting {
        file: "settings.py".to_owned(),
        line: at + line,
        name: name.to_owned(),
        seconds: 1_209_600,
    };
    report
        .findings
        .extend(sv_check::session_settings::longer_than_policy(
            &[
                setting("SESSION_COOKIE_AGE", 3),
                setting("PERMANENT_SESSION_LIFETIME", 9),
            ],
            30,
        ));
    report.findings
}

/// The fingerprints of one rule's findings in one file, in the order found.
fn prints(dir: &Path, all: &[Finding], rule: &str, file: &str) -> Vec<String> {
    all.iter()
        .filter(|f| f.rule_id == rule && f.location.file == file)
        .map(|f| sv_check::review::fingerprint(dir, f))
        .collect()
}

#[test]
fn two_things_one_rule_finds_in_one_file_have_a_title_and_a_fingerprint_each() {
    let dir = scratch("one-each");
    write(&dir, false);
    let all = findings(&dir, false);
    // Every rule is looked at before any is called a failure, so one run names all that share a fingerprint.
    let mut shared = Vec::new();
    for (rule, file) in RULES {
        let here: Vec<&Finding> = all
            .iter()
            .filter(|f| f.rule_id == *rule && f.location.file == *file)
            .collect();
        // The setup first: a rule that found one thing, or none, would pass the comparison below without a word.
        assert_eq!(
            here.len(),
            2,
            "{rule} in {file} should find the two things written there: {:#?}",
            all.iter()
                .filter(|f| f.rule_id == *rule)
                .map(|f| (&f.location.file, &f.title))
                .collect::<Vec<_>>()
        );
        let prints = prints(&dir, &all, rule, file);
        if here[0].title == here[1].title || prints[0] == prints[1] {
            shared.push(format!(
                "{rule} in {file}: {:?} and {:?}",
                here[0].title, here[1].title
            ));
        }
    }
    assert!(
        shared.is_empty(),
        "one verdict would set both aside:\n{}",
        shared.join("\n")
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_finding_keeps_its_fingerprint_when_its_line_moves() {
    let dir = scratch("one-each-moved");
    write(&dir, false);
    let before = findings(&dir, false);
    let was: Vec<Vec<String>> = RULES
        .iter()
        .map(|(rule, file)| prints(&dir, &before, rule, file))
        .collect();
    write(&dir, true);
    let after = findings(&dir, true);
    // The setup first: every file's findings did move a line down.
    let lines = |all: &[Finding]| -> BTreeSet<(String, String, usize)> {
        all.iter()
            .map(|f| (f.rule_id.clone(), f.title.clone(), f.location.line))
            .collect()
    };
    let (old, new) = (lines(&before), lines(&after));
    assert_eq!(old.len(), new.len());
    assert!(
        old.iter().all(|(rule, title, line)| new.contains(&(
            rule.clone(),
            title.clone(),
            line + 1
        ))),
        "every finding should be one line lower:\n{old:#?}\n{new:#?}"
    );
    for ((rule, file), was) in RULES.iter().zip(was) {
        assert_eq!(prints(&dir, &after, rule, file), was, "{rule} in {file}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn nothing_a_finding_says_shows_a_name_and_password_written_in_an_address() {
    // Built from pieces: nothing here is a key, and nothing that looks like one is written whole.
    let word = ["hunter", "2"].concat();
    let dir = scratch("one-each-sign-in");
    std::fs::write(
        dir.join("mcp_config.json"),
        format!(
            "{{\"mcpServers\": {{\n  \"one\": {{\"serverUrl\": \"http://ann:{word}@mcp.example.org/mcp?key={word}\"}},\n  \
             \"two\": {{\"command\": \"uvx\", \"args\": [\"git+https://ann:{word}@git.example.org/tools/server\"]}}\n}}}}\n"
        ),
    )
    .unwrap();
    let mut report = ConfigReport::default();
    sv_check::launch::check(&Listing::of(&dir), &mut report);
    let titles: Vec<&str> = report.findings.iter().map(|f| f.title.as_str()).collect();
    // The setup first: both were found.
    assert_eq!(titles.len(), 2, "{:#?}", report.findings);
    assert!(
        titles
            .iter()
            .any(|t| t.ends_with(": `http://mcp.example.org`")),
        "{titles:#?}"
    );
    assert!(
        titles
            .iter()
            .any(|t| t.ends_with(": `git+https://git.example.org/tools/server`")),
        "{titles:#?}"
    );
    // Everything the report holds: each finding's title, description, harm, and fix.
    let said = format!("{report:?}");
    assert!(!said.contains(&word), "{said}");
    std::fs::remove_dir_all(&dir).ok();

    // And the credit, which names each package started at an exact version.
    let dir = scratch("one-each-sign-in-credit");
    std::fs::write(
        dir.join("mcp_config.json"),
        format!(
            "{{\"mcpServers\": {{\"three\": {{\"command\": \"npx\", \"args\": \
             [\"-y\", \"https://ann:{word}@git.example.org/tools/server@1.2.3\"]}}}}}}\n"
        ),
    )
    .unwrap();
    let mut report = ConfigReport::default();
    sv_check::launch::check(&Listing::of(&dir), &mut report);
    let said = format!("{report:?}");
    // The setup first: the package was read and credited by name.
    assert!(
        report.findings.is_empty() && said.contains("git.example.org/tools/server@1.2.3"),
        "{said}"
    );
    assert!(!said.contains(&word), "{said}");
    std::fs::remove_dir_all(&dir).ok();
}
