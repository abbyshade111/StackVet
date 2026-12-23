# cv and av write their reports through a link somebody left in the report folder

**Status:** done, 23 December 2026

Found 23 December 2026 by the deep review of StackVet, ConfigVet, and AgentVet at the owner's word, checked against `main` at `a2d694c` and reproduced that day; the owner asked for the review's findings to be fixed in its order of priority. Written with its fix, not before: the repository is public, and `SECURITY.md` asks that a fault of this kind not be described in the open while it stands.

**What happens.** `sv` writes each file of a report to a new file beside it and renames that into place, so a link waiting at the file's name is replaced and never followed (backlog 0091, ADR-041). `cv check` and `av report` did not: each wrote with a plain write, which follows a link. A folder somebody else prepared, holding `cv-report/security.md` as a link to a file of the owner's elsewhere, had that file overwritten with the report when the owner ran `cv check` there. A report folder that was itself a link was written through as well.

**What to do.** One writer, `sv`'s, for all three tools.

**Built, 23 December 2026.** `sv_check::report_seal` now holds the writer (`write_without_following`), the check on the report folder (`folder_for_report`: a link is refused, a folder holding files the tool did not write is refused, a leftover half-written file is cleared), and `remove_earlier`; `sv`, `cv`, and `av` all write through it, their seal's marker included (ADR-034, ADR-157, and ADR-159, Later, 23 December 2026). Tests: `crates/cv-cli/tests/report_links.rs` and `crates/av-cli/src/written_links_tests.rs`. With the writer made a plain write again, the link tests of both fail.
