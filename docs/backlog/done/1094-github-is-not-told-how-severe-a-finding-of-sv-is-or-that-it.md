# GitHub is not told how severe a finding of sv is, or that it is about security

**Status:** done, 31 December 2026

**Found,** by reading, on 31 December 2026, while looking into backlog 1093.

**What happens.** `stackvet.sarif` is what the Action uploads to GitHub's code scanning. GitHub's documentation says a rule's `security-severity`, a number up to 10.0, is what makes its results security results, and what sorts them into
critical, high, medium, and low. `sv` writes none (`crates/sv-report/src/sarif.rs`, `rule_entry`): it gives each result a `level`, and a critical finding and a high one are both `error`. It writes its CWE numbers as `CWE-89`, where CodeQL's own files write
`external/cwe/cwe-089`. `cv`'s file is made by the same code.

**Not checked.** What GitHub's page shows for one of `sv`'s findings today, and whether it reads a CWE number written as `sv` writes it. Look at both on a real upload first.

**What to do.** Give each rule a `security-severity`. `sv` has no score of that kind, only its own five severities, so the number would stand for the band and must not be passed off as a CVSS score somebody worked out: that is a
decision for a record. A rule whose findings differ in severity needs one answer too, since GitHub reads the number from the rule and not from the result.

**Built,** 31 December 2026 (ADR-194, the owner's choices): a rule has a `security-severity` that stands for `sv`'s own severity, taken from the things to fix it found, and none when all it found is listed apart or was a false alarm. CWE numbers are written as
CodeQL writes them too. A made-up sample was uploaded first, and the record says what GitHub made of it. **Not looked at:** whether GitHub's page for one finding names a weakness, and for which way of writing it.
