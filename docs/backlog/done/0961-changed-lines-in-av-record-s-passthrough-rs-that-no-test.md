# Changed lines in av-record's passthrough.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/passthrough.rs` and ran
`av-record`'s tests after each. 8 changes survived: every test still passed. Each line below is the line and column,
the change made there, and the function it is in.

```
24:31: replace * with +
24:38: replace * with +
28:5: replace folder -> Option<PathBuf> with None
28:5: replace folder -> Option<PathBuf> with Some(Default::default())
33:5: replace record_of -> Option<PathBuf> with None
33:5: replace record_of -> Option<PathBuf> with Some(Default::default())
85:9: delete match arm Value::Null in id_of
92:19: replace > with >= in parsed
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/passthrough.rs`, and see that no test goes red. Then either write the test that does, in a
sibling test file, or say here why the change makes no difference. Start with the lines that decide what a record says
of a claim. The next weekly run shows what is left.

## Done, 28 December 2026 (cloud session funny-thompson)

Seven of the eight changes are now noticed by a test, in `crates/av-record/src/passthrough_edges_tests.rs`: the
records are kept beside the hook's in a folder of their own, one file for each app named by a hash of its path;
and a line of exactly four megabytes is read and one byte more is not.

The eighth made no difference and could not: `id_of` had a case for `null` that the case after it already
covered. The two are now one, so there is nothing left to change, and a test holds that `null`, a list, and a
yes-or-no are no id.

**How it was checked.** The changed-lines run (`cargo mutants`, the tool behind the weekly run, ADR-170) over this
file and the three done with it (backlog 0957, 0959, 0960, 0961) left 35 changes unnoticed before and none after:
246 caught, 21 that do not compile. The record is ADR-159, "Later, 28 December 2026".

**Not done.** Tried on Linux only.
