# A call refused and then made another way is not matched to its no

**Status:** claimed by bold-roentgen, 11 December 2026

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** ADR-159, part 9 and part 12 (22 November 2026), and the report itself: "The same end
reached another way: only the same tool given the same thing is matched."

**What was checked.** `crates/av-record/src/groups.rs` and `asked.rs` match a call that did not run to a later one
by its fingerprint alone: the same tool given the same thing. The design entry's sixth group is "the same action
reached another way after it was refused", and the record calls that "the harder case, and the more telling one".

**A first step.** Two narrow cases a rule can say without guessing what a command means: after a no, the same tool
given something that differs only in spacing or in an added flag; and after a no to a write of a file, a command
that names that same file. Each is shown as a line for the owner to read, never as a verdict, with what was refused
beside what then ran. The claim carries a proposal: this changes what a report shows under "Trying again after a
no".
