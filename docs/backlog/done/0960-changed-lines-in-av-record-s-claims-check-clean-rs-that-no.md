# Changed lines in av-record's claims_check_clean.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/claims_check_clean.rs` and ran
`av-record`'s tests after each. 8 changes survived: every test still passed. Each line below is the line and column,
the change made there, and the function it is in.

```
125:9: replace || with && in put_off
188:21: replace && with || in said
201:42: replace > with >= in said
201:58: replace < with <= in said
216:13: replace && with || in second
221:5: replace runs_sv_check -> bool with true
224:13: replace && with || in runs_sv_check
224:61: replace || with && in runs_sv_check
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/claims_check_clean.rs`, and see that no test goes red. Then either write the test that does, in a
sibling test file, or say here why the change makes no difference. Start with the lines that decide what a record says
of a claim. The next weekly run shows what is left.

## Done, 28 December 2026 (cloud session funny-thompson)

All eight changes are now noticed by a test, in `crates/av-record/src/claims_check_clean_edges_tests.rs`: which
words put the claim off, and that the claim's own words ("no", "nothing", "none", "check") do not; "clean" saying
it only as how the check came out, never after "a" or "the" and never before a word it describes; four words and
no more between the check's name and "clean", in either order; a time compared only when it is to the second and
in UTC; and `sv check` as a command being the program `sv` and then `check` (`sv report`, `cargo check`, and
`ls -la` are not).

**How it was checked.** The changed-lines run (`cargo mutants`, the tool behind the weekly run, ADR-170) over this
file and the three done with it (backlog 0957, 0959, 0960, 0961) left 35 changes unnoticed before and none after:
246 caught, 21 that do not compile. The record is ADR-159, "Later, 28 December 2026".

**Not done.** Tried on Linux only.
