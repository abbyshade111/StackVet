# Four files of the app's are still read by name without the plain-file reader

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** by reading, in the fourteenth weekly review of the decision records (0981), 28 December 2026. Not reproduced by running.

ADR-164 says a file of the app's opened by its name is read only when it is a plain file of at most 32 megabytes. Four
reads still go through `std::fs`: the notes file (`crates/sv-cli/src/lib.rs`, after `refuse_link`), `AGENTS.md` and
`CLAUDE.md` (`crates/sv-cli/src/main.rs`), and the settings, notes, and decisions files that `sv review` watches for a
change (`crates/sv-cli/src/review.rs`). `refuse_link` refuses a link and nothing else, so a named pipe called
`AGENTS.md` would make the command wait forever. Read all four through `sv_frameworks::plain`, with a test that plants
a pipe.
