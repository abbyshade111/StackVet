# av reads docker rm -f followed by --read-only as a folder deleted with everything in it

**Status:** done, 21 December 2026

Found 19 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`; see
backlogs 0820 to 0833), reading the owner's `av report` with the hook record, the pass-through's record and the
transcript, using Homebrew's `av` 0.4.0 (`f5cbf90`) and `sv`'s MCP image `904046d`. Checked against `main` at
`2585a83e8` before filing.

**What happens.** The report listed twice "A command worth a look: a folder deleted with everything in it" for
commands that delete no folder: `docker build ... && docker rm -f wl-smoke >/dev/null 2>&1; docker run -d --name
wl-smoke --read-only --tmpfs /tmp ...`. `docker rm -f` removes a container. The hook record holds four commands of
this shape. Only the two with `--read-only` later in the line were flagged, which makes the line look random to the
person reading it.

**Why.** `risky()` in `crates/av-record/src/tool_behavior.rs` (about line 776) finds ` rm ` anywhere in the command,
so `docker rm` matches. It then takes words until a standalone `&&`, `;` or `|`. Here the separator is glued to a word
(`2>&1;`), so it reads on into `docker run`. `--read-only` starts with `-` and holds an `r`, so it counts as
"recursive", and `wl-smoke` is a target that is not a build folder.

**What to do.** Find `rm` as a program, using the command splitter (backlog 0834), not ` rm ` anywhere in the text.
Read its options only up to the end of its own part of the command, including separators glued to a word. Count as
recursive only `-r`, `-R`, `--recursive` and short-option groups made of `rm`'s own letters. Add the command above as a
test that finds nothing.

**Built, 21 December 2026.** `rm_calls` (`crates/av-record/src/tool_behavior.rs`) finds `rm` as the program of a part
of the command, read by 0834's `parts`, past `NAME=value` and words that pass the next on (`sudo`, `env`, `xargs`,
`nohup`, `time`, `exec`, `command`), or as what `find ... -exec` runs; `docker rm` and `podman rm` are not `rm`. Its
words end with its own part. `is_recursive_option` takes only `-r`, `-R`, `--recursive`, and groups of `rm`'s own
short options holding `r` or `R`. A redirection glued to a target (`data>/dev/null`) leaves the target. Tests:
`crates/av-record/src/tool_behavior_rm_tests.rs`, with the Watch Later command. `xargs rm -rf` with no target named
is not flagged, as before.
