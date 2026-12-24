# The list of commands worth a look reads a command as one line of text

**Status:** partly done: fold held::parts, which the check of [may] run reads, into shell::parts; the list of commands worth a look is moved (24 December 2026)

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 6). The owner's word
was to fix what the review found in its order; this one is filed, not built, because moving it changes what the list
catches, which wants thought of its own.

**What happens.** `tool_behavior::risky` in `av-record` looks for words such as ` git reset --hard` anywhere in a
command, so a commit message that holds those words is listed as a hard reset, and `curl … | sh` is found by cutting
the line at its last `|`. Every other reader of a command now goes through `shell::parts` (backlog 0914), which knows
quotes. Two quote-aware readers also remain: `held::parts`, which knows heredocs and redirections, and `shell::parts`,
which knows what joins commands and what runs inside `$( )`.

**What to do.** Read `risky` from `shell::parts`, and decide on purpose what to do with a script handed to `sh -c` or
`bash -c` in quotes: the text reading finds it today, and a quote-aware reading would not unless it reads that one
word as a command line of its own. Then fold `held::parts` into `shell::parts`, heredocs included, and take the two
lines off the list in `crates/av-record/tests/one_shell_reader.rs`.

**Built in part,** 24 December 2026 (ADR-131 and ADR-159, Later, of that day). The list of commands worth a look is
read through `shell::parts`, in `crates/av-record/src/worth_a_look.rs`: quoted words are text, a script handed to
`bash -c` or `eval` in quotes is read as a command line of its own (two levels), and `shell::parts` leaves a heredoc's
body out, for every reader that uses it. The earlier tests of the list pass unchanged. With the guards broken on
purpose (the heredoc's body read, no script read, and nine of the readings turned off), 13 tests fail.

**What remains.** `held::parts` and `held::programs`, which the check of `[may] run` reads, are as they were: a second
quote-aware reader. Moving them means a command inside `$( )` is seen where it was not, which changes what that check
lists, so it wants its own look.
