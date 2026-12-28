# Changed lines in av-record's kept_against.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/kept_against.rs` and ran
`av-record`'s tests after each. 9 changes survived: every test still passed. Each line below is the line and column,
the change made there, and the function it is in.

```
271:43: replace && with || in of
271:60: delete ! in of
271:80: replace && with || in of
271:85: replace == with != in of
356:5: replace read_for -> Option<Seen> with None
356:5: replace read_for -> Option<Seen> with Some(Default::default())
357:8: delete ! in read_for
362:40: replace + with * in read_for
362:40: replace + with - in read_for
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/kept_against.rs`, and see that no test goes red. Then either write the test that does, in a
sibling test file, or say here why the change makes no difference. Start with the lines that decide what a record says
of a claim. The next weekly run shows what is left.

## Done, 28 December 2026 (cloud session funny-thompson)

All nine changes are now noticed by a test.

- `crates/av-record/src/kept_against_not_changed_tests.rs`: a message and the turn's end that repeats it are one
  saying that a file was not changed; the pieces of one message are one saying and two messages are two; a message
  with no id is tied to no other; another kind of claim in the same turn is not this one said before; and a command
  between two sayings makes the second a new one.
- `crates/av-record/src/record_read_for_tests.rs` (shared with backlog 0957): the five changes in reading the
  record from where it is kept.

**How it was checked.** The changed-lines run (`cargo mutants`, the tool behind the weekly run, ADR-170) over this
file and the three done with it (backlog 0957, 0959, 0960, 0961) left 35 changes unnoticed before and none after:
246 caught, 21 that do not compile. The record is ADR-159, "Later, 28 December 2026".

**Not done.** Tried on Linux only.
