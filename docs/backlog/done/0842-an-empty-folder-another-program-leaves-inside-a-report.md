# An empty folder another program leaves inside a report folder makes sv read the report as the app's code

**Status:** done, 1 January 2027

Found 19 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`; see
backlogs 0820 to 0840), using `sv`'s MCP image `904046d`. Checked against `main` at `133daaced` before filing. The
"Stackvet pipeline integration assessment" (cato) session suggested filing it.

**What happens.** `stackvet_write_report` wrote a report to `stackvet-report-mcp-904046d/` inside the app. Later in the
session the Claude Code desktop app left an empty `.claude/.cc-writes/` folder inside it. It did the same in `static/`
and `deploy/pi/`, each time the session's shell working folder moved into that folder. No file was inside any of them.
The next `stackvet_check` changed with no change to the app's code:

| | before | with the empty folder | after deleting it |
|---|---:|---:|---:|
| checked in part | 4 | 0 | 4 |
| not verified | 58 | 62 | 58 |
| "What was not examined" | 5 | 6 (adds "code written in html": no reader) | 5 |

So the report's own `report.html` was read as the app's code. With a page no rule could read, the four rules that had
checked V1.2.5, V1.3.2, V11.3.2 and V11.4.1 in part were no longer credited. This is the same effect the marker was
added to stop (the owner's first build, 26 September 2026, `REPORT_MARKER` in `crates/sv-scan/src/ecosystems.rs`). The
check's answer did not name the folder or say why it was now read. "Code written in html" was the only sign, so finding
the cause took a reading of sv's source.

**Why.** `marker_refused` (`crates/sv-scan/src/ecosystems.rs`, about line 1032) reads a folder carrying the marker as
the app's own unless `holds_only_report_files` holds. That function accepts only plain files with the names `sv`
writes, so any subfolder, empty or not, fails it. This is deliberate and right for files: a marker can be planted
anywhere, so a marked folder must not hide code (H6, `report_seal.rs` `holds_only_svs`, which also stops the report
being offered as proven). But an empty folder holds nothing to hide. Tools commonly drop one into whatever folder they
run in (editor and agent state folders), and nothing in the app's own work put it there.

**What to do.**
1. In `holds_only_report_files`, the one place both `marker_refused` and `is_sv_output` (which `holds_only_svs`
   asks) decide this, accept a subfolder that holds no files and no links at any depth. Keep refusing anything that holds a file or a link, whatever its name.
2. When a marked folder is read as the app's own, say so where it changes the result: in the check's "What was not
   examined" (and the text sections), name the folder and the first entry that is not sv's ("stackvet-report-x/ holds
   `.claude/notes.md`, which sv does not write, so the report in it was read as the app's code"). Say what to do:
   remove the entry, or write the report again to a clean folder.
3. Tests: a marked folder with an empty subfolder (skipped, as before); with a subfolder holding one file (read, and
   named); with a link (read). Also a check whose counts don't move when an empty folder appears in the report folder.

Not seen: whether `sv report` at a terminal, or the report resources the MCP server offers, said anything about the
folder while it was there. 0840 means some text-only sections of the check could not be read in this session.

**Parts 1 and 3 built, 21 December 2026.** `holds_only_report_files` (`crates/sv-scan/src/ecosystems.rs`) now accepts a
folder that holds no file and no link at any depth (looked at to 16 levels; a folder it cannot read, or deeper, is
taken to hold something). A file or a link anywhere inside, whatever its name, still makes the report the app's own.
`marker_refused` and `is_sv_output` both read it, so the seal's check of the folder follows. Tests:
`crates/sv-scan/tests/report_folder_empty_subfolder.rs` (an empty folder changes nothing; a file at depth is read and
the folder named in `refused_markers`; a link to a file or a folder is read). Part 2, naming the folder and its first
entry in the MCP check, is what remains; the terminal's file listing already names the folder.

**Part 2 built, 1 January 2027.** "What was not examined", in the report and in the check's answer, now starts with each
folder that looks like a report of `sv`'s and was read as the app's own code, and names up to three things in it that
`sv` does not write, what reading it can do to the rest of the report, and what to do. `sv check`'s own list names them
too. The reading that names them is the one that decides (`crates/sv-scan/src/ecosystems/not_svs.rs`), so the two cannot
disagree, and what is accepted in a report folder is as it was. The words are in `crates/sv-cli/src/read_as_the_app.rs`;
the decision is ADR-034, Later, 1 January 2027.

The words the MCP server gives when it refuses to hand over such a report still say only that the folder holds files
`sv` does not write: they are given outside the tags that mark the app's own text, and a file's name is the app's text.

Found on the way, and fixed here: the shape `stackvet_check` declares for a gap did not name two fields (`kind` and
`paths`) and one reason (`crashed`) that a gap can have, so the answer for an app with one symbolic link in it did not
have its declared shape (ADR-066, Later, 1 January 2027).

Tests: `crates/sv-scan/tests/report_folder_named_entries.rs`, `crates/sv-cli/tests/report_folder_named.rs` (the case this
was found in, start to finish, and code put behind a report's marker), and `crates/sv-cli/src/mcp/gap_shape_tests.rs`.
