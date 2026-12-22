# A check that was not assessed does not always fail --fail-on not-assessed in sv, cv and av

**Status:** done, 22 December 2026

Found 22 December 2026 by the review of StackVet, ConfigVet and AgentVet at the owner's word, checked against `main` at `7fb6aee`; the owner asked for this and the four items beside it (0845 to 0849) to be fixed.

**What happens.** What a report lists as not assessed does not always reach the exit code: `sv` ignores skipped
folders (0847), `cv check` ignores the settings it read past (0820 kept the exit code as it was), and `av report`
always exits 0.

**What to do.** One rule for all three: anything a report lists as not assessed counts for
`--fail-on not-assessed`, and `av report` gets the same option.

**Built, 22 December 2026.** `sv`'s part is 0847: files git tracks in a skipped folder count for `--fail-on
not-assessed`. `cv check` counts a setting read past for it (ADR-157, Later, 22 December 2026), and `av report` takes
`--fail-on not-assessed`, exiting 2 when a record it was asked to read could not be read or a claim could not be
checked (ADR-159, Later, 22 December 2026). Tests: `crates/cv-cli/tests/check_read_past.rs` and
`crates/av-cli/tests/fail_on_report.rs`.
