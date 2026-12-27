# Changed lines in av-record's held.rs that no test noticed, from the first weekly run

**Status:** claimed by cloud session funny-thompson, 2026-12-27

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/held.rs` and ran `av-record`'s
tests after each. 15 changes survived: every test still passed. Each line below is the line and column, the change
made there, and the function it is in.

```
35:9: replace Group::label -> &'static str with ""
35:9: replace Group::label -> &'static str with "xyzzy"
167:20: replace match guard next == Some('<') && chars.get(i + 2) != Some(&'<') with true in parts
167:38: replace && with || in parts
167:53: replace + with * in parts
167:53: replace + with - in parts
174:62: replace || with && in parts
175:23: replace += with -= in parts
197:32: replace + with * in parts
197:32: replace + with - in parts
243:30: replace == with != in parts
303:13: replace && with || in is_assignment
303:68: replace == with != in is_assignment
304:13: replace && with || in is_assignment
320:9: delete match arm 'D' in changed
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/held.rs`, and see that no test goes red. Then either write the test that does, in a sibling test
file, or say here why the change makes no difference. Start with the lines that decide what a record says of a claim.
The next weekly run shows what is left.
