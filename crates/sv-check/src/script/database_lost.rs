//! A database `sv` started beside the app that did not last the run (ADR-177, Later, 30 December 2026; backlog 1050).
//!
//! An app that has lost its database answers with errors, and an error can look like a refusal as easily as like a fault. So what
//! a group of questions showed counts only when every database was still running at the end of it.

use crate::signed_in::Outcome;

/// What the harness says of the databases that are no longer running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stopped {
    /// "PostgreSQL had stopped (its container is `exited`, exit code 137)", to follow "After the questions, ".
    pub said: String,
    /// Whether Docker ran out of memory for one of them.
    pub out_of_memory: bool,
}

/// A database that was not running when it was last looked at, and after what that was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseLost {
    /// What had just been done, to follow "After": "the questions asked as the test users", "the app's own tests".
    pub after: &'static str,
    /// Whether the questions were still being asked, or the app looked at after them: what they showed is then not used.
    /// False once they were done, when only the app's own tests, or the last requests, went without it.
    pub while_asking: bool,
    pub stopped: Stopped,
}

/// Why an answer given without its database is not used.
const NOT_AS_IT_WOULD: &str =
    "An app that has lost its database does not answer as it would with it";

impl DatabaseLost {
    /// "After the questions asked as the test users, PostgreSQL had stopped (...)", with no full stop.
    pub fn when(&self) -> String {
        format!("After {}, {}", self.after, self.stopped.said)
    }

    /// What to do about it, for the end of a reason.
    pub fn advice(&self) -> &'static str {
        if self.stopped.out_of_memory {
            "Docker had too little memory: give it more (Docker Desktop, Settings, Resources; or `colima stop`, then `colima \
             start --memory 4`), and run this again."
        } else {
            "Run this again; if it happens again, the database's own fault, or something the app does to it, is stopping it."
        }
    }

    /// A group's results, thrown away because a database had stopped by the end of it: each requirement they spoke about is
    /// *not assessed*, and what the app was asked and answered is kept, for the record alone.
    pub(super) fn thrown_away(&self, asked: Outcome) -> Outcome {
        // Every field by name, so one added to `Outcome` does not build until somebody says whether it still counts.
        let Outcome {
            findings,
            verified,
            not_assessed,
            steps: _,
            log_markers: _,
            exchanges,
            log_lines,
            log_tail,
            timings,
            token_fields: _,
            outside_hosts: _,
            issued,
            code_account_not_made: _,
        } = asked;
        let mut ids: Vec<String> = Vec::new();
        let spoken_of = findings
            .into_iter()
            .flat_map(|f| f.requirement_ids)
            .chain(verified.into_iter().flat_map(|v| v.requirement_ids))
            .chain(not_assessed.iter().flat_map(|(listed, _)| {
                listed
                    .split(',')
                    .map(|id| id.trim().to_owned())
                    .collect::<Vec<_>>()
            }));
        for id in spoken_of {
            if !id.is_empty() && !ids.contains(&id) {
                ids.push(id);
            }
        }
        let mut out = self.said_of(
            &ids.join(", "),
            "so nothing these questions showed is used, neither a finding nor a pass",
        );
        out.exchanges = exchanges;
        out.log_lines = log_lines;
        out.log_tail = log_tail;
        out.timings = timings;
        out.issued = issued;
        out
    }

    /// The results of a group that was not asked, because a database had stopped before it: `ids` is what it speaks about.
    pub(super) fn not_asked(&self, ids: &str) -> Outcome {
        self.said_of(ids, "so this was not asked")
    }

    fn said_of(&self, ids: &str, so: &str) -> Outcome {
        let mut out = Outcome::default();
        if !ids.is_empty() {
            let why = format!("{}, {so}. {NOT_AS_IT_WOULD}.", self.when());
            out.not_assessed.skip(ids, why);
        }
        out
    }
}
