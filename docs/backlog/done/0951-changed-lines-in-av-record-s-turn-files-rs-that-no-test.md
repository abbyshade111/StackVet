# Changed lines in av-record's turn_files.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/turn_files.rs` and ran
`av-record`'s tests after each. 25 changes survived: every test still passed. Each line below is the line and column,
the change made there, and the function it is in.

```
39:33: replace * with +
39:40: replace * with +
48:27: replace * with +
48:27: replace * with /
51:26: replace * with +
51:33: replace * with +
55:69: replace * with +
55:74: replace * with +
55:74: replace * with /
55:79: replace * with +
55:79: replace * with /
91:21: replace match guard meta.is_file() with true in contents
109:22: replace < with <= in of_file
119:19: replace < with <= in of_file
119:19: replace < with == in of_file
119:19: replace < with > in of_file
228:37: replace && with || in clear_stale
239:44: replace > with >= in clear_stale
294:43: replace + with * in end
294:43: replace + with - in end
304:18: replace match guard n as u64 <= MOST_NOTE with true in end
339:22: replace > with >= in end
342:13: replace > with >= in end
426:13: delete match arm TOO_MANY in Compared::why_not
428:13: delete match arm NO_START in Compared::why_not
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/turn_files.rs`, and see that no test goes red. Then either write the test that does, in a sibling
test file, or say here why the change makes no difference. Start with the lines that decide what a record says of a
claim. The next weekly run shows what is left.

## Done, 28 December 2026 (cloud session funny-thompson)

Every change is now noticed by a test, in `crates/av-record/src/turn_files_edges_tests.rs`: a change past the first
piece of a file, a note at its limit and one byte past it, which old notes are cleared, a line that says nothing of more
files or of any gone when there are none, and each reason a turn was not compared in its own words.

Two comparisons in the reader of a file's pieces could make no difference to a fingerprint, and are gone.

**How it was checked.** `cargo mutants` over the functions this item and the two done with it name (backlog 0949, 0950,
and 0951): 285 changes, 274 caught, 10 that do not compile, and 1 that makes no difference (0949 says which). The record is ADR-159, "Later, 28 December 2026, the fourth".

**Not done.** Tried on Linux only.
