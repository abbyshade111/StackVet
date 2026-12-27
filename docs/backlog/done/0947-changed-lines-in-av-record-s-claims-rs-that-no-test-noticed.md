# Changed lines in av-record's claims.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-27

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

**Done,** 27 December 2026. The whole file was tried again with `cargo mutants` (27.1.0) against this crate's own
tests, before and after: 45 changes went unnoticed before, the same 45 as above, and 10 do now. 35 are held by new
tests, two of them after a small change to the code, and the 10 left make no difference, for one reason.

**The 10 that make no difference.** Each compares the place of one thing with the place of another that can never
be the same place, so "before" and "before or at" give the same answer:

- `hook_note`, and four in `stands` (the lines that read `*n < at`, and `*n < first`): a call's step in the
  transcript set against the claim's own step, or against another call's. Every step is one thing, a call or a claim,
  so no two share a number.
- `*n > after` in `stands`: a call the record has no line for, set against the test run it is looked for after, which
  is another call. Where `after` is 0, meaning "from the start", a call at step 0 never reaches this line: it is from
  before the record's first line of the session, and the lines above have already answered for it.
- `n > ran` in `stands`: a file write set against the test run, both from the same list, where the only entry at the
  run's own place is the run, and it is not a write.
- The two `> turn` in `stands`: a call's step set against the step where the person wrote, which is not a call.
- `c.to > fact.line` in `stands`: the line of the record where a turn ended, set against the line of a command or a
  file write, which is another line.

The next weekly run will list these ten again. No test can tell them apart.

**What holds the rest,** in `crates/av-record/src/`:

- `claims_edges_tests.rs`: what reads as a file's name and what does not, to the character; a command in backticks
  naming no file by the words inside it; each form of "did not change" with a sentence that has only half of it; a
  count of tests; a commit named after a quotation or a piece of code has ended; git's own options before its verb; a
  name with nothing in it; documentation under a `docs` folder; a record of exactly the most bytes read and one byte
  more refused; and the record found for an app's folder.
- `claims_stands_edges_tests.rs`: a file write the transcript does not place leaves "the tests pass" unchecked, and
  a failed one does not; a commit's note is read from the commit and not from a command after it.

**The code changed in three places, none of which changes what a report says.** `record_for` hands the place of the
record to `record_in`, so that the answer for a computer with no folder for records can be tried without taking
this one's home folder away. In `left_alone`, the word after "no" or "without" is worked out once and used twice,
where one of two identical sums could be changed with no effect. In `stands`, a check that a count was above zero,
made right after returning when it was zero, is gone.

**A helper is shared.** The tests that point `XDG_STATE_HOME` at a folder of their own now all take one lock,
`crates/av-record/src/state_home_for_tests.rs`, lifted out of `outside_note_tests.rs`, which uses it too.

**Not done.** Tried on Linux only. Whether the weekly run should keep a list of changes known to make no difference,
so that it stops listing them, is the owner's to say: it changes what that check covers (ADR-170).

