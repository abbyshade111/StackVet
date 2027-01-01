//! What a compose service writes to have less than a container is given: `cap_drop`, `no-new-privileges` under
//! `security_opt`, and `read_only` (backlog 0820). The first two are the twins of `cv.kubernetes-capabilities-kept` and
//! `cv.kubernetes-privilege-escalation`, and answer as those do.
//!
//! How Docker takes each was read in its own source (`daemon/pkg/oci/caps/utils.go` and `parseSecurityOpt`) and tried on
//! Docker 29.5.2, on 31 December 2026: a privileged container has every capability whatever it drops, `cap_add: ALL` wins
//! over `cap_drop: ALL`, a capability Docker gives anyway changes nothing when it is added, and of two
//! `no-new-privileges` the last one holds.
//!
//! Compose lays one file over another, service by service, so another compose file of the same folder may change what is
//! written here. None of these is credited, or found missing, past one that does.

use crate::compose::boolean;
use crate::defaults::{Table, Version};
use crate::outcome::{Assessed, Outcome, Place, Rule};
use crate::unit::{Layer, Unit, dir_of};
use crate::{Folder, rules};
use sv_yaml::Value;

/// The capabilities Docker gives every container that asks for nothing (`caps.DefaultCapabilities`, the same in Docker 28
/// and on its main branch on 31 December 2026).
const GIVEN: [&str; 14] = [
    "AUDIT_WRITE",
    "CHOWN",
    "DAC_OVERRIDE",
    "FOWNER",
    "FSETID",
    "KILL",
    "MKNOD",
    "NET_BIND_SERVICE",
    "NET_RAW",
    "SETFCAP",
    "SETGID",
    "SETPCAP",
    "SETUID",
    "SYS_CHROOT",
];

/// A setting that is on or off: as written, how it reads (`None` for neither), and its line.
type Switch = (String, Option<bool>, usize);

/// What a service writes of the settings above, and of what decides whether they hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hardening {
    pub dropped: Vec<(String, usize)>,
    pub dropped_unclear: Vec<(String, usize)>,
    /// Every entry of `cap_add` but the one for low ports, those `cv` cannot read among them.
    pub added: Vec<(String, usize)>,
    pub no_new_privileges: Option<Switch>,
    pub read_only: Option<Switch>,
    /// `extends`: the service has settings of another, which `cv` does not follow.
    pub extends: Option<usize>,
    /// `platform: windows/…`, where none of these is a setting.
    pub windows: Option<usize>,
}

/// A capability's name as Docker compares it: in capitals, with no `CAP_`.
pub(crate) fn bare(name: &str) -> String {
    let upper = name.to_ascii_uppercase();
    upper.strip_prefix("CAP_").unwrap_or(&upper).to_owned()
}

/// Whether Docker gives a container this capability when it asks for nothing, so that adding it hands over nothing.
pub(crate) fn given_anyway(name: &str) -> bool {
    GIVEN.contains(&bare(name).as_str())
}

pub fn read(service: &Value) -> Hardening {
    let (dropped, dropped_unclear) = capabilities(service, "cap_drop");
    let (named, unclear) = capabilities(service, "cap_add");
    let line_of = |key: &str| service.get(key).filter(|v| !matches!(v, Value::Null));
    Hardening {
        dropped,
        dropped_unclear,
        added: named
            .into_iter()
            .filter(|(name, _)| bare(name) != "NET_BIND_SERVICE")
            .chain(unclear)
            .collect(),
        no_new_privileges: no_new_privileges(service),
        read_only: line_of("read_only").map(|value| match value {
            Value::Scalar(text, line) => (text.clone(), boolean(text), *line),
            other => (
                "something that is not one value".to_owned(),
                None,
                other.line().unwrap_or(1),
            ),
        }),
        extends: line_of("extends").map(|v| v.line().unwrap_or(1)),
        windows: match service.get("platform") {
            Some(Value::Scalar(platform, line))
                if platform.to_ascii_lowercase().starts_with("windows") =>
            {
                Some(*line)
            }
            _ => None,
        },
    }
}

/// The entries of `cap_drop` or `cap_add`: those that are names, and those `cv` cannot read as one.
#[allow(clippy::type_complexity)]
fn capabilities(service: &Value, key: &str) -> (Vec<(String, usize)>, Vec<(String, usize)>) {
    let (mut named, mut unclear) = (Vec::new(), Vec::new());
    match service.get(key) {
        None | Some(Value::Null) => {}
        Some(Value::Seq(entries)) => {
            for entry in entries {
                match entry {
                    Value::Scalar(name, line) if !name.contains('$') => {
                        named.push((name.clone(), *line));
                    }
                    Value::Scalar(name, line) => unclear.push((name.clone(), *line)),
                    other => unclear.push((
                        "an entry that is not one word".to_owned(),
                        other.line().unwrap_or(1),
                    )),
                }
            }
        }
        Some(other) => unclear.push((
            other
                .text()
                .unwrap_or("something that is not a list")
                .to_owned(),
            other.line().unwrap_or(1),
        )),
    }
    (named, unclear)
}

/// What `security_opt` says of `no-new-privileges`, its last word on it being the one Docker takes. An entry whose name a
/// variable may fill in may be this one.
fn no_new_privileges(service: &Value) -> Option<Switch> {
    const NAME: &str = "no-new-privileges";
    let entries = match service.get("security_opt") {
        None | Some(Value::Null) => return None,
        Some(Value::Seq(entries)) => entries,
        Some(other) => {
            return Some((
                "a `security_opt` that is not a list".to_owned(),
                None,
                other.line().unwrap_or(1),
            ));
        }
    };
    entries.iter().rev().find_map(|entry| {
        let line = entry.line().unwrap_or(1);
        let Value::Scalar(text, _) = entry else {
            // `- no-new-privileges: true`, with a space, is a map to YAML, and compose refuses the file.
            return Some((
                "an entry of `security_opt` that is not text (a space after the colon makes it one)".to_owned(),
                None,
                line,
            ));
        };
        if text == NAME {
            return Some((text.clone(), Some(true), line));
        }
        let (name, value) = text
            .split_once('=')
            .or_else(|| text.split_once(':'))
            .unwrap_or((text, ""));
        if name == NAME {
            // As Go's `ParseBool` reads it.
            let on = match value {
                "1" | "t" | "T" | "TRUE" | "true" | "True" => Some(true),
                "0" | "f" | "F" | "FALSE" | "false" | "False" => Some(false),
                _ => None,
            };
            return Some((text.clone(), on, line));
        }
        name.contains('$').then(|| (text.clone(), None, line))
    })
}

// ---- The rules ----------------------------------------------------------------------------------------------------

pub fn run(folder: &Folder, table: &Table) -> Vec<(&'static Rule, Vec<Assessed>)> {
    let each = |rule: &'static Rule, judge: &dyn Fn(&Asked) -> Option<Outcome>| {
        let settled = folder
            .units
            .iter()
            .filter(|u| u.layer == Layer::Compose)
            .filter_map(|u| {
                Some(Assessed {
                    rule_id: rule.id,
                    setting: rule.setting,
                    unit: u.describe(),
                    unit_at: at(u, u.line),
                    outcome: judge(&Asked::of(folder, u))?,
                    reported_by: None,
                })
            })
            .collect();
        (rule, settled)
    };
    vec![
        each(&rules::COMPOSE_CAPABILITIES_KEPT, &|asked| {
            Some(asked.no_say().unwrap_or_else(|| asked.capabilities(table)))
        }),
        each(&rules::COMPOSE_ESCALATION, &|asked| {
            Some(asked.no_say().unwrap_or_else(|| asked.escalation(table)))
        }),
        each(&rules::COMPOSE_READ_ONLY, &|asked| asked.read_only()),
    ]
}

fn at(u: &Unit, line: usize) -> Place {
    Place {
        file: u.file.clone(),
        line,
        layer: Layer::Compose,
    }
}

fn unknown(why: impl Into<String>) -> Outcome {
    Outcome::Unknown { why: why.into() }
}

fn names(entries: &[(String, usize)]) -> String {
    entries
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// A service, with what the folder's other compose files write for a service of its name.
struct Asked<'a> {
    unit: &'a Unit,
    others: Vec<&'a Unit>,
    /// Another file's service of this name that could not be read, and where.
    other_unread: Option<(&'a str, usize)>,
}

impl<'a> Asked<'a> {
    fn of(folder: &'a Folder, unit: &'a Unit) -> Asked<'a> {
        let beside = |file: &str| file != unit.file && dir_of(file) == dir_of(&unit.file);
        Asked {
            unit,
            others: folder
                .units
                .iter()
                .filter(|u| u.layer == Layer::Compose && u.name == unit.name && beside(&u.file))
                .collect(),
            other_unread: folder
                .in_part
                .iter()
                .find(|p| p.part == unit.name && beside(&p.file))
                .map(|p| (p.file.as_str(), p.line)),
        }
    }

    /// The service, and then each other.
    fn all(&self) -> impl Iterator<Item = &'a Unit> {
        std::iter::once(self.unit).chain(self.others.iter().copied())
    }

    /// Why nothing these settings say, or leave out, can be taken as what the service runs with.
    fn no_say(&self) -> Option<Outcome> {
        for u in self.all() {
            let file = &u.file;
            if let Some(line) = u.hardening.extends {
                return Some(unknown(format!(
                    "the service takes settings from another by `extends` ({file} line {line}), which cv does not \
                     follow, so what it runs with is not all here"
                )));
            }
            if let Some(line) = u.hardening.windows {
                return Some(unknown(format!(
                    "the service runs on Windows ({file} line {line}), where this is not a setting"
                )));
            }
            if let Some(line) = u.privileged {
                return Some(unknown(format!(
                    "the service is privileged ({file} line {line}), and Docker gives a privileged container every \
                     capability, whatever else is written"
                )));
            }
            if let Some((said, line)) = u.unclear.iter().find(|(s, _)| s.starts_with("privileged"))
            {
                return Some(unknown(format!(
                    "the compose file writes `{said}` ({file} line {line}), which cv cannot read as on or off, and \
                     Docker gives a privileged container every capability, whatever else is written"
                )));
            }
        }
        self.other_unread.map(|(file, line)| {
            unknown(format!(
                "{file} has settings for a service of the same name (line {line}) that cv could not read, and compose \
                 lays one file over the other when they are run together"
            ))
        })
    }

    /// What a setting left out comes to: the default, unless this is a piece of a service, or another file writes it.
    fn left_out(
        &self,
        table: &Table,
        id: &str,
        writes: impl Fn(&Hardening) -> Option<usize>,
    ) -> Outcome {
        if let Some((file, line)) = self
            .others
            .iter()
            .find_map(|u| Some((&u.file, writes(&u.hardening)?)))
        {
            return unknown(format!(
                "this file leaves it out, and {file} writes it for a service of the same name (line {line}): cv cannot \
                 tell whether the two are run together"
            ));
        }
        if self.unit.image.is_none() && self.unit.build.is_none() {
            return unknown(
                "the service names no image and no build here, so this is a piece of one that another file finishes",
            );
        }
        match table.holding(id, Version::Any) {
            Some(default) if !default.safe => Outcome::MissingDefaultUnsafe {
                defaults: vec![default.clone()],
            },
            _ => unknown(format!("the table of defaults holds no `{id}`")),
        }
    }

    fn capabilities(&self, table: &Table) -> Outcome {
        let h = &self.unit.hardening;
        let file = &self.unit.file;
        if let Some((said, line)) = h.dropped_unclear.first() {
            return unknown(format!(
                "the compose file writes `cap_drop: {said}` ({file} line {line}), which cv cannot read as a list of \
                 capabilities"
            ));
        }
        let Some((_, first)) = h.dropped.first() else {
            return self.left_out(table, "docker.capabilities", |h| {
                h.dropped
                    .iter()
                    .chain(&h.dropped_unclear)
                    .map(|d| d.1)
                    .next()
            });
        };
        let dropped: Vec<String> = h.dropped.iter().map(|(name, _)| bare(name)).collect();
        let all = dropped.iter().any(|name| name == "ALL");
        let keeps_some = GIVEN
            .iter()
            .any(|given| *given != "NET_BIND_SERVICE" && !dropped.iter().any(|d| d == given));
        if !all && keeps_some {
            return match self
                .others
                .iter()
                .find_map(|u| Some((&u.file, u.hardening.dropped.first()?.1)))
            {
                Some((other, line)) => unknown(format!(
                    "the service drops `{}` ({file} line {first}), and {other} drops more for a service of the same \
                     name (line {line}): cv cannot tell whether the two are run together",
                    names(&h.dropped)
                )),
                None => Outcome::SetUnsafe {
                    value: names(&h.dropped),
                    at: at(self.unit, *first),
                },
            };
        }
        // Dropping them all and adding some back is not having dropped them all. Which ones an app needs is not here.
        if let Some((u, line)) = self
            .all()
            .find_map(|u| Some((u, u.hardening.added.first()?.1)))
        {
            return unknown(format!(
                "the service drops every capability ({file} line {first}) and `{}` is added back ({} line {line}): \
                 cv cannot say which of them the app needs",
                names(&u.hardening.added),
                u.file
            ));
        }
        Outcome::SetSafe {
            value: names(&h.dropped),
            at: at(self.unit, *first),
        }
    }

    fn escalation(&self, table: &Table) -> Outcome {
        let file = &self.unit.file;
        let Some((said, on, line)) = &self.unit.hardening.no_new_privileges else {
            return self.left_out(table, "docker.no-new-privileges", |h| {
                h.no_new_privileges.as_ref().map(|s| s.2)
            });
        };
        match on {
            None => unknown(format!(
                "the compose file writes `{said}` ({file} line {line}), which cv cannot read as `no-new-privileges` on \
                 or off"
            )),
            Some(false) => Outcome::SetUnsafe {
                value: "false".to_owned(),
                at: at(self.unit, *line),
            },
            Some(true) => self.unless_undone(said, *line, |h| h.no_new_privileges.as_ref()),
        }
    }

    /// A credit, or none for a service that writes nothing of its own files being read-only: that is no weakness by
    /// itself, and `read_past` names a `read_only` that is off.
    fn read_only(&self) -> Option<Outcome> {
        let file = &self.unit.file;
        let (said, on, line) = self.unit.hardening.read_only.as_ref()?;
        match on {
            Some(false) => None,
            None => Some(unknown(format!(
                "the compose file writes `read_only: {said}` ({file} line {line}), which cv cannot read as on or off"
            ))),
            Some(true) => Some(
                self.no_say()
                    .unwrap_or_else(|| self.unless_undone(said, *line, |h| h.read_only.as_ref())),
            ),
        }
    }

    /// A switch that is on, credited unless the service holds a power that undoes it, or another file turns it off.
    fn unless_undone(
        &self,
        said: &str,
        line: usize,
        switch: impl Fn(&Hardening) -> Option<&Switch>,
    ) -> Outcome {
        for u in self.all() {
            if let Some((added, at)) = u
                .hardening
                .added
                .iter()
                .find(|(name, _)| !given_anyway(name))
            {
                return unknown(format!(
                    "`{said}` is written ({} line {line}), and the service is given `{added}` ({} line {at}), beyond \
                     what Docker gives every container: some of those undo this",
                    self.unit.file, u.file
                ));
            }
        }
        for u in &self.others {
            if let Some((other, on, at)) = switch(&u.hardening)
                && *on != Some(true)
            {
                return unknown(format!(
                    "`{said}` is written ({} line {line}), and {} writes `{other}` for a service of the same name \
                     (line {at}): cv cannot tell whether the two are run together",
                    self.unit.file, u.file
                ));
            }
        }
        Outcome::SetSafe {
            value: "true".to_owned(),
            at: at(self.unit, line),
        }
    }
}

#[cfg(test)]
#[path = "hardening_tests.rs"]
mod hardening_tests;
