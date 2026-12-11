# The dashboard's build-loop section never gained the findings fixed, set aside, and new that ADR-086 decided

**Status:** claimed by a Claude Code session on the owner's Mac (ConfigVet group 3), 10 December 2026

Found by the tenth weekly review of the decision records (0761, 30 November 2026), reading ADR-086 against `main`.

ADR-086, decision 4, as the owner chose it on 10 October 2026: "The build loop's section lists the prompts and report
files it was given, by name and size, and the findings fixed, set aside, and new." Backlog 0227 (done) lists the same
among what was asked for. The dashboard shows the names and sizes (`given_section` in
`crates/sv-report/src/dashboard.rs`) and nothing about findings. No entry on the record and no note in 0227 says that
half was dropped or put off, so the reason is not written anywhere this review could find, and none is invented here.
The review wrote the fact on ADR-086.

**For the owner.** Is the findings half still wanted? If so it is a build (the build-loop record already keeps what
changed between checks, ADR-084), with a dated entry on ADR-086. If not, a sentence on ADR-086 saying so closes this.

## The owner's answer, and the proposed record, 10 December 2026 (Status: proposed; to be accepted on ADR-086, Later)

Asked whether the findings half is still wanted, the owner chose "Yes, build it (Recommended)".

**What the dashboard shows.** An app's view in `sv dashboard` gains, beside what the AI coding tool was given, what
happened to the findings between the build loop's first check and its last. These are the three counts `report.json`
already keeps in `build_loop.findings_moved` (ADR-084, decision 6):
- findings no longer found;
- findings set aside by a person as a false alarm;
- findings that were new.

**How it says them.** The words follow the report's own: a finding no longer found is "fixed, or no longer reached by
the check: the record cannot tell which", never simply "fixed". Counts only, as the report keeps them: no finding's
text is on the page.

**When it shows nothing.** A report with no such counts (one check, no build loop, or a report written before they
were kept) shows nothing here.

**Tests:** a test reads the counts from a report and checks the section's words, its absence, and that it never
says "fixed" alone.
