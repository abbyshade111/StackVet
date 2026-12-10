# cv writes report pages, SARIF, the seal, and the OSCAL export, as sv does

**Status:** claimed by a Claude Code session on the owner's Mac (ConfigVet group 3), 10 December 2026

Filed 22 November 2026, at the owner's word. ADR-157, part 2 ("As built"): `cv check` writes a listing on the terminal
and `report.json`, with "the report pages, SARIF, the seal, and the OSCAL export waiting for a later part"; part 3's
"Not done" names the pages again. `cv live` writes the same.

- **To do:** reuse `sv-report`'s pages, statuses, and seal (ADR-034) and the OSCAL export (ADR-156) rather than a second
  copy (ADR-157, point 1: one rule has one home), with ConfigVet's pages in the field's own terms, each linked to the
  glossary the first time it appears (point 7). SARIF for each finding, as `sv` writes it.
- **Before any code:** which of `sv`'s pages `cv` gets (its reports have no app, no level, and no build loop), asked of
  the owner with a recommendation, and recorded on ADR-157.
- **Check:** a report `cv` writes is sealed and checked as `sv`'s are; nothing not assessed reads as a pass on any page.

## Proposed record for the report pages, 10 December 2026 (Status: proposed)

Asked which of `sv`'s report pages `cv` gets, the owner chose four on 10 December 2026. `cv check` and `cv live` will
write them beside `report.json`, `report.sarif`, and the seal, through `sv-report`'s own page writers rather than a
second copy (ADR-157, point 1):

- `report.html`, the whole report in a browser;
- `security.md`, each finding in full;
- `fix-now.md`, what to fix first;
- `not-examined.md`, what was not assessed, and why.

**Left out:**
- `compliance.md` and the checklist: a page by ASVS chapter would make `cv`'s few cited requirements look like a
  coverage report.
- `your-decisions.md`: `cv` has no `sv review`.
- The SBOM, the low findings page, and the rest: each assumes an app, a level, or a build loop that `cv`'s reports do
  not have.

**Check:**
- Each page is sealed and checked by `cv verify`, as `sv`'s are.
- No page reads a not-assessed setting as a pass.
- A credit says "in part" wherever it appears.
