# Changed lines in av-record's checkpoint.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/checkpoint.rs` and ran
`av-record`'s tests after each. 22 changes survived: every test still passed. Each line below is the line and column,
the change made there, and the function it is in.

```
48:9: replace Kind::named -> Option<Kind> with None
48:49: replace == with != in Kind::named
86:41: replace match guard lines > 0 with true in head
86:47: replace > with >= in head
97:47: replace match guard lines > 0 with false in head
97:47: replace match guard lines > 0 with true in head
97:53: replace > with < in head
97:53: replace > with == in head
97:53: replace > with >= in head
126:87: replace > with == in still_passes
126:87: replace > with >= in still_passes
126:96: replace + with * in still_passes
165:5: replace file_of -> Option<PathBuf> with None
165:5: replace file_of -> Option<PathBuf> with Some(Default::default())
187:5: replace write -> anyhow::Result<()> with Ok(())
208:5: replace read -> Vec<Checkpoint> with vec![]
211:8: delete ! in read
229:76: replace == with != in read
281:69: replace == with != in standing
286:72: replace == with != in standing
317:40: replace match guard checkpoint.over_change with false in standing
317:40: replace match guard checkpoint.over_change with true in standing
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/checkpoint.rs`, and see that no test goes red. Then either write the test that does, in a sibling
test file, or say here why the change makes no difference. Start with the lines that decide what a record says of a
claim. The next weekly run shows what is left.

## Done, 28 December 2026 (cloud session funny-thompson)

Every change is now noticed by a test, in `crates/av-record/src/checkpoint_kept_tests.rs`: a checkpoint of each
record read back as written, in order, and never through a link; a head for the hook's record; the last line signed
for, changed with its link kept, no longer passing; and an earlier checkpoint that no longer holds told until the
owner has signed knowing of a change.

Two of the lines could make no difference: guards asking whether a record's last link came with at least one line,
when a last link is there only because a line carries it. The guards are gone.

**How it was checked.** `cargo mutants` over the functions this item and the three done with it name (backlog
0952, 0953, 0954, and 0955): 160 changes, 154 caught, 6 that do not compile, none unnoticed. The record is ADR-159,
"Later, 28 December 2026, the third".

**Not done.** Tried on Linux only; the tests with a link in them are for Unix only.
