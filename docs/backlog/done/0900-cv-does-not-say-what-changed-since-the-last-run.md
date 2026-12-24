# cv does not say what changed since the last run

**Status:** done, 24 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, ConfigVet 3). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it reads an earlier report,
so it wants the seal's rules followed and a decision record.

**What happens.** A person who runs `cv live` each week reads the whole report each time to find the one setting
somebody changed.

**What to do.** Compare with the last sealed report in the folder and lead with what is new, what is gone, and what
changed. Small.

**Built,** 24 December 2026 (ADR-157, Later, of that day). `cv check` and `cv live` read the report that is in their
folder before writing over it, and say what is new to fix, no longer found, newly or no longer credited, and newly or
no longer not assessed: on the terminal, at the head of `security.md` and `report.html`, and in `report.json` as
`since_last`. Only a report whose seal holds, sealed in this folder, the newest there, of the same command and the
same subject, is compared; any other is said to be not compared, with why.

**What is not done.** Findings from outside tools are not compared, and the report says so. A setting whose value
changed reads as one finding gone and one new, not as one changed. Only the report in the folder is read: there is no
history beyond the last run. `fix-now.md` and `not-examined.md` do not repeat the section. The website's ConfigVet
page was left as it is: it still says the preview has no report pages, which was already out of date before this.
