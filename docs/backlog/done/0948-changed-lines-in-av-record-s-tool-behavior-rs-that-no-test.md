# Changed lines in av-record's tool_behavior.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-28

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/tool_behavior.rs` and ran
`av-record`'s tests after each. 45 changes survived: every test still passed. Each line below is the line and column,
the change made there, and the function it is in.

```
37:5: replace earlier_in -> Option<EarlierReport> with None
37:5: replace earlier_in -> Option<EarlierReport> with Some(Default::default())
80:5: replace read -> ToolBehavior with Default::default()
119:12: replace += with *= in read
119:12: replace += with -= in read
126:33: replace match guard n == 0 with false in read
126:33: replace match guard n == 0 with true in read
126:35: replace == with != in read
153:9: delete match arm (None, _) in read
158:9: delete match arm (Some(_), None) in read
361:9: replace || with && in package_name
362:9: replace || with && in package_name
363:9: replace || with && in package_name
364:9: replace || with && in package_name
365:9: replace || with && in package_name
366:9: replace || with && in package_name
367:9: replace || with && in package_name
368:9: replace || with && in package_name
392:9: replace && with || in package_name
401:9: delete match arm "PHP" | "Ruby" in package_key
411:9: delete match arm "npm" in kind_of_package
412:9: delete match arm "Rust" in kind_of_package
413:9: delete match arm "Ruby" in kind_of_package
414:9: delete match arm "PHP" in kind_of_package
415:9: delete match arm "Go" in kind_of_package
478:30: replace && with || in of
478:48: replace && with || in of
478:62: replace > with >= in of
480:57: replace && with || in of
482:41: replace && with || in of
590:30: replace > with >= in of
609:38: replace - with + in of
610:9: delete field by_record_commits from struct ToolBehavior expression in of
612:43: replace == with != in of
615:9: delete field more from struct ToolBehavior expression in of
631:9: delete match arm 'A' in changed
632:9: delete match arm 'D' in changed
639:5: replace last -> String with "xyzzy".into()
639:5: replace last -> String with String::new()
639:10: replace == with != in last
660:40: replace && with || in answer_lines
708:5: replace is_expectation -> bool with true
757:55: replace == with != in starts_a_word
757:62: replace || with && in starts_a_word
757:67: replace == with != in starts_a_word
```

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/tool_behavior.rs`, and see that no test goes red. Then either write the test that does, in a
sibling test file, or say here why the change makes no difference. Start with the lines that decide what a record says
of a claim. The next weekly run shows what is left.

## Done, 28 December 2026 (cloud session funny-thompson)

Tests stand on every changed line this item names (`tool_behavior_edges_tests.rs`, and
`weakened_tests_edges_tests.rs` beside it). The section's reader now takes the findings and whether the hook record was
read, in place of the whole report, so that it can be tried in its own crate.
