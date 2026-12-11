# The OSCAL export names the findings behind a requirement by their count alone, so a pipeline cannot join them to report.json

**Status:** claimed by a Claude Code session on the owner's Mac (ConfigVet group 3), 10 December 2026

Filed 24 November 2026 by the cato-pipeline session, at the owner's word. That session reads `sv`'s `report.json`
in a continuous-authorization pipeline, and turns it into OSCAL and a plan of action. Seen with `sv` and `cv` built
from 06f5032.

**What was seen.** In the file `sv report --oscal` writes, the observation for a requirement that needs attention
reads, in `description`: "An automated check of sv's found something and named this requirement. What it rests on:
ast.shell-command. Findings named against it in the report: 4." The rule family and the count are in a sentence.
Nothing in the observation or the finding names which four: no rule id, no fingerprint, no link.

**What it means.** A pipeline that already tracks each of `sv`'s findings from `report.json`, by rule and
fingerprint, cannot say which of its tracked items are behind an objective the export concludes is not satisfied,
except by reading `report.json`'s `requirements` again and matching ids. The export names the report by its
SHA-256, so the two are tied as files; they are not tied finding by finding.

**To do.** On the observation, properties in `sv`'s own namespace (`https://stackvet.dev/ns/oscal`), one for each
finding named against the requirement, holding its rule id and its fingerprint; or OSCAL's own
`relevant-evidence` with the same. No description, fix, or code: the export says no more than the report does
(ADR-156), and these two are already the report's names for a finding. ADR-156 is the record. The schema test stays
as it is; a new one checks every `not-satisfied` finding names at least one.

## Proposed record, 11 December 2026 (Status: proposed; to be accepted on ADR-156, Later)

Each observation the export writes for a requirement with findings against it names each finding with two properties
in `sv`'s namespace, `finding-rule` and `finding-fingerprint`. Both carry the same `group` (`finding-1`,
`finding-2`, and so on), so a reader keeps each pair together. A finding with no fingerprint gives its rule only. The
sentence "Findings named against it in the report: N." stays.

`sv`'s requirement rows name their findings by rule id only. So each row in `report.json` gains
`finding_fingerprints`, one entry per entry in `findings`, in the same order, taken from the same findings when the
row is built, with an empty string for a finding that has none. It is left out when `findings` is empty, and
`report_format` stays 1. `cv`'s rows already name each finding by rule id and fingerprint, and the export reads either
shape.

**Tests:**
- NIST's schema test stays as it is.
- A new test checks that every `not-satisfied` finding's observation names at least one finding, and that the names
  are the report's own.
