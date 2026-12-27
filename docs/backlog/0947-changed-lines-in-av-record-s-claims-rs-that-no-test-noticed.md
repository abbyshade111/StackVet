# Changed lines in av-record's claims.rs that no test noticed, from the first weekly run

**Status:** claimed by cloud session funny-thompson, 2026-12-27

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/claims.rs` and ran `av-record`'s
tests after each. 45 changes survived: every test still passed. Each line below is the line and column, the change
made there, and the function it is in.

```
338:9: delete match arm '\u{201d}' in quoting
409:9: replace || with && in names_a_file
409:23: replace > with == in names_a_file
409:23: replace > with >= in names_a_file
410:9: replace || with && in names_a_file
411:9: replace || with && in names_a_file
412:9: replace || with && in names_a_file
413:9: replace || with && in names_a_file
427:13: replace && with || in names_a_file
428:13: replace && with || in names_a_file
462:23: delete ! in files_named
519:21: replace && with || in left_alone
519:29: replace > with >= in left_alone
531:13: replace && with || in left_alone
536:37: replace && with || in left_alone
538:44: replace + with * in left_alone
538:60: replace + with * in left_alone
542:64: replace < with <= in left_alone
547:28: replace && with || in left_alone
560:29: replace + with * in count_in
597:23: delete ! in commits_named
784:5: replace record_for -> Record with Default::default()
786:13: delete field checks from struct Record expression in record_for
790:13: delete field not_read from struct Record expression in record_for
813:53: replace + with * in record_at
813:53: replace + with - in record_at
818:27: replace > with == in record_at
818:27: replace > with >= in record_at
1002:27: replace match guard word.starts_with('-') with false in git_is_the_command
1015:26: replace || with && in same_file
1515:29: replace < with <= in hook_note
1522:18: replace match guard fact.runs.commit with true in hook_note
1528:34: replace match guard fact.runs.commit with true in hook_note
1667:9: delete match arm (Kind::TestsPass, Did::Wrote{failed, ..}) in stands
1687:81: replace < with <= in stands
1696:44: replace < with <= in stands
1696:80: replace < with <= in stands
1708:63: replace < with <= in stands
1708:74: replace > with >= in stands
1733:12: replace > with >= in stands
1802:36: replace > with >= in stands
1968:50: replace > with >= in stands
1990:71: replace > with >= in stands
2000:82: replace > with >= in stands
2133:45: replace || with && in is_documentation
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/claims.rs`, and see that no test goes red. Then either write the test that does, in a sibling
test file, or say here why the change makes no difference. Start with the lines that decide what a record says of a
claim. The next weekly run shows what is left.
