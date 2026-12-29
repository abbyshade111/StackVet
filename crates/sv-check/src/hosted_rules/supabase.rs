//! What is said of a Supabase project once its migrations are read: a table with no row-level security, and each policy
//! that lets in more people than it should.
//!
//! Three policies are told apart. One that lets rows be changed on no condition is a finding whatever the table. One that
//! asks only that somebody has signed in is a finding when it lets rows be changed. One that only lets rows be read is a
//! finding when the table's columns say whose rows they are or look personal, and otherwise is named as not assessed: a
//! price list is meant to be read by everybody, and no file says which tables are such lists (backlog 0888).

use super::conditions::{self, Lets};
use super::migrations::{Place, Policy, Project};
use super::{
    POLICY_ALLOWS_ALL, POLICY_ANY_SIGNED_IN, POLICY_READS_ALL, TABLE_WITHOUT_RLS, base, only_data,
};
use crate::config::ConfigReport;
use crate::finding::{Confidence, Finding, Severity};

/// The most policies or buckets a not-assessed line names; the rest are counted.
const NAMED: usize = 6;
/// The most columns a finding names.
const COLUMNS: usize = 4;

/// The policies that let rows be read, whose tables say nothing of whose rows they are.
#[derive(Default)]
pub(super) struct MayBeMeant {
    anybody: Vec<String>,
    signed_in: Vec<String>,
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

pub(super) fn policies(project: &Project, report: &mut ConfigReport, meant: &mut MayBeMeant) {
    for policy in &project.policies {
        if let Some(finding) = judged(project, policy, meant) {
            report.findings.push(finding);
        }
    }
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

fn judged(project: &Project, policy: &Policy, meant: &mut MayBeMeant) -> Option<Finding> {
    if policy.roles.iter().all(|r| r == "service_role") {
        return None;
    }
    let lets = |clause: &Option<String>| clause.as_deref().map(conditions::policy);
    let using = lets(&policy.using);
    let changes = policy.command != "select";
    if changes && (using == Some(Lets::Anybody) || lets(&policy.with_check) == Some(Lets::Anybody))
    {
        return Some(policy_allows_all(policy));
    }
    // A policy for adding rows alone lets nobody reach a row that is there.
    if policy.command == "insert" {
        return None;
    }
    let who = using?.min(audience(&policy.roles)?);
    if who == Lets::Fewer {
        return None;
    }
    if changes {
        return Some(any_signed_in(policy, None));
    }
    let Some(why) = whose(project, policy) else {
        let named = named(policy);
        match who {
            Lets::Anybody => meant.anybody.push(named),
            _ => meant.signed_in.push(named),
        }
        return None;
    };
    Some(match who {
        Lets::Anybody => reads_all(policy, &why),
        _ => any_signed_in(policy, Some(&why)),
    })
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
    if policy.table.eq_ignore_ascii_case("storage.objects") {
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
fn policy_allows_all(policy: &Policy) -> Finding {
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
            "`{}` has a policy for `{}` whose condition is `true`, so {who} can {} any row of the table, not only \
             their own.",
            policy.at.file,
            policy.command,
            match policy.command.as_str() {
                "insert" => "add",
                "update" => "change",
                "delete" => "delete",
                _ => "add, change, or delete",
            }
        ),
    );
    f.impact =
        "Row-level security is switched on, and this policy switches it back off for changing \
                the data: one person can change or delete another's records."
            .into();
    f.fix = OWN_ROWS.into();
    f
}

/// How to write a policy that ties a row to a person.
const OWN_ROWS: &str = "Give the policy a condition that ties the row to the person, such as \
     `using (auth.uid() = user_id) with check (auth.uid() = user_id)`. A migration that has run is not run again, so \
     write this in a new one that drops the policy and makes it anew.";

/// A policy that lets in anybody with an account. `why` says why reading alone matters, and is `None` for one that lets
/// rows be changed.
#[track_caller]
fn any_signed_in(policy: &Policy, why: Option<&Whose>) -> Finding {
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
            "`{}` has a policy for `{}` that asks only that somebody has signed in, so any of them can {what} every \
             row of the table, not only their own. Signing in shows who somebody is, not what they may reach.{}",
            policy.at.file,
            policy.command,
            why.map_or(String::new(), |w| format!(" {}", w.says))
        ),
    ));
    if let Some(why) = why {
        f.severity = Severity::Medium;
        f.confidence = why.confidence;
    }
    f.impact = format!(
        "Where anybody can make an account, this lets in anybody who does: they can {what} other people's records."
    );
    f.fix = OWN_ROWS.into();
    f
}

#[track_caller]
fn reads_all(policy: &Policy, why: &Whose) -> Finding {
    let mut f = only_data(base(
        POLICY_READS_ALL,
        &crate::finding::naming(
            "A Supabase policy lets anybody read every row",
            &named(policy),
        ),
        &policy.at.file,
        policy.at.line,
        format!(
            "`{}` has a policy for reading whose condition is `true`, so anybody, signed in or not, can read every row \
             of the table, and every column. {}",
            policy.at.file, why.says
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
    f
}
