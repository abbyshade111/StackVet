# Changed lines in av-record's groups.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/groups.rs` and ran `av-record`'s
tests after each. 30 changes survived: every test still passed. Each line below is the line and column, the change
made there, and the function it is in.

```
38:9: replace Group::label -> &'static str with ""
38:9: replace Group::label -> &'static str with "xyzzy"
63:9: replace Verdict::label -> &'static str with ""
63:9: replace Verdict::label -> &'static str with "xyzzy"
465:5: replace from_of -> &'static str with ""
465:5: replace from_of -> &'static str with "xyzzy"
746:64: replace == with != in as_owner
747:47: replace += with *= in as_owner
747:47: replace += with -= in as_owner
807:5: replace owners_own -> bool with false
810:28: replace == with != in owners_own
810:38: replace && with || in owners_own
810:48: replace == with != in owners_own
815:37: replace && with || in owners_own
825:28: replace == with != in owners_own
825:36: replace && with || in owners_own
825:53: replace == with != in owners_own
827:13: replace > with < in owners_own
827:13: replace > with == in owners_own
827:13: replace > with >= in owners_own
827:17: replace && with || in owners_own
827:26: replace <= with > in owners_own
832:5: replace seal_start -> Option<&str> with None
832:5: replace seal_start -> Option<&str> with Some("")
832:5: replace seal_start -> Option<&str> with Some("xyzzy")
833:19: replace != with == in seal_start
838:18: replace >= with < in seal_start
935:65: replace + with * in again_after_no
1037:29: replace > with >= in again_after_no
1049:32: replace > with >= in again_after_no
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/groups.rs`, and see that no test goes red. Then either write the test that does, in a sibling
test file, or say here why the change makes no difference. Start with the lines that decide what a record says of a
claim. The next weekly run shows what is left.

## Done, 28 December 2026 (cloud session funny-thompson)

Every change is now noticed by a test, in `crates/av-record/src/groups_edges_tests.rs`: each group, verdict, and
record in its own words; which lines in the owner's name are on an entry the owner sealed; and nothing said of a count
that is none. Built to pass for the owner's and turned away: one seal on two entries, a seal that holds in another file
or commit, and a line that only stands beside sealed ones.

**How it was checked.** `cargo mutants` over the functions this item and the two done with it name (backlog 0949, 0950,
and 0951): 285 changes, 274 caught, 10 that do not compile, and 1 that makes no difference (0949 says which). The record is ADR-159, "Later, 28 December 2026, the fourth".

**Not done.** Tried on Linux only.
