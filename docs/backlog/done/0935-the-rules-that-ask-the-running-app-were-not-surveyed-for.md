# The rules that ask the running app were not surveyed for findings that share one fingerprint

**Status:** done, 2026-12-26

**Found,** 26 December 2026, while building backlog 0933 (ADR-168).

**What is not known.** A finding that is not on a line of code gets its fingerprint from its rule, its file, and
its title (`reads_code`, `crates/sv-check/src/finding.rs`; `crates/sv-check/src/review.rs`). Backlogs 0824 and 0933
fixed thirteen rules whose ids start `config.`, where two findings in one file had one title, so one `sv review`
verdict set both aside. The survey behind 0933 read the rules whose ids start `config.`, `sbom.`, `tests.`, and
`advisory.`. It did not read the ones whose ids start `probe.`, `live.`, `design.`, `hand.`, or `decisions.`. Their
findings all give one place ("the running app"), so two findings of one rule with one title would share a
fingerprint there too. Some of them already name the page they asked in the title; nobody has checked that all do.

Also left open by 0933: `advisory.` findings, which could share a fingerprint only if one package at one version is
listed twice in the bill of materials.

**What to do.** Read each of those rules for a place where it can report two things under one title. For each one
found, name the thing in the title with `naming` (`crates/sv-check/src/finding.rs`), and add a case to a test like
`crates/sv-check/tests/one_fingerprint_each.rs`. A verdict already given on such a rule stops matching, once
(ADR-168 says why that is right).

**What must not change.** A title names a thing, never a value that may hold a key.

**Done, 26 December 2026 (ADR-168, Later).** Three readers read all 237 places that build a finding whose id starts
`probe.`, `design.`, `hand.`, or `decisions.`. Thirty rules could report two things under one title; each now names
the thing, or names it only when there is more than one (the upload route, the flow) or only for the second way a
rule is asked, so that most earlier verdicts keep matching. The record lists them. Each fix was broken on purpose
and a test failed.

Still open: `live.` rules, whose findings are made from files in `data/` no reader opened, and `advisory.`
findings, as before. Filed on the way: backlogs 0936, 0937, 0938, and 0939.
