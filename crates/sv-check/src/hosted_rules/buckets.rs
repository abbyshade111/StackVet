//! Supabase's storage buckets that are public: a file in one opens for anybody who has its address, whatever the
//! policies say.
//!
//! A bucket of pictures for a public page is meant to be one, and only its name says what it holds. So one whose name
//! sounds private is a finding, and any other is named as not assessed.

use super::migrations::{Bucket, Place};
use super::{PUBLIC_BUCKET, base, only_data, without_c_comments};
use crate::config::ConfigReport;
use crate::finding::{Confidence, Finding, Severity};
use regex::Regex;
use std::sync::LazyLock;
use sv_scan::files::Listing;
use sv_scan::text::line_of;

/// Words in a bucket's name that say its files are not for everybody. Short on purpose: a name that says nothing is
/// asked about, not reported.
const PRIVATE: &[&str] = &[
    "private",
    "document",
    "invoice",
    "receipt",
    "contract",
    "passport",
    "identity",
    "kyc",
    "medical",
    "health",
    "patient",
    "prescription",
    "statement",
    "payslip",
    "tax",
    "resume",
    "cv",
    "attachment",
    "backup",
    "export",
];

pub(super) fn sounds_private(name: &str) -> bool {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| {
            PRIVATE.contains(&word) || word.strip_suffix('s').is_some_and(|w| PRIVATE.contains(&w))
        })
}

/// The public buckets a project's `supabase/config.toml` declares: `[storage.buckets.photos]` with `public = true`.
pub(super) fn in_config(file: &str, text: &str) -> Vec<Bucket> {
    static TABLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"^\s*\[\s*storage\s*\.\s*buckets\s*\.\s*"?([^"\]]+?)"?\s*\]"#)
            .expect("a fixed pattern")
    });
    static PUBLIC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*public\s*=\s*true\b").expect("a fixed pattern"));
    let mut bucket: Option<String> = None;
    let mut found = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if let Some(c) = TABLE.captures(line) {
            bucket = Some(c[1].to_owned());
        } else if line.trim_start().starts_with('[') {
            bucket = None;
        } else if let (Some(name), true) = (&bucket, PUBLIC.is_match(line)) {
            found.push(Bucket {
                name: name.clone(),
                at: Place {
                    file: file.to_owned(),
                    line: n + 1,
                },
            });
        }
    }
    found
}

/// The public buckets the app's own code makes: `createBucket('photos', { public: true })`.
pub(super) fn in_code(listing: &Listing) -> Vec<Bucket> {
    static MADE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"\.\s*(?:createBucket|updateBucket)\s*\(\s*['"`]([^'"`$]+)['"`]\s*,\s*\{[^}]*?\bpublic\s*:\s*true\b"#,
        )
        .expect("a fixed pattern")
    });
    let mut found = Vec::new();
    for entry in listing.app_files() {
        if !matches!(entry.language, Some("javascript" | "typescript"))
            || listing.is_test_code(&entry.relative)
        {
            continue;
        }
        let Ok(text) = entry.read_text() else {
            continue;
        };
        if !text.contains("Bucket") {
            continue;
        }
        let code = without_c_comments(&text);
        found.extend(MADE.captures_iter(&code).map(|c| Bucket {
            name: c[1].to_owned(),
            at: Place {
                file: entry.relative.clone(),
                line: line_of(&code, c.get(0).map_or(0, |m| m.start())),
            },
        }));
    }
    found
}

/// Reports each bucket once, however many files make it public.
pub(super) fn judge(mut buckets: Vec<Bucket>, report: &mut ConfigReport) {
    let mut seen = std::collections::BTreeSet::new();
    buckets.retain(|b| seen.insert(b.name.clone()));
    let (private, unknown): (Vec<_>, Vec<_>) =
        buckets.into_iter().partition(|b| sounds_private(&b.name));
    report.findings.extend(private.iter().map(public_bucket));
    if !unknown.is_empty() {
        let named: Vec<String> = unknown.iter().map(|b| format!("`{}`", b.name)).collect();
        report.not_assessed.push((
            PUBLIC_BUCKET.to_owned(),
            format!(
                "whether the files in a public Supabase storage bucket are meant for everybody is not known for {}. \
                 Anybody who has a file's address can open it, signed in or not. Check that nothing private is kept \
                 there.",
                super::supabase::listed(&named)
            ),
        ));
    }
}

#[track_caller]
fn public_bucket(bucket: &Bucket) -> Finding {
    let mut f = only_data(base(
        PUBLIC_BUCKET,
        &crate::finding::naming(
            "A Supabase storage bucket that sounds private is public",
            &format!("`{}`", bucket.name),
        ),
        &bucket.at.file,
        bucket.at.line,
        format!(
            "`{}` makes the storage bucket `{}` public. Anybody who has the address of a file in it can open the file, \
             signed in or not, and no policy is asked. By its name, the bucket holds files that are not for everybody.",
            bucket.at.file, bucket.name
        ),
    ));
    f.severity = Severity::Medium;
    f.confidence = Confidence::Medium;
    f.cwe = vec!["CWE-552".into()];
    f.impact = "An address that is shared, guessed, or left in a browser's history opens the file for whoever has it, \
                and goes on doing so."
        .into();
    f.fix = "Make the bucket private (`public` set to `false`), give it policies that let people reach only their own \
             files, and have the app ask for a signed address, which stops working after a time \
             (`createSignedUrl`), each time it shows one."
        .into();
    f
}
