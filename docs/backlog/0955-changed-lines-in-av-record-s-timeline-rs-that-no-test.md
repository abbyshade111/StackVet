# Changed lines in av-record's timeline.rs that no test noticed, from the first weekly run

**Status:** claimed by cloud session funny-thompson, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/timeline.rs` and ran `av-record`'s
tests after each. 17 changes survived: every test still passed. Each line below is the line and column, the change
made there, and the function it is in.

```
45:9: replace From::said -> &'static str with ""
45:9: replace From::said -> &'static str with "xyzzy"
83:9: replace Tier::said -> &'static str with ""
83:9: replace Tier::said -> &'static str with "xyzzy"
424:13: delete match arm From::Proxy in of_sources
432:21: replace == with != in of_sources
433:43: replace == with != in of_sources
434:25: replace += with *= in of_sources
509:5: replace bytes_of -> Result<Vec<u8>, String> with Ok(vec![0])
509:5: replace bytes_of -> Result<Vec<u8>, String> with Ok(vec![1])
509:5: replace bytes_of -> Result<Vec<u8>, String> with Ok(vec![])
510:8: delete ! in bytes_of
515:41: replace + with * in bytes_of
515:41: replace + with - in bytes_of
517:27: replace > with == in bytes_of
517:27: replace > with >= in bytes_of
536:5: replace read_for -> Timeline with Default::default()
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/timeline.rs`, and see that no test goes red. Then either write the test that does, in a sibling
test file, or say here why the change makes no difference. Start with the lines that decide what a record says of a
claim. The next weekly run shows what is left.
