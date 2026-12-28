# Changed lines in av-record's smaller files that no test noticed, from the first weekly run

**Status:** done, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to each file of `crates/av-record/src/` and ran
`av-record`'s tests after each. In the 11 files below, 44 changes survived: every test still passed. The files with
eight or more survivors each have an item of their own. Each line is the line and column, the change made there, and
the function it is in.

`asked.rs`, 6:

```
129:9: delete match arm RAN in said
272:5: replace read_for -> Seen with Default::default()
273:9: delete field not_read from struct Seen expression in read_for
285:8: delete ! in read_for
289:68: replace + with * in read_for
289:68: replace + with - in read_for
```

`task_word.rs`, 6:

```
61:5: replace write -> anyhow::Result<()> with Ok(())
81:5: replace read -> Vec<Word> with vec![]
84:8: delete ! in read
92:61: replace == with != in read
159:12: replace == with != in standing
165:38: replace == with != in standing
```

`whose_commit.rs`, 6:

```
88:39: replace match guard word.starts_with('-') with false in only_commit_moves
141:5: replace noted_for -> BTreeMap<String, String> with BTreeMap::from_iter([("xyzzy".into(), "xyzzy".into())])
141:5: replace noted_for -> BTreeMap<String, String> with BTreeMap::from_iter([("xyzzy".into(), String::new())])
141:5: replace noted_for -> BTreeMap<String, String> with BTreeMap::from_iter([(String::new(), "xyzzy".into())])
141:5: replace noted_for -> BTreeMap<String, String> with BTreeMap::from_iter([(String::new(), String::new())])
141:5: replace noted_for -> BTreeMap<String, String> with BTreeMap::new()
```

`kept_claims.rs`, 5:

```
70:5: replace read_for -> Option<Vec<Kept>> with None
70:5: replace read_for -> Option<Vec<Kept>> with Some(vec![])
71:8: delete ! in read_for
76:40: replace + with * in read_for
76:40: replace + with - in read_for
```

`proxy_seen.rs`, 5:

```
83:5: replace is_zero -> bool with true
161:46: replace + with * in read
161:46: replace + with - in read
351:5: replace read_for -> Seen with Default::default()
358:13: delete field not_read from struct Seen expression in read_for
```

`watcher.rs`, 4:

```
108:26: replace + with * in remote_note
108:26: replace + with - in remote_note
118:38: replace + with * in remote_note
118:38: replace + with - in remote_note
```

`weakened_tests.rs`, 4:

```
36:48: replace && with || in place_of
37:44: replace && with || in place_of
68:32: replace || with && in command_in
87:48: replace - with / in command_in
```

`outside_note.rs`, 3:

```
28:30: replace * with +
28:37: replace * with +
55:5: replace note with ()
```

`envelope.rs`, 2:

```
44:32: replace * with +
146:19: replace > with >= in text
```

`shell.rs`, 2:

```
194:62: replace || with && in parts
256:33: replace == with != in parts
```

`another_way.rs`, 1:

```
64:43: replace && with || in whole
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/<the file>`, and see that no test goes red. Then either write the test that does, in a sibling
test file, or say here why the change makes no difference. Start with the lines that decide what a record says of a
claim. The next weekly run shows what is left.

## Done, 28 December 2026 (cloud session funny-thompson)

Tests stand on every changed line this item names, in a sibling test file beside each of the eleven files, or in
`record_read_for_more_tests.rs` for the readers of a record. The switch for the note outside the app's folder is tried
in a test program of its own (`crates/av-record/tests/outside_note_on.rs`), since it is the whole process's. ADR-159,
"Later, 28 December 2026, the fifth", lists them.
