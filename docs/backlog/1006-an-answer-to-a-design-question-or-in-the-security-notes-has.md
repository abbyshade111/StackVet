# An answer to a design question, or in the security notes, has no day

**Status:** claimed by the Claude Code session on the owner's Mac that built 0995 and 0996, 28 December 2026

**Found** 28 December 2026, while planning backlog 0995 (the OSCAL export dates a person's word by the run).

**What happens.** A check made by hand, a confirmation, a finding set aside, and the time frames for fixing a vulnerability each hold the day a person
recorded them. An answer to a design question (`DesignAnswer` in `crates/sv-manifest/src/lib.rs`) has no such field, and neither has an answer in
`security-notes.md`, whose only trace of the person is its seal line. So nobody can tell how old such an answer is: not the report, not the export, and
not `sv review`. They never lapse either, so an answer given years ago counts the same as one given today.

**What to do.** Have `sv review` write the day beside the seal, and put it under the seal, so it cannot be changed afterwards. A seal made without a day
must go on holding, shown as "day not recorded". Then the export gives the day as it does for a check by hand. Whether such an answer should also lapse is
a separate question for the owner, and this item does not decide it.
