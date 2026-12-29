//! What is said of a Supabase project once its migrations are read: a table with no row-level security, and each policy
//! that lets in more people than it should.
//!
//! Three policies are told apart. One that lets rows be changed on no condition is a finding whatever the table. One that
//! asks only that somebody has signed in is a finding when it lets rows be changed. One that only lets rows be read is a
//! finding when the table's columns say whose rows they are or look personal, and otherwise is named as not assessed: a
//! price list is meant to be read by everybody, and no file says which tables are such lists (backlog 0888).
//!
//! Supabase keeps every file as a row of `storage.objects`, so a policy there that names only the bucket lets in everybody
//! its role does, to everybody's files in it. That is read as a condition of `true` is, for those buckets (backlog 1018).
//! A policy written `as restrictive` lets nobody in: it takes away from what the others let in.

use super::buckets::sounds_private;
use super::conditions::{self, Lets};
use super::migrations::{self, Place, Policy, Project};
use super::{
    POLICY_ALLOWS_ALL, POLICY_ANY_SIGNED_IN, POLICY_READS_ALL, TABLE_WITHOUT_RLS, base, only_data,
};
use crate::config::ConfigReport;
use crate::finding::{Confidence, Finding, Severity};

/// The most policies or buckets a not-assessed line names; the rest are counted.
const NAMED: usize = 6;
/// The most columns a finding names.
const COLUMNS: usize = 4;

/// The policies nothing is concluded about: those that let rows or files be read and say nothing of whose they are, and
/// those another policy takes something away from.
#[derive(Default)]
pub(super) struct MayBeMeant {
    anybody: Vec<String>,
    signed_in: Vec<String>,
    files_anybody: Vec<String>,
    files_signed_in: Vec<String>,
    narrowed: Vec<(&'static str, String)>,
}

impl MayBeMeant {
    pub(super) fn say(self, report: &mut ConfigReport) {
        for (id, named, who) in [
            (POLICY_READS_ALL, self.anybody, "anybody, signed in or not,"),
            (
                POLICY_ANY_SIGNED_IN,
                self.signed_in,
                "anybody who has signed in",
            ),
        ] {
            if !named.is_empty() {
                report.not_assessed.push((
                    id.to_owned(),
                    format!(
                        "whether {who} should be able to read every row is not known for {}. No column `sv` saw in \
                         the migrations says whose rows they are, so this may be a list meant for everybody. Check \
                         that it is.",
                        listed(&named)
                    ),
                ));
            }
        }
        for (id, named, who) in [
            (
                POLICY_READS_ALL,
                self.files_anybody,
                "anybody, signed in or not,",
            ),
            (
                POLICY_ANY_SIGNED_IN,
                self.files_signed_in,
                "anybody who has signed in",
            ),
        ] {
            if !named.is_empty() {
                report.not_assessed.push((
                    id.to_owned(),
                    format!(
                        "whether {who} should be able to read and list every file in a storage bucket is not known for \
                         {}. The policy names only the bucket, and no file `sv` read says what the bucket holds. Check \
                         that it holds nothing of anybody's own.",
                        listed(&named)
                    ),
                ));
            }
        }
        for id in [POLICY_ALLOWS_ALL, POLICY_ANY_SIGNED_IN, POLICY_READS_ALL] {
            let named: Vec<String> = self
                .narrowed
                .iter()
                .filter(|(of, _)| *of == id)
                .map(|(_, named)| named.clone())
                .collect();
            if !named.is_empty() {
                report.not_assessed.push((
                    id.to_owned(),
                    format!(
                        "whom {} lets in was not worked out: another policy on the same table is written `as \
                         restrictive`, which takes away from what the others let in, and what is left was not read.",
                        listed(&named)
                    ),
                ));
            }
        }
    }
}

/// `a`, `b`, and 3 more.
pub(super) fn listed(names: &[String]) -> String {
    let mut shown: Vec<String> = names.iter().take(NAMED).cloned().collect();
    if names.len() > NAMED {
        shown.push(format!("{} more", names.len() - NAMED));
    }
    match shown.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [most @ .., last] => format!("{}, and {last}", most.join(", ")),
    }
}

pub(super) fn tables(project: &Project, report: &mut ConfigReport) {
    for (name, table) in &project.tables {
        if !project.protected.contains(name) {
            report.findings.push(table_without_rls(
                &table.created,
                name,
                project.switched_off.get(name),
            ));
        }
    }
}

/// What is said of each policy. `public_elsewhere` names the buckets made public outside the migrations.
pub(super) fn policies(
    project: &Project,
    public_elsewhere: &[String],
    report: &mut ConfigReport,
    meant: &mut MayBeMeant,
) {
    for policy in &project.policies {
        let Some(judged) = judged(project, policy, public_elsewhere) else {
            continue;
        };
        if narrowed(project, policy) {
            meant.narrowed.push((judged.rule(), named(policy)));
            continue;
        }
        match judged {
            Judged::Found(finding) => report.findings.push(*finding),
            Judged::MayBeMeant(who, files) => {
                let list = match (files, who) {
                    (false, Lets::Anybody) => &mut meant.anybody,
                    (false, _) => &mut meant.signed_in,
                    (true, Lets::Anybody) => &mut meant.files_anybody,
                    (true, _) => &mut meant.files_signed_in,
                };
                list.push(named(policy));
            }
        }
    }
}

/// What there is to say of a policy.
enum Judged {
    Found(Box<Finding>),
    /// It lets rows be read, or files where the second is true, and nothing says whose they are.
    MayBeMeant(Lets, bool),
}

impl Judged {
    /// The check it is said under.
    fn rule(&self) -> &'static str {
        match self {
            Self::Found(f) if f.rule_id == POLICY_ALLOWS_ALL => POLICY_ALLOWS_ALL,
            Self::Found(f) if f.rule_id == POLICY_READS_ALL => POLICY_READS_ALL,
            Self::MayBeMeant(Lets::Anybody, _) => POLICY_READS_ALL,
            Self::Found(_) | Self::MayBeMeant(..) => POLICY_ANY_SIGNED_IN,
        }
    }
}

const STORAGE: &str = "storage.objects";

/// Whether a policy written `as restrictive` takes something away from what this one lets in, for everybody and
/// everything this one covers. One that says only that some other bucket is closed takes nothing away.
fn narrowed(project: &Project, policy: &Policy) -> bool {
    let table = |p: &Policy| migrations::bare(&p.table);
    let buckets = policy
        .using
        .as_deref()
        .map_or_else(Vec::new, conditions::buckets);
    project.policies.iter().any(|other| {
        other.restrictive
            && table(other) == table(policy)
            && (other.command == "all" || other.command == policy.command)
            && (other.roles.iter().any(|r| r == "public")
                || policy.roles.iter().all(|r| other.roles.contains(r)))
            && [&other.using, &other.with_check]
                .into_iter()
                .flatten()
                .any(|c| {
                    if buckets.is_empty() {
                        conditions::policy(c) != Lets::Anybody
                    } else {
                        buckets
                            .iter()
                            .any(|b| conditions::storage_policy(c, b) != Lets::Anybody)
                    }
                })
    })
}

/// Whom a policy's roles are: everybody who asks, or those signed in. `None` for a role neither the browser nor a
/// signed-in person has. `service_role` is the server's own, which row-level security never holds back.
fn audience(roles: &[String]) -> Option<Lets> {
    let has = |name: &str| roles.iter().any(|r| r == name);
    if has("public") || has("anon") {
        Some(Lets::Anybody)
    } else if has("authenticated") {
        Some(Lets::SignedIn)
    } else {
        None
    }
}

fn judged(project: &Project, policy: &Policy, public_elsewhere: &[String]) -> Option<Judged> {
    if policy.restrictive || policy.roles.iter().all(|r| r == "service_role") {
        return None;
    }
    let found = |f: Finding| Some(Judged::Found(Box::new(f)));
    let lets = |clause: &Option<String>| clause.as_deref().map(conditions::policy);
    let using = lets(&policy.using);
    let changes = policy.command != "select";
    if changes && (using == Some(Lets::Anybody) || lets(&policy.with_check) == Some(Lets::Anybody))
    {
        return found(policy_allows_all(policy, &[]));
    }
    // A policy for adding rows alone lets nobody reach a row that is there.
    if policy.command == "insert" {
        return None;
    }
    if policy.table.eq_ignore_ascii_case(STORAGE) && using == Some(Lets::Fewer) {
        return files(project, policy, public_elsewhere);
    }
    let who = using?.min(audience(&policy.roles)?);
    if who == Lets::Fewer {
        return None;
    }
    if changes {
        return found(any_signed_in(policy, None, &[]));
    }
    let Some(why) = whose(project, policy) else {
        return Some(Judged::MayBeMeant(who, false));
    };
    found(match who {
        Lets::Anybody => reads_all(policy, &why, &[]),
        _ => any_signed_in(policy, Some(&why), &[]),
    })
}

/// A policy on the stored files whose condition asks for something: what it says when all it asks is which bucket the file
/// is in, or that and a sign-in.
fn files(project: &Project, policy: &Policy, public_elsewhere: &[String]) -> Option<Judged> {
    let found = |f: Finding| Some(Judged::Found(Box::new(f)));
    let using = policy.using.as_deref()?;
    let each: Vec<(String, Lets)> = conditions::buckets(using)
        .into_iter()
        .map(|b| {
            let asks = conditions::storage_policy(using, &b);
            (b, asks)
        })
        .collect();
    // One policy may be careful with one bucket and not with another: what is said is said of those it is least careful
    // with.
    let asks = each.iter().map(|(_, asks)| *asks).max()?;
    let who = asks.min(audience(&policy.roles)?);
    if who == Lets::Fewer {
        return None;
    }
    let buckets: Vec<String> = each
        .into_iter()
        .filter(|(_, of)| *of == asks)
        .map(|(b, _)| b)
        .collect();
    if policy.command != "select" {
        return found(if asks == Lets::Anybody {
            policy_allows_all(policy, &buckets)
        } else {
            any_signed_in(policy, None, &buckets)
        });
    }
    // The files of a public bucket open for anybody whatever the policies say, and that is said of the bucket itself.
    let closed: Vec<&String> = buckets
        .iter()
        .filter(|b| !public_elsewhere.contains(b) && !project.buckets.iter().any(|p| p.name == **b))
        .collect();
    if closed.is_empty() {
        return None;
    }
    let why = if let Some(b) = closed.iter().find(|b| sounds_private(b)) {
        Whose {
            says: format!("By its name, `{b}` holds files that are not for everybody."),
            confidence: Confidence::Medium,
        }
    } else if let Some(b) = closed
        .iter()
        .find(|b| project.private_buckets.contains(**b))
    {
        Whose {
            says: format!(
                "The migrations make `{b}` a private bucket, so its files are meant to be kept from somebody. If \
                 everybody this lets in is meant to read them all, mark this as a false alarm in `sv review` and say so."
            ),
            confidence: Confidence::Low,
        }
    } else {
        return Some(Judged::MayBeMeant(who, true));
    };
    found(match who {
        Lets::Anybody => reads_all(policy, &why, &buckets),
        _ => any_signed_in(policy, Some(&why), &buckets),
    })
}

/// What a policy covers, for a sentence: every row of the table, or every file of the buckets it names.
fn all_of(buckets: &[String], what: &str) -> String {
    if buckets.is_empty() {
        return format!("{what} row of the table");
    }
    format!("{what} file in {}", named_buckets(buckets))
}

/// "the storage bucket `a`", or "the storage buckets `a` and `b`".
fn named_buckets(buckets: &[String]) -> String {
    let names: Vec<String> = buckets.iter().map(|b| format!("`{b}`")).collect();
    format!(
        "the storage bucket{} {}",
        if names.len() == 1 { "" } else { "s" },
        listed(&names)
    )
}

/// What shows that a table's rows are somebody's, and how surely.
struct Whose {
    says: String,
    confidence: Confidence,
}

/// Whether a column's name is a place's and not surely a person's: a shipping zone and a shop have a postal code too.
/// The list `looks_personal` keeps is for a question a person answers, where one too many does no harm.
fn names_a_place(name: &str) -> bool {
    matches!(
        name.replace('_', "").as_str(),
        "city"
            | "postcode"
            | "postalcode"
            | "zip"
            | "zipcode"
            | "latitude"
            | "longitude"
            | "lat"
            | "lng"
            | "location"
            | "geolocation"
    )
}

fn whose(project: &Project, policy: &Policy) -> Option<Whose> {
    if policy.table.eq_ignore_ascii_case(STORAGE) {
        return Some(Whose {
            says: "That table lists every file in every storage bucket.".to_owned(),
            confidence: Confidence::Medium,
        });
    }
    let columns = project.columns(&policy.table);
    let quoted = |names: Vec<&str>| {
        let names: Vec<String> = names
            .iter()
            .take(COLUMNS)
            .map(|n| format!("`{n}`"))
            .collect();
        listed(&names)
    };
    let personal: Vec<&str> = columns
        .iter()
        .map(|c| c.name.as_str())
        .filter(|n| crate::personal_fields::looks_personal(n) && !names_a_place(n))
        .collect();
    if !personal.is_empty() {
        return Some(Whose {
            says: format!(
                "The table has {}, which by name {} about people.",
                quoted(personal.clone()),
                if personal.len() == 1 { "is" } else { "are" }
            ),
            confidence: Confidence::Medium,
        });
    }
    let owner = columns.iter().find(|c| c.of_a_person)?;
    Some(Whose {
        says: format!(
            "The table's `{}` says whose each row is, so its rows belong to people. If everybody is meant to read them, \
             as with posts on a public page, mark this as a false alarm in `sv review` and say so.",
            owner.name
        ),
        confidence: Confidence::Low,
    })
}

/// A policy as a title names it: its name and its table, as `create policy "name" on table` writes them.
fn named(policy: &Policy) -> String {
    match &policy.name {
        Some(name) => format!("`{name}` on `{}`", policy.table),
        None => "one with no name `sv` could read".to_owned(),
    }
}

#[track_caller]
fn table_without_rls(created: &Place, table: &str, switched_off: Option<&Place>) -> Finding {
    let why = match switched_off {
        Some(at) => format!(
            "`{}` line {} switches row-level security off for it, and no later migration switches it back on",
            at.file, at.line
        ),
        None => format!(
            "no migration turns row-level security on for it (`alter table {table} enable row level security`)"
        ),
    };
    let mut f = base(
        TABLE_WITHOUT_RLS,
        &crate::finding::naming(
            "A Supabase table has no row-level security",
            &format!("`{table}`"),
        ),
        &created.file,
        created.line,
        format!(
            "`{}` creates the table `{table}`, and {why}. Without it, the key every visitor's browser holds can read \
             and change every row.",
            created.file
        ),
    );
    f.impact = "Supabase gives the browser a public key, and row-level security is what stops that \
                key reaching other people's rows. A table without it is open to anybody who opens the \
                app."
        .into();
    f.fix = "Add a migration that enables row-level security on the table, then write a policy for \
             each thing the app does with it, such as letting people see and change only rows whose \
             `user_id` is `auth.uid()`."
        .into();
    f
}

#[track_caller]
fn policy_allows_all(policy: &Policy, buckets: &[String]) -> Finding {
    let who = match audience(&policy.roles) {
        Some(Lets::Anybody) => "anybody, signed in or not,",
        Some(_) => "anybody signed in",
        None => "everybody in the role it names",
    };
    let mut f = base(
        POLICY_ALLOWS_ALL,
        &crate::finding::naming("A Supabase policy lets anybody change rows", &named(policy)),
        &policy.at.file,
        policy.at.line,
        format!(
            "`{}` has a policy for `{}` whose condition {}, so {who} can {} {}, not only their own.",
            policy.at.file,
            policy.command,
            condition_is(buckets),
            match policy.command.as_str() {
                "insert" => "add",
                "update" => "change",
                "delete" => "delete",
                _ if buckets.is_empty() => "add, change, or delete",
                _ => "read, change, or delete",
            },
            all_of(buckets, "any")
        ),
    );
    f.impact =
        "Row-level security is switched on, and this policy switches it back off for changing \
                the data: one person can change or delete another's records."
            .into();
    if !buckets.is_empty() {
        f.impact = "Everybody the policy is for can reach everybody's files: one person can delete another's, or put \
                    something else in its place."
            .into();
    }
    f.fix = own(buckets).into();
    f
}

/// What a policy that asks nothing of who somebody is asks instead, for a sentence.
fn condition_is(buckets: &[String]) -> &'static str {
    if buckets.is_empty() {
        "is `true`"
    } else {
        "names only the bucket"
    }
}

fn own(buckets: &[String]) -> &'static str {
    if buckets.is_empty() {
        OWN_ROWS
    } else {
        OWN_FILES
    }
}

/// How to write a policy that ties a file to a person.
const OWN_FILES: &str = "Keep each person's files in a folder named by their id, and give the policy a condition that asks \
     for it, such as `using (bucket_id = 'photos' and (storage.foldername(name))[1] = auth.uid()::text)`, with the same \
     after `with check` where files are added or changed. A migration that has run is not run again, so write this in a \
     new one that drops the policy and makes it anew.";

/// How to write a policy that ties a row to a person.
const OWN_ROWS: &str = "Give the policy a condition that ties the row to the person, such as \
     `using (auth.uid() = user_id) with check (auth.uid() = user_id)`. A migration that has run is not run again, so \
     write this in a new one that drops the policy and makes it anew.";

/// A policy that lets in anybody with an account. `why` says why reading alone matters, and is `None` for one that lets
/// rows be changed.
#[track_caller]
fn any_signed_in(policy: &Policy, why: Option<&Whose>, buckets: &[String]) -> Finding {
    let what = match policy.command.as_str() {
        "select" => "read",
        "update" => "change",
        "delete" => "delete",
        _ => "read, change, or delete",
    };
    let mut f = only_data(base(
        POLICY_ANY_SIGNED_IN,
        &crate::finding::naming(
            "A Supabase policy lets anybody who has signed in reach every row",
            &named(policy),
        ),
        &policy.at.file,
        policy.at.line,
        format!(
            "`{}` has a policy for `{}` that asks only that somebody has signed in, so any of them can {what} {}, not \
             only their own. Signing in shows who somebody is, not what they may reach.{}",
            policy.at.file,
            policy.command,
            all_of(buckets, "every"),
            why.map_or(String::new(), |w| format!(" {}", w.says))
        ),
    ));
    if let Some(why) = why {
        f.severity = Severity::Medium;
        f.confidence = why.confidence;
    }
    f.impact = format!(
        "Where anybody can make an account, this lets in anybody who does: they can {what} other people's {}.",
        if buckets.is_empty() {
            "records"
        } else {
            "files"
        }
    );
    f.fix = own(buckets).into();
    f
}

#[track_caller]
fn reads_all(policy: &Policy, why: &Whose, buckets: &[String]) -> Finding {
    let mut f = only_data(base(
        POLICY_READS_ALL,
        &crate::finding::naming(
            "A Supabase policy lets anybody read every row",
            &named(policy),
        ),
        &policy.at.file,
        policy.at.line,
        format!(
            "`{}` has a policy for reading whose condition {}, so anybody, signed in or not, can read {}{}. {}",
            policy.at.file,
            condition_is(buckets),
            all_of(buckets, "every"),
            if buckets.is_empty() {
                ", and every column"
            } else {
                ", and list them"
            },
            why.says
        ),
    ));
    f.severity = Severity::Medium;
    f.confidence = why.confidence;
    f.impact = "Supabase's public key is in the page every visitor loads, and with it anybody can ask for the whole \
                table, whatever the app's own pages show."
        .into();
    f.fix = "Let people read only their own rows, with a condition such as `using (auth.uid() = user_id)`. Where part of \
             each row is meant for everybody, such as a name and a picture, keep that part in a table or a view of its \
             own. Write this in a new migration that drops the policy and makes it anew."
        .into();
    if !buckets.is_empty() {
        f.impact = "Supabase's public key is in the page every visitor loads, and with it anybody can ask for the list \
                    of files and then for each of them, though the bucket itself is not public."
            .into();
        f.fix = OWN_FILES.into();
    }
    f
}
