# Changed lines in av-record's marks.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-27

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/marks.rs` and ran `av-record`'s
tests after each. 10 changes survived: every test still passed. Each line below is the line and column, the change
made there, and the function it is in.

```
99:33: replace + with * in Seen::nothing
99:50: replace + with * in Seen::nothing
99:67: replace + with * in Seen::nothing
99:67: replace + with - in Seen::nothing
144:29: replace += with *= in set_against_files
144:29: replace += with -= in set_against_files
145:29: replace += with *= in set_against_files
145:29: replace += with -= in set_against_files
146:28: replace += with *= in set_against_files
146:28: replace += with -= in set_against_files
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/marks.rs`, and see that no test goes red. Then either write the test that does, in a sibling test
file, or say here why the change makes no difference. Start with the lines that decide what a record says of a claim.
The next weekly run shows what is left.

**Done,** 27 December 2026. All ten lines are now noticed by `crates/av-record/src/marks_counts_tests.rs`: each count
of marks that could not be read is, alone and with another, something to say (`Seen::nothing`), and the counts of a
session's file and of its helpers' files are added together (`set_against_files`). Tried again with `cargo mutants`
(27.1.0) against this crate's own tests: all 26 changes it makes to those two functions turn a test red.
