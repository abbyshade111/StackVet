# sv drops a folder named venv or holding pyvenv.cfg from grading even when git tracks its files

**Status:** claimed by review-fixes, 22 December 2026

Found 22 December 2026 by the review of StackVet, ConfigVet and AgentVet at the owner's word, checked against `main` at `7fb6aee`; the owner asked for this and the four items beside it (0845 to 0849) to be fixed.

**What happens.** `sv` skips any folder named `venv`, `.venv`, or `site-packages`, or holding `pyvenv.cfg`, at
any depth (`crates/sv-scan/src/ecosystems.rs`), and the report calls this normal. `--fail-on not-assessed` still
exits 0, as the exit check never looks at skipped folders (`crates/sv-cli/src/exit.rs`). A tool rewriting code until
the checks go quiet could hide code there.

**What to do.** A skipped folder that holds files git tracks is not assessed, says so in the report, and counts for
`--fail-on not-assessed`.
