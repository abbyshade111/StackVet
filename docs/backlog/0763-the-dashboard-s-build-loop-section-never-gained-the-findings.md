# The dashboard's build-loop section never gained the findings fixed, set aside, and new that ADR-086 decided

**Status:** open

Found by the tenth weekly review of the decision records (0761, 30 November 2026), reading ADR-086 against `main`.

ADR-086, decision 4, as the owner chose it on 10 October 2026: "The build loop's section lists the prompts and report
files it was given, by name and size, and the findings fixed, set aside, and new." Backlog 0227 (done) lists the same
among what was asked for. The dashboard shows the names and sizes (`given_section` in
`crates/sv-report/src/dashboard.rs`) and nothing about findings. No entry on the record and no note in 0227 says that
half was dropped or put off, so the reason is not written anywhere this review could find, and none is invented here.
The review wrote the fact on ADR-086.

**For the owner.** Is the findings half still wanted? If so it is a build (the build-loop record already keeps what
changed between checks, ADR-084), with a dated entry on ADR-086. If not, a sentence on ADR-086 saying so closes this.
