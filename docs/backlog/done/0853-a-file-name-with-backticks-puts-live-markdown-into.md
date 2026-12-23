# A file name with backticks puts live Markdown into compliance.md's list of things to fix

**Status:** done, 23 December 2026

Found 23 December 2026 by the deep review of StackVet, ConfigVet, and AgentVet at the owner's word, checked against `main` at `a2d694c` and reproduced that day; the owner asked for the review's findings to be fixed in its order of priority. Written with its fix, not before: the repository is public, and `SECURITY.md` asks that a fault of this kind not be described in the open while it stands.

**What happens.** The list of things to fix at the top of compliance.md put each finding's file between two backticks after escaping it with `cell`. `cell` leaves a balanced pair of backticks alone, as a code span of the text's own; so a path with such a pair in it (a folder named ``x`![](https:`` and a file named ``p.png)`.py`` make one) had its own backticks pair with the two added, and what stood between the name's own was outside any code span: a live image or link in the owner's report, fetched from somebody else's server by whatever showed the page. security.md has used `code`, which picks a fence the name's backticks cannot close, since the review of 5 October 2026 (R13); this one line was missed.

**What to do.** `code` there too.

**Built, 23 December 2026.** `crates/sv-report/src/markdown.rs` writes the file with `code`. Test: `crates/sv-report/src/markdown_fix_list_path_tests.rs`, which reads the line as CommonMark would and fails when any part of the name is outside a code span; with the line put back as it was, it fails.
