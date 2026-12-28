# Changed lines in av-record's build_loop.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/build_loop.rs` and ran
`av-record`'s tests after each. 23 changes survived: every test still passed. Each line below is the line and column,
the change made there, and the function it is in.

```
24:30: replace * with +
24:37: replace * with +
101:25: replace > with >= in fingerprints_of
143:19: replace && with || in is_file_key
239:31: replace > with >= in Line::parse
256:30: replace > with == in Line::parse
256:30: replace > with >= in Line::parse
277:35: replace > with >= in Line::parse
294:32: replace > with == in Line::parse
294:32: replace > with >= in Line::parse
390:5: replace key -> std::path::PathBuf with Default::default()
523:27: replace && with || in read
574:24: replace || with && in read_small
574:38: replace > with == in read_small
574:38: replace > with >= in read_small
611:21: replace match guard meta.is_file() with true in read_record
643:37: delete ! in settle
661:23: replace < with > in look_again
682:43: replace - with + in look_again
682:43: replace - with / in look_again
696:34: replace -= with += in look_again
696:34: replace -= with /= in look_again
721:32: replace + with * in read_at_most
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/build_loop.rs`, and see that no test goes red. Then either write the test that does, in a sibling
test file, or say here why the change makes no difference. Start with the lines that decide what a record says of a
claim. The next weekly run shows what is left.

## Done, 28 December 2026 (cloud session funny-thompson)

Every change is now noticed by a test, in `crates/av-record/src/build_loop/edges_tests.rs`: as many fingerprints,
placed findings, names, and sizes as a line may keep are kept, and one more name is not; a file's key is sixteen hex
characters; a record at its limit is read to the end of its last whole line; a call that could not be written is
counted for its own app only; a record behind a link is none; signs that `sv` was used are looked for only when the
record is on and holds no call; and a finding still found on its line under another fingerprint did not go.

**How it was checked.** `cargo mutants` over the functions this item and the three done with it name (backlog
0952, 0953, 0954, and 0955): 160 changes, 154 caught, 6 that do not compile, none unnoticed. The record is ADR-159,
"Later, 28 December 2026, the third".

**Not done.** Tried on Linux only; the tests with a link in them are for Unix only.
