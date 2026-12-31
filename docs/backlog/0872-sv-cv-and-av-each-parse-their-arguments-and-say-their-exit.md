# sv, cv, and av each parse their arguments, and say their exit codes, in their own way

**Status:** claimed by user-and-rmf, 30 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 5). The owner's word
was to fix what the review found in its order; this one is filed, not built, because it changes every command's front
door and wants a pull request of its own.

**What happens.** None of the three uses a library for its command line, and each wrote its own rules: what an unknown
flag does, whether `--flag=value` is read, what `--help` prints. Exit codes and the macro that cleans output are also
written three times. The sealed report writer was the fourth such copy until backlog 0851 made it one.

**What to do.** One small helper that reads a table of flags (name, whether it takes a value, its help line) and gives
each program the same behavior for unknown flags, `=`, and `--`; and one place for the exit codes the three share.

**Tried on 30 December 2026, before building,** with all three programs built from `main` at `3bfcb8047`, on every command that
takes options. An option a program does not know is already refused by all three, with status 3. What was found:

1. `cv check --fail-on attention --fail-on not-assessed` ends with 0 on an app with unsafe settings: the second takes
   the first one's place, and nothing says so. `sv` counts both. A pipeline set up that way is green whatever is found.
2. Any other option given twice (`--out`, `--baseline`, `--advisories`) keeps the last without a word in `sv` and `cv`.
   `av report` refuses it.
3. `--fail-on=attention` is refused by all three, and `cv` does not take `attention,not-assessed`, which `sv` does.
4. `cv export` ends with 1 where `sv export` ends with 3 for the same thing, a report it cannot show it wrote.
5. After a mistyped option `av` prints 61 lines and `cv` 30, with what was wrong at the top. `cv nope` and `av nope` do
   not say what was wrong at all.
