# The OSCAL export writes an empty findings list when nothing was concluded, which the schema refuses

**Status:** done, 21 December 2026

Filed 19 December 2026 by the cato-pipeline session, at the owner's word. That session reads `sv`'s `report.json`
and keeps the file `sv report --oscal` writes beside its own OSCAL, in a continuous-authorization pipeline.

**What was seen.** `sv report <cato-pipeline> --out <dir> --oscal <file>`, in the published image
(`ghcr.io/abbyshade111/stackvet-sv@sha256:069d4bf8…`, built from 06f5032) with `HOME` set to a folder it can write.
`sv` exited 2, wrote "Wrote the OSCAL assessment results", and `report.json` held no findings. The export's one
result held one observation and:

```json
"findings": [],
```

The same came from a later image on the same computer (`sv 0.4.0 (commit 904046df)`). On `main` at daa7fb0d1,
`crates/sv-report/src/oscal.rs` line 550 still writes `"findings": findings` whatever the list holds; line 549 does
the same for `observations`, which was not seen empty but would be for a target with no rows.

**What it means.** OSCAL has no empty list. In NIST's JSON schema every array has `minItems: 1`, and a result with
no findings leaves the key out. So the file does not validate, and a reader that checks it refuses it:
compliance-trestle 5.1.0 said "results[0].findings: List should have at least 1 item after validation, not 0". In
the pipeline that stopped the step that keeps the export, and the gate after it never ran.

It is not a rare case. Only *needs attention* and *checked by a person* become findings (the file's own header), so
any target whose requirements are all *not examined* or *not applicable* gets the empty list: a small tool, a
library, a repository of configuration. The schema test passes because its input has findings.

cato now takes the empty key out before it reads the file (abbyshade111/cato-pipeline pull request 15), so nothing
waits on this. The file it keeps is then no longer byte for byte what `sv` wrote.

**To do.**
- Leave `findings` out of the result when there are none, and `observations` likewise. Nothing else in the export
  changes, and no finding is added to fill the list: a made-up conclusion would say more than the report does
  (ADR-156).
- Check `cv`'s export for the same: it reads the same module.
- A test that runs NIST's schema over an export built from a report with no finding-making rows, and over one with
  no rows. ADR-156 is the record.

**Built, 21 December 2026.** The result leaves out `findings` and `observations` when either would be empty
(`crates/sv-report/src/oscal.rs`, the end of `assessment_results`); nothing is added to fill them. `cv`'s export goes
through the same builder. `crates/sv-cli/tests/oscal_empty_lists.rs` holds both exports to NIST's schema with no
finding and with neither list, and shows the schema refuses an empty list. ADR-156, Later, 21 December 2026.
