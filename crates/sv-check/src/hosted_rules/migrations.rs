//! What a Supabase project's migrations leave the database with: its tables, their row-level security, the policies on
//! them, and the storage buckets.
//!
//! A migration is never edited once it has run. What it got wrong, a later one puts right, so the migrations are read in
//! the order their names give, as the Supabase CLI runs them, and what is reported is what is left at the end. Reading
//! each on its own would keep reporting a policy the app has since dropped (backlog 0888).

use super::conditions::{inside, split_outside};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

/// A table's name as SQL writes it: a schema or none, quotes or none.
const TABLE_NAME: &str = r#"((?:"?[A-Za-z_][\w$]*"?\.)?"?[A-Za-z_][\w$]*"?)"#;
/// A policy's name: anything in quotes, or one word.
const POLICY_NAME: &str = r#"(?:"([^"]*)"|(\w+))"#;

/// Where something was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) file: String,
    pub(super) line: usize,
}

/// One table in the `public` schema that a migration creates.
#[derive(Debug)]
pub(super) struct Table {
    pub(super) created: Place,
    /// Its columns, in the order written.
    pub(super) columns: Vec<Column>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Column {
    pub(super) name: String,
    /// Whether it says whose row it is: it points at Supabase's own table of people, or its name says so.
    pub(super) of_a_person: bool,
}

/// One policy as it stands after every migration.
#[derive(Debug, Clone)]
pub(super) struct Policy {
    pub(super) name: Option<String>,
    /// The table as the statement writes it, without its quotes.
    pub(super) table: String,
    pub(super) at: Place,
    /// `all`, `select`, `insert`, `update`, or `delete`.
    pub(super) command: String,
    /// The roles it is for, in lowercase: `public` when it names none, which is everybody.
    pub(super) roles: Vec<String>,
    pub(super) using: Option<String>,
    pub(super) with_check: Option<String>,
    /// `as restrictive`: it lets nobody in, and takes away from what the others let in.
    pub(super) restrictive: bool,
}

/// A storage bucket that is public after every migration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Bucket {
    pub(super) name: String,
    pub(super) at: Place,
}

/// What one Supabase project's migrations leave.
#[derive(Debug, Default)]
pub(super) struct Project {
    pub(super) tables: BTreeMap<String, Table>,
    /// The tables with row-level security switched on, and those a migration switched it off for, with where.
    pub(super) protected: BTreeSet<String>,
    pub(super) switched_off: BTreeMap<String, Place>,
    pub(super) policies: Vec<Policy>,
    pub(super) buckets: Vec<Bucket>,
    /// The buckets a migration makes, or changes to be, private.
    pub(super) private_buckets: BTreeSet<String>,
}

/// What one statement does, for the statements that matter here.
type Step = fn(&mut Project, &str, Place);

impl Project {
    /// Reads the next migration.
    pub(super) fn run(&mut self, file: &str, sql: &str) {
        static STEPS: LazyLock<Vec<(Regex, Step)>> = LazyLock::new(|| {
            [
                (r"create\s+(?:unlogged\s+)?table\b", create_table as Step),
                (r"alter\s+table\b", alter_table),
                (r"drop\s+table\b", drop_tables),
                (r"create\s+policy\b", create_policy),
                (r"alter\s+policy\b", alter_policy),
                (r"drop\s+policy\b", drop_policy),
                (r"insert\s+into\s+storage\s*\.\s*buckets\b", insert_buckets),
                (r"update\s+storage\s*\.\s*buckets\b", update_buckets),
                (r"delete\s+from\s+storage\s*\.\s*buckets\b", delete_buckets),
            ]
            .into_iter()
            .map(|(opens, step)| {
                let opens = Regex::new(&format!(r"(?i)\b{opens}")).expect("a fixed pattern");
                (opens, step)
            })
            .collect()
        });
        // In the order they are written: a policy dropped and made again two lines later is the second one.
        let mut found: Vec<(usize, Step)> = STEPS
            .iter()
            .flat_map(|(opens, step)| opens.find_iter(sql).map(|m| (m.start(), *step)))
            .collect();
        found.sort_by_key(|(at, _)| *at);
        // The line is counted on from the statement before, not from the top each time: a dump has thousands of them.
        let (mut line, mut counted) = (1, 0);
        let starts: Vec<usize> = found.iter().map(|(at, _)| *at).collect();
        for (n, (at, step)) in found.into_iter().enumerate() {
            // To the end of the statement, and never into the next one, so a quote left open costs one statement and not
            // a reading of the whole file for each. One inside a function's body ends the same way.
            let rest = &sql[at..starts.get(n + 1).copied().unwrap_or(sql.len())];
            let statement = &rest[..end_of_statement(rest)];
            line += sql[counted..at].bytes().filter(|b| *b == b'\n').count();
            counted = at;
            let place = Place {
                file: file.to_owned(),
                line,
            };
            step(self, statement, place);
        }
    }

    /// The columns of a table, by the name a policy gives it.
    pub(super) fn columns(&self, table: &str) -> &[Column] {
        table_key(table)
            .and_then(|key| self.tables.get(&key))
            .map_or(&[], |t| &t.columns)
    }

    /// A table keeps its rows, its row-level security, and its policies under its new name.
    fn rename_table(&mut self, from: &str, to: &str) {
        if let Some(table) = self.tables.remove(from) {
            self.tables.insert(to.to_owned(), table);
        }
        if self.protected.remove(from) {
            self.protected.insert(to.to_owned());
        }
        if let Some(at) = self.switched_off.remove(from) {
            self.switched_off.insert(to.to_owned(), at);
        }
        for policy in &mut self.policies {
            if bare(&policy.table) == from {
                to.clone_into(&mut policy.table);
            }
        }
    }

    fn forget_policy(&mut self, table: &str, name: &str) {
        let table = bare(table);
        self.policies
            .retain(|p| !(bare(&p.table) == table && p.name.as_deref() == Some(name)));
    }
}

/// Where the statement `text` begins with ends: its `;`, leaving alone one in quotes.
fn end_of_statement(text: &str) -> usize {
    let mut quote: Option<char> = None;
    for (at, c) in text.char_indices() {
        match quote {
            Some(q) if q == c => quote = None,
            Some(_) => {}
            None if matches!(c, '\'' | '"') => quote = Some(c),
            None if c == ';' => return at,
            None => {}
        }
    }
    text.len()
}

/// A table's name without quotes, in lowercase, and without `public.`, which a name with no schema means.
pub(super) fn bare(name: &str) -> String {
    let name = name.replace('"', "").to_lowercase();
    name.strip_prefix("public.")
        .map_or(name.clone(), str::to_owned)
}

/// A table's name as one key. `None` for a table in another schema (`auth.users`, a `private` schema), which the
/// browser does not reach.
fn table_key(name: &str) -> Option<String> {
    let name = bare(name);
    (!name.contains('.')).then_some(name)
}

fn create_table(project: &mut Project, statement: &str, at: Place) {
    static CREATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"(?i)^create\s+(?:unlogged\s+)?table\s+(?:if\s+not\s+exists\s+)?{TABLE_NAME}"
        ))
        .expect("a fixed pattern")
    });
    let Some(c) = CREATE.captures(statement) else {
        return;
    };
    let Some(key) = table_key(&c[1]) else {
        return;
    };
    let after = c.get(0).map_or(0, |m| m.end());
    let columns = statement[after..]
        .find('(')
        .and_then(|open| inside(statement, after + open))
        .map_or_else(Vec::new, |body| {
            split_outside(body, ",")
                .into_iter()
                .filter_map(column)
                .collect()
        });
    // `create table if not exists` for a table that is there does nothing.
    project.tables.entry(key).or_insert(Table {
        created: at,
        columns,
    });
}

/// The column one part of a table's definition declares. `None` for a constraint on the table.
fn column(part: &str) -> Option<Column> {
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"^"?([A-Za-z_][\w$]*)"?\s+\S"#).expect("a fixed pattern"));
    static TO_A_PERSON: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)\breferences\s+"?auth"?\s*\.\s*"?users\b"#).expect("a fixed pattern")
    });
    const NOT_A_COLUMN: [&str; 7] = [
        "constraint",
        "primary",
        "unique",
        "foreign",
        "check",
        "exclude",
        "like",
    ];
    let name = NAME.captures(part.trim())?[1].to_lowercase();
    if NOT_A_COLUMN.contains(&name.as_str()) {
        return None;
    }
    let of_a_person = TO_A_PERSON.is_match(part) || names_an_owner(&name);
    Some(Column { name, of_a_person })
}

/// Whether a column's name says whose row it is.
fn names_an_owner(name: &str) -> bool {
    matches!(
        name.replace('_', "").as_str(),
        "userid"
            | "ownerid"
            | "owner"
            | "createdby"
            | "customerid"
            | "patientid"
            | "clientid"
            | "memberid"
            | "accountid"
            | "profileid"
    )
}

fn alter_table(project: &mut Project, statement: &str, at: Place) {
    static ALTER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"(?i)^alter\s+table\s+(?:if\s+exists\s+)?(?:only\s+)?{TABLE_NAME}"
        ))
        .expect("a fixed pattern")
    });
    static SECURITY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(no\s+force|force|enable|disable)\s+row\s+level\s+security")
            .expect("a fixed pattern")
    });
    static ADD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^add\s+(?:column\s+)?(?:if\s+not\s+exists\s+)?").expect("a fixed pattern")
    });
    static RENAME_TABLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(r"(?i)^\s*rename\s+to\s+{TABLE_NAME}")).expect("a fixed pattern")
    });
    static RENAME_COLUMN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?i)^\s*rename\s+(?:column\s+)?"?([A-Za-z_][\w$]*)"?\s+to\s+"?([A-Za-z_][\w$]*)"#,
        )
        .expect("a fixed pattern")
    });
    let Some(c) = ALTER.captures(statement) else {
        return;
    };
    let Some(key) = table_key(&c[1]) else {
        return;
    };
    let rest = &statement[c.get(0).map_or(0, |m| m.end())..];
    for how in SECURITY.captures_iter(rest) {
        match how[1].to_lowercase().as_str() {
            "enable" | "force" => {
                project.protected.insert(key.clone());
                project.switched_off.remove(&key);
            }
            "disable" => {
                project.protected.remove(&key);
                project.switched_off.insert(key.clone(), at.clone());
            }
            _ => {}
        }
    }
    if let Some(to) = RENAME_TABLE.captures(rest) {
        project.rename_table(&key, &bare(&to[1]));
        return;
    }
    if let Some(table) = project.tables.get_mut(&key) {
        if let Some(c) = RENAME_COLUMN.captures(rest) {
            let (from, to) = (c[1].to_lowercase(), c[2].to_lowercase());
            for column in table.columns.iter_mut().filter(|c| c.name == from) {
                column.of_a_person |= names_an_owner(&to);
                column.name.clone_from(&to);
            }
            return;
        }
        for part in split_outside(rest, ",") {
            if let Some(add) = ADD.find(part) {
                table.columns.extend(column(&part[add.end()..]));
            }
        }
    }
}

fn drop_tables(project: &mut Project, statement: &str, _: Place) {
    static DROP: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?is)^drop\s+table\s+(?:if\s+exists\s+)?(.*?)(?:\s+(?:cascade|restrict))?\s*$")
            .expect("a fixed pattern")
    });
    let Some(c) = DROP.captures(statement) else {
        return;
    };
    for name in c[1].split(',') {
        let name = bare(name.trim());
        project.tables.remove(&name);
        project.protected.remove(&name);
        project.switched_off.remove(&name);
        project.policies.retain(|p| bare(&p.table) != name);
    }
}

fn create_policy(project: &mut Project, statement: &str, at: Place) {
    static CREATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"(?i)^create\s+policy\s+{POLICY_NAME}\s+on\s+{TABLE_NAME}"
        ))
        .expect("a fixed pattern")
    });
    static FOR: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\bfor\s+(all|select|insert|update|delete)\b").expect("a fixed pattern")
    });
    static RESTRICTIVE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\bas\s+restrictive\b").expect("a fixed pattern"));
    let named = CREATE.captures(statement);
    let rest = &statement[named.as_ref().and_then(|c| c.get(0)).map_or(0, |m| m.end())..];
    project.policies.push(Policy {
        name: named
            .as_ref()
            .and_then(|c| c.get(1).or(c.get(2)))
            .map(|m| m.as_str().to_owned()),
        table: named
            .as_ref()
            .map_or_else(String::new, |c| c[3].replace('"', "")),
        at,
        command: FOR
            .captures(rest)
            .map_or("all".to_owned(), |c| c[1].to_lowercase()),
        roles: roles(rest).unwrap_or_else(|| vec!["public".to_owned()]),
        using: clause(rest, &USING),
        with_check: clause(rest, &WITH_CHECK),
        restrictive: RESTRICTIVE.is_match(&rest[..rest.find('(').unwrap_or(rest.len())]),
    });
}

/// The roles a policy is for, when it names them.
fn roles(rest: &str) -> Option<Vec<String>> {
    static TO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)\bto\s+([\w\s,"]+?)\s*(?:\busing\b|\bwith\b|$)"#)
            .expect("a fixed pattern")
    });
    // Before the conditions, whose own words may hold a `to`.
    let conditions = rest.find('(').unwrap_or(rest.len());
    let c = TO.captures(&rest[..conditions])?;
    Some(
        c[1].split(',')
            .map(|r| r.trim().replace('"', "").to_lowercase())
            .filter(|r| !r.is_empty())
            .collect(),
    )
}

static USING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\busing\s*\(").expect("a fixed pattern"));
static WITH_CHECK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bwith\s+check\s*\(").expect("a fixed pattern"));

/// What is between the brackets `opens` ends with the first of.
fn clause(rest: &str, opens: &Regex) -> Option<String> {
    let open = opens.find(rest)?.end() - 1;
    inside(rest, open).map(str::to_owned)
}

fn alter_policy(project: &mut Project, statement: &str, at: Place) {
    static ALTER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"(?i)^alter\s+policy\s+{POLICY_NAME}\s+on\s+{TABLE_NAME}"
        ))
        .expect("a fixed pattern")
    });
    static RENAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(r"(?i)^\s*rename\s+to\s+{POLICY_NAME}")).expect("a fixed pattern")
    });
    let Some(c) = ALTER.captures(statement) else {
        return;
    };
    let name = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
    let table = bare(&c[3]);
    let rest = &statement[c.get(0).map_or(0, |m| m.end())..];
    for policy in &mut project.policies {
        if bare(&policy.table) != table || policy.name.as_deref() != Some(name) {
            continue;
        }
        if let Some(to) = RENAME.captures(rest) {
            policy.name = to.get(1).or(to.get(2)).map(|m| m.as_str().to_owned());
            continue;
        }
        // What it does not write stays as it was.
        if let Some(roles) = roles(rest) {
            policy.roles = roles;
        }
        if let Some(using) = clause(rest, &USING) {
            policy.using = Some(using);
        }
        if let Some(check) = clause(rest, &WITH_CHECK) {
            policy.with_check = Some(check);
        }
        policy.at = at.clone();
    }
}

fn drop_policy(project: &mut Project, statement: &str, _: Place) {
    static DROP: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"(?i)^drop\s+policy\s+(?:if\s+exists\s+)?{POLICY_NAME}\s+on\s+{TABLE_NAME}"
        ))
        .expect("a fixed pattern")
    });
    if let Some(c) = DROP.captures(statement) {
        let name = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        project.forget_policy(&c[3], name);
    }
}

/// `insert into storage.buckets (id, name, public) values ('photos', 'photos', true)`.
fn insert_buckets(project: &mut Project, statement: &str, at: Place) {
    static VALUES: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\)\s*values\s*\(").expect("a fixed pattern"));
    let Some(named) = statement.find('(').and_then(|open| inside(statement, open)) else {
        return;
    };
    let named: Vec<String> = split_outside(named, ",")
        .iter()
        .map(|c| c.replace('"', "").to_lowercase())
        .collect();
    let place = |column: &str| named.iter().position(|c| c == column);
    let Some(id) = place("id").or(place("name")) else {
        return;
    };
    // A bucket is private unless the statement says otherwise.
    let public = place("public");
    let Some(values) = VALUES.find(statement) else {
        return;
    };
    let mut open = values.end() - 1;
    while let Some(row) = inside(statement, open) {
        let row_at = split_outside(row, ",");
        let is = public.map_or(Some("false"), |at| row_at.get(at).copied());
        if let (Some(name), Some(is)) = (row_at.get(id), is) {
            set_public(
                project,
                unquoted(name),
                is.eq_ignore_ascii_case("true"),
                &at,
            );
        }
        let after = open + row.len() + 2;
        let rest = &statement[after..];
        match rest.trim_start().strip_prefix(',') {
            Some(more) if more.trim_start().starts_with('(') => {
                open = statement.len() - more.trim_start().len();
            }
            _ => return,
        }
    }
}

fn unquoted(value: &str) -> &str {
    value.trim().trim_matches('\'')
}

fn set_public(project: &mut Project, name: &str, public: bool, at: &Place) {
    project.buckets.retain(|b| b.name != name);
    project.private_buckets.remove(name);
    if !public {
        project.private_buckets.insert(name.to_owned());
    } else {
        project.buckets.push(Bucket {
            name: name.to_owned(),
            at: at.clone(),
        });
    }
}

/// The one bucket a statement's `where` names.
fn where_bucket(statement: &str) -> Option<String> {
    static WHERE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)\bwhere\s+"?(?:id|name)"?\s*=\s*'([^']*)'\s*$"#).expect("a fixed pattern")
    });
    WHERE.captures(statement).map(|c| c[1].to_owned())
}

fn update_buckets(project: &mut Project, statement: &str, at: Place) {
    static PUBLIC: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?is)\bset\b.*?\b"?public"?\s*=\s*(true|false)\b"#).expect("a fixed pattern")
    });
    let Some(public) = PUBLIC.captures(statement) else {
        return;
    };
    let public = public[1].eq_ignore_ascii_case("true");
    match where_bucket(statement) {
        Some(name) => set_public(project, &name, public, &at),
        // Every bucket made private is every bucket; any other condition is not followed.
        None if !public && !statement.to_lowercase().contains("where") => {
            let all = project.buckets.drain(..).map(|b| b.name);
            project.private_buckets.extend(all);
        }
        None => {}
    }
}

fn delete_buckets(project: &mut Project, statement: &str, _: Place) {
    if let Some(name) = where_bucket(statement) {
        project.buckets.retain(|b| b.name != name);
        project.private_buckets.remove(&name);
    }
}
