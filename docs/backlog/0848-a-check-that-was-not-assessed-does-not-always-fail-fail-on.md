# A check that was not assessed does not always fail --fail-on not-assessed in sv, cv and av

**Status:** claimed by review-fixes, 22 December 2026

Found 22 December 2026 by the review of StackVet, ConfigVet and AgentVet at the owner's word, checked against `main` at `7fb6aee`; the owner asked for this and the four items beside it (0845 to 0849) to be fixed.

**What happens.** What a report lists as not assessed does not always reach the exit code: `sv` ignores skipped
folders (0847), `cv check` ignores the settings it read past (0820 kept the exit code as it was), and `av report`
always exits 0.

**What to do.** One rule for all three: anything a report lists as not assessed counts for
`--fail-on not-assessed`, and `av report` gets the same option.
