//! Whether the databases started beside the app are still running (ADR-177, Later, 30 December 2026; backlog 1050).

use super::DockerBackend;
use crate::services::Started;
use std::process::Command;
use std::time::{Duration, Instant};
use sv_check::script::Stopped;

/// How often a container's state is asked for before `sv` says it could not read it.
const TRIES: u32 = 3;

/// How long a database that does not answer is watched, in case it is stopping, and how long it is given to answer.
const STOPPING: Duration = Duration::from_secs(3);

impl DockerBackend {
    /// Which of `databases` are no longer running, each with how its container ended, or `None` when all of them are. One
    /// whose state cannot be read counts as not running, and is said to be that: nothing shows that it was there.
    pub(super) fn databases_stopped(&self, databases: &[Started]) -> Option<Stopped> {
        let mut said = Vec::new();
        let mut out_of_memory = false;
        for database in databases {
            let name = database.service.shown();
            let Some(state) = self.settled_state_of(database) else {
                said.push(format!(
                    "`sv` could not read whether {name} was still running"
                ));
                continue;
            };
            let words: Vec<&str> = state.split_whitespace().collect();
            let [status, code, oom] = words[..] else {
                said.push(format!(
                    "`sv` could not read whether {name} was still running"
                ));
                continue;
            };
            if status == "running" {
                continue;
            }
            let memory = if oom == "true" {
                out_of_memory = true;
                ", and Docker ran out of memory for it"
            } else {
                ""
            };
            said.push(format!(
                "{name} had stopped (its container is `{status}`, exit code {code}{memory})"
            ));
        }
        (!said.is_empty()).then(|| Stopped {
            said: said.join(", and "),
            out_of_memory,
        })
    }

    /// `state_of`, once it can be believed. A database's server is gone, or refuses everyone, a moment before Docker says its
    /// container has stopped: in 36 stops of a real Redis, Docker's first answer was `running` each time, and an app asked
    /// in that moment answers without its database. So one called running is asked whether it is there, and one that does
    /// not answer is looked at again for a while. One that is running still, and silent, stays `running`.
    fn settled_state_of(&self, database: &Started) -> Option<String> {
        let until = Instant::now() + STOPPING;
        loop {
            let state = self.state_of(&database.host)?;
            // In this order, so what is handed back was read after the last time it did not answer.
            if !state.starts_with("running ") || Instant::now() >= until || self.is_there(database)
            {
                return Some(state);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn is_there(&self, database: &Started) -> bool {
        let mut args = vec!["exec", database.host.as_str()];
        args.extend(database.service.there_command());
        let mut asked = Command::new(&self.binary);
        asked.args(self.prepared(&args));
        matches!(
            crate::bounded_output(&mut asked, STOPPING, false),
            Ok((0, _))
        )
    }

    /// Docker's "status exit-code out-of-memory" for a container, or `None` when it will not say.
    pub(super) fn state_of(&self, container: &str) -> Option<String> {
        let asked = "{{.State.Status}} {{.State.ExitCode}} {{.State.OOMKilled}}";
        (0..TRIES).find_map(|attempt| {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(500));
            }
            match self.docker(&["inspect", "-f", asked, container]) {
                Ok((0, state)) => Some(state),
                _ => None,
            }
        })
    }
}
