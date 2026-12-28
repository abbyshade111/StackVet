# Changed lines in av-record's transcript.rs that no test noticed, from the first weekly run

**Status:** claimed by cloud session funny-thompson, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/transcript.rs` and ran
`av-record`'s tests after each. 32 changes survived: every test still passed. Each line below is the line and column,
the change made there, and the function it is in.

```
50:37: replace * with +
50:44: replace * with +
160:5: replace is_zero -> bool with true
164:5: replace is_false -> bool with true
344:21: replace += with *= in read_as
351:30: replace += with *= in read_as
351:30: replace += with -= in read_as
360:33: replace && with || in read_as
360:48: replace >= with < in read_as
373:5: replace megabytes -> String with "xyzzy".into()
373:5: replace megabytes -> String with String::new()
387:21: replace > with >= in open
399:47: replace | with & in open
399:47: replace | with ^ in open
465:15: replace += with *= in next_line
524:60: replace || with && in helper_id_is_plain
531:9: replace || with && in note_helper
532:9: replace || with && in note_helper
558:27: replace || with && in note_turn
570:9: delete match arm Value::Array(blocks) in note_turn
571:13: delete ! in note_turn
687:32: replace && with || in take
687:69: replace && with || in take
687:92: replace < with <= in take
762:54: replace && with || in take
762:72: replace && with || in take
763:48: replace < with <= in take
821:49: replace && with || in take
821:75: replace < with <= in take
878:25: replace match guard !meta.is_dir() with false in helper_files
957:5: replace home -> Option<PathBuf> with None
957:5: replace home -> Option<PathBuf> with Some(Default::default())
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/transcript.rs`, and see that no test goes red. Then either write the test that does, in a sibling
test file, or say here why the change makes no difference. Start with the lines that decide what a record says of a
claim. The next weekly run shows what is left.
