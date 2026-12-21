# av reads words inside quotes, heredocs and 2>&1 as programs started

**Status:** done, 21 December 2026

Found 19 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`; see
backlogs 0820 to 0833), reading the owner's `av report` with the hook record, the pass-through's record and the
transcript, using Homebrew's `av` 0.4.0 (`f5cbf90`) and `sv`'s MCP image `904046d`. Checked against `main` at
`2585a83e8` before filing.

**What happens.** Of the report's 57 lines under "outside what the task file allows", most name programs that never
ran. `1` was "started" six times, from `2>&1`. The words `render_template("setup.html",`, `print(flask.__version__,`,
`this`, `it`, `*Excessive`, `the`, `=`, `credits` and `DL` were "started" too: they are lines inside a heredoc or a
`python3 -c '...'` script. A person reading the list has to sift these out to find the real gaps in their envelope
(here `python3`, `ls`, `grep`, `sed` and the like, which were worth seeing).

**Why.** `programs()` in `crates/av-record/src/held.rs` (about line 132) splits a command on `&`, `|`, `;` and `\n`
wherever they fall, without regard to quotes, heredocs or redirections. `2>&1` splits into `2>` and `1`, and each line
of a quoted script or heredoc body becomes a "command" whose first word is a "program".

**What to do.** Read `N>&M`, `>&`, `&>` and `|&` as redirections, not separators. Skip what is inside single and
double quotes, and the body of a heredoc (from `<<WORD` to the line `WORD`). Where a quoted script is skipped, say so
once, as the report already does for what a started program goes on to do. Add the commands above as tests.

**Built, 21 December 2026.** `parts` (`crates/av-record/src/held.rs`) splits a command as a shell runs it: at `&&`,
`||`, `;`, `|`, `|&`, `&`, and the end of a line, but never inside quotes, never at a redirection (`2>&1`, `>&2`, `&>`,
`<&`), and never inside a heredoc's body, which is left out whole. `programs` reads the first word of each part, so the
lines of a quoted script or a heredoc are no longer "started". The report already says that what a quoted script does
is not seen, so no new line was added for it. Tests: `crates/av-record/src/held_parts_tests.rs`, with the commands of
the Watch Later report. `parts` is public, ready for 0836's reading of `rm`.
