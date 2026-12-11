# The task file's ask-first is never held against what the tool asked

**Status:** claimed by bold-roentgen, 11 December 2026

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** `crates/av-record/src/held.rs` says, in every report with a task file: "Whether the tool
asked first: no record read here shows what it asked, whatever ask-first says."

**What was checked.** That was true when the task file was built (ADR-159, part 4, 21 November 2026). A day later
part 12 (backlog 0718) gave the hook record a line for each thing Claude Code asked the person, with whether it then
ran (`crates/av-record/src/asked.rs`). Nothing joins the two: `ask_first` is read by the task file's reader and shown
by `av report`, and by nothing else. So a task file that says `ask-first = ["delete", "push"]` is never held to a
`git push` the record shows ran with no asking before it, though both facts are now in the record.

**A first step.** With `--hook-record`, for each recorded command that is a push, a delete, or an install, say
whether the record holds an asking for that same call before it ran. Say plainly what this cannot show: a session
in a mode where Claude Code never asks, an action reached through a script, and `send` and `spend`, which no command
names. The line in `held.rs` then says only what is still unseen. This changes what a report concludes, so it wants
a dated entry on ADR-159.
