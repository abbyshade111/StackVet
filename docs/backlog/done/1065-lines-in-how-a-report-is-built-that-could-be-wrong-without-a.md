# Lines in how a report is built that could be wrong without a test going red

**Status:** done, 2026-12-31

**Found,** by the trial for backlog 0972 on 30 December 2026: `cargo mutants` 27.1.0 on the Mac made each of the 590
changes in `crates/sv-report/src/lib.rs`, with `sv-report`'s own tests, in 54 minutes. 427 were caught, 42 do not
compile, and these 121 were missed. None is in `status_of`.

**What a line here means.** The one change named was made, every test of `sv-report` still passed, and so that line could
be wrong without one going red. It is evidence that a test is missing, not that the code is wrong. **`sv-cli`'s tests were
not tried,** and many of them write a whole report, so some of these are likely held there; the weekly run asks
`sv-report`'s own tests alone and will list them all the same.

**Read these first,** since each could make a report say something untrue rather than only word it badly:

- **Whose word a credit rests on:** `RequirementLine::confirmed_only`, `rests_on_whom`, and `whose_word`, and
  `credit_from_whom` (lines 226 to 390). Changed, an answer the AI coding tool gave and somebody confirmed can read as the
  owner's own.
- **What was there before:** `Report::in_baseline`, `baseline_note`, and `baseline_line` (lines 2798 to 2824). `--fail-on`
  asks this function which findings to leave out (`crates/sv-cli/src/main.rs`), so a new finding called an old one would
  not stop a build.
- **A risk accepted for now:** `accepted_among` (lines 2960 to 2965), which matches an acceptance to a finding by verdict,
  fingerprint, and rule.
- **`build` itself, 8 lines:** a check counted twice beside a requirement (3381 to 3383), a false alarm named as what kept
  a check from counting (3449), the order of the tests to write (3534), and a gap's words made safe to print on one line
  (3839 and 3840).

The rest are mostly the words of one line or another, a plural, or a number on its edge. Some will make no difference; say
so for those, and leave them.

**The 121 lines:**

    crates/sv-report/src/lib.rs:226:9: replace RequirementLine::confirmed_only -> bool with false
    crates/sv-report/src/lib.rs:258:71: replace match guard self.confirmed_only() with false in RequirementLine::rests_on_whom
    crates/sv-report/src/lib.rs:297:13: delete match arm (Status::Attested | Status::ByHand | Status::Documented, true) in RequirementLine::whose_word
    crates/sv-report/src/lib.rs:300:13: delete match arm (Status::Attested, false) in RequirementLine::whose_word
    crates/sv-report/src/lib.rs:301:13: delete match arm (Status::ByHand, false) in RequirementLine::whose_word
    crates/sv-report/src/lib.rs:383:9: delete match arm Tier::Attested in credit_from_whom
    crates/sv-report/src/lib.rs:384:9: delete match arm Tier::ByHand in credit_from_whom
    crates/sv-report/src/lib.rs:385:9: delete match arm Tier::Documented in credit_from_whom
    crates/sv-report/src/lib.rs:384:34: replace == with != in credit_from_whom
    crates/sv-report/src/lib.rs:385:38: replace == with != in credit_from_whom
    crates/sv-report/src/lib.rs:390:14: replace match guard confirmed with false in credit_from_whom
    crates/sv-report/src/lib.rs:412:9: replace ExcludedRequirement::rests_on_words -> &'static str with ""
    crates/sv-report/src/lib.rs:412:9: replace ExcludedRequirement::rests_on_words -> &'static str with "xyzzy"
    crates/sv-report/src/lib.rs:412:26: replace == with != in ExcludedRequirement::rests_on_words
    crates/sv-report/src/lib.rs:530:17: delete match arm Some(true) in mark_defaulted
    crates/sv-report/src/lib.rs:579:9: replace ClaimLine::defaulted -> bool with true
    crates/sv-report/src/lib.rs:579:9: replace ClaimLine::defaulted -> bool with false
    crates/sv-report/src/lib.rs:579:17: replace == with != in ClaimLine::defaulted
    crates/sv-report/src/lib.rs:744:5: replace advisories_line -> Option<String> with None
    crates/sv-report/src/lib.rs:744:5: replace advisories_line -> Option<String> with Some(String::new())
    crates/sv-report/src/lib.rs:744:5: replace advisories_line -> Option<String> with Some("xyzzy".into())
    crates/sv-report/src/lib.rs:952:21: replace > with >= in lede
    crates/sv-report/src/lib.rs:960:13: replace > with >= in lede
    crates/sv-report/src/lib.rs:1016:9: replace AiProcess::count -> usize with 1
    crates/sv-report/src/lib.rs:1031:18: replace > with >= in AiProcess::summary
    crates/sv-report/src/lib.rs:1041:18: replace > with >= in AiProcess::summary
    crates/sv-report/src/lib.rs:1050:20: replace > with >= in AiProcess::summary
    crates/sv-report/src/lib.rs:1056:32: replace > with >= in AiProcess::summary
    crates/sv-report/src/lib.rs:1068:30: replace > with == in AiProcess::summary
    crates/sv-report/src/lib.rs:1068:30: replace > with < in AiProcess::summary
    crates/sv-report/src/lib.rs:1068:30: replace > with >= in AiProcess::summary
    crates/sv-report/src/lib.rs:1081:9: replace AiProcess::route_text -> &'static str with ""
    crates/sv-report/src/lib.rs:1081:9: replace AiProcess::route_text -> &'static str with "xyzzy"
    crates/sv-report/src/lib.rs:1085:13: delete match arm "rules-given" in AiProcess::route_text
    crates/sv-report/src/lib.rs:1086:13: delete match arm "your-decision" in AiProcess::route_text
    crates/sv-report/src/lib.rs:1082:30: replace match guard report.fetched.is_some() with true in AiProcess::route_text
    crates/sv-report/src/lib.rs:1082:30: replace match guard report.fetched.is_some() with false in AiProcess::route_text
    crates/sv-report/src/lib.rs:1107:9: replace MadeBy::describe -> String with String::new()
    crates/sv-report/src/lib.rs:1107:9: replace MadeBy::describe -> String with "xyzzy".into()
    crates/sv-report/src/lib.rs:1108:28: replace match guard self.commit.chars().all(|c| c.is_ascii_hexdigit()) with true in MadeBy::describe
    crates/sv-report/src/lib.rs:1108:28: replace match guard self.commit.chars().all(|c| c.is_ascii_hexdigit()) with false in MadeBy::describe
    crates/sv-report/src/lib.rs:1183:9: replace RunRecord::describe -> String with String::new()
    crates/sv-report/src/lib.rs:1183:9: replace RunRecord::describe -> String with "xyzzy".into()
    crates/sv-report/src/lib.rs:1198:9: replace && with || in utc_for_a_person
    crates/sv-report/src/lib.rs:1591:63: replace || with && in could_settle
    crates/sv-report/src/lib.rs:1591:56: replace == with != in could_settle
    crates/sv-report/src/lib.rs:1598:36: replace != with == in could_settle
    crates/sv-report/src/lib.rs:1655:43: replace || with && in could_settle_note
    crates/sv-report/src/lib.rs:1668:5: replace could_settle_kinds -> String with String::new()
    crates/sv-report/src/lib.rs:1668:5: replace could_settle_kinds -> String with "xyzzy".into()
    crates/sv-report/src/lib.rs:1672:17: delete match arm "static" in could_settle_kinds
    crates/sv-report/src/lib.rs:1673:17: delete match arm "running" in could_settle_kinds
    crates/sv-report/src/lib.rs:1674:17: delete match arm "signed-in" in could_settle_kinds
    crates/sv-report/src/lib.rs:1677:17: delete match arm "tools" in could_settle_kinds
    crates/sv-report/src/lib.rs:1678:17: delete match arm "production" in could_settle_kinds
    crates/sv-report/src/lib.rs:1679:17: delete match arm "advisories" in could_settle_kinds
    crates/sv-report/src/lib.rs:1701:15: replace && with || in plain_note
    crates/sv-report/src/lib.rs:1701:11: replace > with >= in plain_note
    crates/sv-report/src/lib.rs:1701:23: replace < with <= in plain_note
    crates/sv-report/src/lib.rs:1807:21: delete match arm "could-not-write" in RunStatus::line
    crates/sv-report/src/lib.rs:1875:76: replace || with && in written_out
    crates/sv-report/src/lib.rs:1875:62: replace && with || in written_out
    crates/sv-report/src/lib.rs:1875:49: replace && with || in written_out
    crates/sv-report/src/lib.rs:1875:54: replace != with == in written_out
    crates/sv-report/src/lib.rs:1875:67: replace != with == in written_out
    crates/sv-report/src/lib.rs:1876:8: delete ! in written_out
    crates/sv-report/src/lib.rs:2002:83: replace || with && in apart_named
    crates/sv-report/src/lib.rs:2002:71: replace || with && in apart_named
    crates/sv-report/src/lib.rs:2101:32: replace match guard ran && !t.program.is_empty() && &t.program != name with false in outside_tools
    crates/sv-report/src/lib.rs:2101:39: delete ! in outside_tools
    crates/sv-report/src/lib.rs:2134:5: replace rules_read -> String with String::new()
    crates/sv-report/src/lib.rs:2134:5: replace rules_read -> String with "xyzzy".into()
    crates/sv-report/src/lib.rs:2175:45: replace && with || in no_outside_tool_ran
    crates/sv-report/src/lib.rs:2250:5: replace pdf_line -> String with String::new()
    crates/sv-report/src/lib.rs:2250:5: replace pdf_line -> String with "xyzzy".into()
    crates/sv-report/src/lib.rs:2373:49: replace == with != in what_was_seen
    crates/sv-report/src/lib.rs:2408:37: replace > with >= in exchange_line
    crates/sv-report/src/lib.rs:2434:19: replace > with >= in reading_line
    crates/sv-report/src/lib.rs:2495:9: replace || with && in about_a_secret
    crates/sv-report/src/lib.rs:2494:9: replace || with && in about_a_secret
    crates/sv-report/src/lib.rs:2511:31: replace += with -= in split_low
    crates/sv-report/src/lib.rs:2511:31: replace += with *= in split_low
    crates/sv-report/src/lib.rs:2664:8: delete ! in notes_beside
    crates/sv-report/src/lib.rs:2688:5: replace language_name -> String with String::new()
    crates/sv-report/src/lib.rs:2688:5: replace language_name -> String with "xyzzy".into()
    crates/sv-report/src/lib.rs:2720:5: replace slowest_line -> Option<String> with None
    crates/sv-report/src/lib.rs:2720:5: replace slowest_line -> Option<String> with Some(String::new())
    crates/sv-report/src/lib.rs:2720:5: replace slowest_line -> Option<String> with Some("xyzzy".into())
    crates/sv-report/src/lib.rs:2798:9: replace Report::in_baseline -> bool with true
    crates/sv-report/src/lib.rs:2798:9: replace Report::in_baseline -> bool with false
    crates/sv-report/src/lib.rs:2800:56: replace && with || in Report::in_baseline
    crates/sv-report/src/lib.rs:2800:30: delete ! in Report::in_baseline
    crates/sv-report/src/lib.rs:2806:5: replace baseline_note -> Option<String> with None
    crates/sv-report/src/lib.rs:2806:5: replace baseline_note -> Option<String> with Some(String::new())
    crates/sv-report/src/lib.rs:2806:5: replace baseline_note -> Option<String> with Some("xyzzy".into())
    crates/sv-report/src/lib.rs:2818:5: replace baseline_line -> Option<String> with None
    crates/sv-report/src/lib.rs:2818:5: replace baseline_line -> Option<String> with Some(String::new())
    crates/sv-report/src/lib.rs:2818:5: replace baseline_line -> Option<String> with Some("xyzzy".into())
    crates/sv-report/src/lib.rs:2824:37: replace - with + in baseline_line
    crates/sv-report/src/lib.rs:2824:37: replace - with / in baseline_line
    crates/sv-report/src/lib.rs:2952:5: replace accepted_note -> Option<String> with None
    crates/sv-report/src/lib.rs:2960:5: replace accepted_among -> Option<String> with None
    crates/sv-report/src/lib.rs:2965:17: replace && with || in accepted_among
    crates/sv-report/src/lib.rs:2963:23: replace == with != in accepted_among
    crates/sv-report/src/lib.rs:2964:42: replace == with != in accepted_among
    crates/sv-report/src/lib.rs:2965:38: replace == with != in accepted_among
    crates/sv-report/src/lib.rs:2980:5: replace recorded -> String with String::new()
    crates/sv-report/src/lib.rs:2980:5: replace recorded -> String with "xyzzy".into()
    crates/sv-report/src/lib.rs:3063:5: replace false_alarm_lines -> Vec<String> with vec![String::new()]
    crates/sv-report/src/lib.rs:3063:5: replace false_alarm_lines -> Vec<String> with vec!["xyzzy".into()]
    crates/sv-report/src/lib.rs:3068:5: replace false_alarms_said -> Vec<String> with vec![String::new()]
    crates/sv-report/src/lib.rs:3068:5: replace false_alarms_said -> Vec<String> with vec!["xyzzy".into()]
    crates/sv-report/src/lib.rs:3070:31: replace == with != in false_alarms_said
    crates/sv-report/src/lib.rs:3381:21: replace && with || in build
    crates/sv-report/src/lib.rs:3381:64: replace == with != in build
    crates/sv-report/src/lib.rs:3382:62: replace == with != in build
    crates/sv-report/src/lib.rs:3383:61: replace == with != in build
    crates/sv-report/src/lib.rs:3449:13: replace && with || in build
    crates/sv-report/src/lib.rs:3534:41: delete ! in build
    crates/sv-report/src/lib.rs:3839:17: delete field what from struct Gap expression in build
    crates/sv-report/src/lib.rs:3840:17: delete field why from struct Gap expression in build

**What to do.** Try the list against `sv-cli`'s tests first, with a stated time limit (`--test-package sv-cli --timeout
600`: without one the tool reckons the limit from `sv-report`'s quick tests and calls slow ones caught, as the trial for
0971 showed). Then break each line by hand, and either write the test that goes red, in a sibling test file beside the
function, or say why the change makes no difference.

**Built,** 31 December 2026. Each of the 121 lines now has a test in `sv-report` that goes red when the line is changed;
none turned out to make no difference, and none of the lines was wrong. Every test passed on the code as it was, so
nothing about a report changes. The tests are in three new files beside the code (`set_aside_and_baseline_tests.rs`,
`build_lines_tests.rs`, and `said_exactly_tests.rs`) and in the eight sibling files that already held the function's
other tests.

**How it was checked.** `cargo mutants` 27.1.0 made each of the 121 changes again, with `sv-report`'s own tests: all
were caught. Then every other change it can make in `crates/sv-report/src/lib.rs`, 583 in all: 541 were caught, the
other 42 do not compile, and none was missed.

**Not done as asked, and why.** The list was not tried against `sv-cli`'s tests first. Each change would have built and
run a suite of many minutes, most of a day for the list, to learn which lines another crate already held; with a test
beside every one of them, the answer changes nothing, and the weekly run (ADR-170) asks `sv-report`'s own tests alone.
