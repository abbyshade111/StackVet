# Changed lines in av-record's worth_a_look.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/worth_a_look.rs` and ran
`av-record`'s tests after each. 50 changes survived: every test still passed. Each line below is the line and column,
the change made there, and the function it is in.

```
86:39: replace && with || in Cmd::of
119:21: delete match arm "sudo" | "doas" in Cmd::of
125:21: delete match arm "env" in Cmd::of
127:21: delete match arm "nice" in Cmd::of
127:36: replace == with != in Cmd::of
128:21: delete match arm "timeout" in Cmd::of
160:25: replace match guard word.starts_with('-') with false in Cmd::git
160:53: replace += with *= in Cmd::git
160:53: replace += with -= in Cmd::git
161:58: replace + with * in Cmd::git
178:29: replace == with != in Cmd::script
178:62: replace && with || in Cmd::script
189:59: replace && with || in Cmd::removes
191:34: replace + with - in Cmd::removes
234:14: replace < with <= in read
236:33: replace + with * in read
252:38: replace + with * in runs_a_download
266:39: replace && with || in runs_a_download
270:13: replace && with || in runs_a_download
297:35: replace && with || in is_private
298:18: replace == with != in is_private
298:30: replace && with || in is_private
299:9: replace || with && in is_private
299:18: replace == with != in is_private
299:35: replace && with || in is_private
345:46: replace match guard option.starts_with("--") with true in sends_a_file
358:26: replace match guard word.starts_with("-d@") || word.starts_with("-T") && word.len() > 2 with false in sends_a_file
358:50: replace || with && in sends_a_file
358:90: replace > with < in sends_a_file
358:90: replace > with == in sends_a_file
358:90: replace > with >= in sends_a_file
374:28: replace > with >= in sends_a_file
374:32: replace && with || in sends_a_file
374:55: replace && with || in sends_a_file
400:9: replace || with && in container_with_the_computers_powers
410:38: replace match guard option.starts_with("--") with true in container_with_the_computers_powers
416:37: replace match guard value() == "host" with true in container_with_the_computers_powers
417:28: replace match guard value().eq_ignore_ascii_case("all") with true in container_with_the_computers_powers
458:51: replace > with >= in of
467:26: replace == with != in of
479:38: replace && with || in of
488:13: replace || with && in of
488:34: replace == with != in of
488:48: replace || with && in of
489:17: replace && with || in of
489:37: replace == with != in of
489:50: replace || with && in of
498:13: replace && with || in of
517:31: replace match guard kept.len() < word.len() with true in of
517:42: replace < with <= in of
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/worth_a_look.rs`, and see that no test goes red. Then either write the test that does, in a
sibling test file, or say here why the change makes no difference. Start with the lines that decide what a record says
of a claim. The next weekly run shows what is left.

## Done, 28 December 2026 (cloud session funny-thompson)

Tests stand on every changed line this item names (`worth_a_look_edges_tests.rs`). Writing them found three wrong
readings, fixed here: `wget -T 10` was listed as a file sent out, `sh -ce "…"` hid the script it runs, and
`docker run -v=/:/host` was not listed. ADR-131, "Later, 28 December 2026, the second", says what is still not read.
