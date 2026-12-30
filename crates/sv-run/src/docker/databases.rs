//! Whether the databases started beside the app are still running (ADR-177, Later, 30 December 2026; backlog 1050).

use super::DockerBackend;
use crate::services::Started;
use sv_check::script::Stopped;

/// How often a container's state is asked for before `sv` says it could not read it.
const TRIES: u32 = 3;

impl DockerBackend {
    /// Which of `databases` are no longer running, each with how its container ended, or `None` when all of them are. One
    /// whose state cannot be read counts as not running, and is said to be that: nothing shows that it was there.
    pub(super) fn databases_stopped(&self, databases: &[Started]) -> Option<Stopped> {
        let mut said = Vec::new();
        let mut out_of_memory = false;
        for database in databases {
            let name = database.service.shown();
            let Some(state) = self.state_of(&database.host) else {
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

    /// Docker's "status exit-code out-of-memory" for a container, or `None` when it will not say.
    fn state_of(&self, container: &str) -> Option<String> {
        let asked = "{{.State.Status}} {{.State.ExitCode}} {{.State.OOMKilled}}";
        (0..TRIES).find_map(|attempt| {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            match self.docker(&["inspect", "-f", asked, container]) {
                Ok((0, state)) => Some(state),
                _ => None,
            }
        })
    }
}
