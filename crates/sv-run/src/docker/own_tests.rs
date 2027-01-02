//! The app's own tests, run in its container: started, or not and why, and the report their runner wrote, or why it was
//! not read. Moved out of `docker.rs` with backlog 0923, which told "could not be run" from "ran and failed" here.

use super::*;

impl DockerBackend {
    /// Runs the declared tests in the app's container, and reads the report their runner wrote.
    pub(super) fn run_own_tests(
        &self,
        app: &str,
        plan: &RunPlan,
        test_command: &str,
    ) -> TestResult {
        // Asked of the engine first: a command sent into a container that has stopped ends with a failure of the
        // engine's, which reads as the tests' own.
        if let Some(state) = self.stopped_state_of(app) {
            return TestResult::that_never_ran(|t| {
                t.not_started = Some(crate::NotStarted::AppStopped(format!(
                    "the app's container, which they run in, had stopped before them (it is {state})"
                )));
            });
        }
        // A report left over from a previous run — committed into the repository, or baked into
        // the image — would be read as this run's result and credit tests that never ran here.
        // So it is removed first, and after the run the file must be there or nothing is read.
        // This is the same rule as a missing tool in the adapters: absent never reads as clean.
        let report_path = plan.test_report.as_ref().map(|p| crate::report_path(p));
        let removed_stale = report_path
            .as_ref()
            .map(|path| self.remove_stale_report(app, path));
        // At most `TEST_LIMIT`: a suite that hangs would otherwise hang the whole run. Stopping
        // the `docker exec` leaves the suite running in the app's container, which the
        // teardown then removes.
        let ran = crate::run_bounded(
            Command::new(&self.binary).args(["exec", app, "sh", "-c", test_command]),
            plan.test_limit,
            false,
        );
        let ran = match ran {
            Ok(ran) => ran,
            Err(why) => {
                return TestResult::that_never_ran(|t| {
                    t.not_started = Some(crate::NotStarted::CouldNotAsk(format!(
                        "`docker exec` could not be run: {why}"
                    )));
                });
            }
        };
        if ran.stopped {
            return TestResult {
                exit_code: ran.code,
                output: ran.text,
                report: None,
                report_note: None,
                report_empty: false,
                stopped_after: Some(plan.test_limit),
                database_lost: None,
                not_started: None,
            };
        }
        let (exit_code, output) = (ran.code, ran.text);
        let mut report_empty = false;
        let (report, report_note) = match (&report_path, removed_stale) {
            (None, _) => (None, Some(crate::NO_REPORT_DECLARED.to_owned())),
            (Some(path), Some(false)) => (
                None,
                Some(format!(
                    "a report left over from an earlier run could not be removed from {path}, so anything found there now cannot be trusted to be this run's"
                )),
            ),
            (Some(path), _) => match self.docker(&["exec", app, "cat", "--", path]) {
                Ok((0, xml)) if !xml.trim().is_empty() => (Some(xml), None),
                Ok((0, _)) => {
                    report_empty = true;
                    (
                        None,
                        Some(format!("the test runner wrote nothing to {path}")),
                    )
                }
                // Not read is not "not written": a report over what `sv` keeps of any answer, say.
                Err(why) => (
                    None,
                    Some(format!(
                        "what the test runner wrote to {path} could not be read ({why}); only the exit code is known"
                    )),
                ),
                Ok(_) => match self.stopped_state_of(app) {
                    Some(state) => (
                        None,
                        Some(format!(
                            "the app's container had stopped by the end of the tests (it is {state}), so whether \
                             they wrote a report to {path} could not be seen; only the exit code is known"
                        )),
                    ),
                    None => (
                        None,
                        Some(format!(
                            "the test runner wrote no report to {path}; only the exit code is known"
                        )),
                    ),
                },
            },
        };
        TestResult {
            exit_code,
            output,
            report,
            report_note,
            report_empty,
            stopped_after: None,
            database_lost: None,
            not_started: None,
        }
    }

    /// Removes a test report left in the app's container, before its tests run, and says whether `rm` succeeded. The
    /// path, from `[stack.run] test_report`, is an argument of its own and no shell reads it, so a quote in it is part
    /// of the name (backlog 0646): until 23 October 2026 it went through `sh -c "rm -f -- '<path>'"`.
    pub(super) fn remove_stale_report(&self, app: &str, path: &str) -> bool {
        self.docker(&["exec", app, "rm", "-f", "--", path])
            .map(|(code, _)| code == 0)
            .unwrap_or(false)
    }
}
