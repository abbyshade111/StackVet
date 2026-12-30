# A comment can hide what Trivy finds, and cv says only that Trivy ran

**Status:** claimed by user-and-rmf, 29 December 2026

**Found,** on 29 December 2026, by trying each claim of `docs/CONFIGVET-TRUST.md` while writing it (backlog 0885).

**What happens.** `cv check` with Trivy 0.74.0, over a Dockerfile whose first line is `#trivy:ignore:DS-0001` above `FROM ubuntu:latest`: Trivy's finding DS-0001 is gone, and the report says that Trivy ran, with no word of anything hidden. Without the comment
the finding is there. `#trivy:ignore:*` does the same. The app's own `trivy.yaml` and `.trivyignore` are already set aside, but not a comment in the file itself. For kube-linter, whose notes hide findings the same way, `cv` looks for the note and says the run
was partial (`SKIPPED_BY_ANNOTATION` in `crates/cv-cli/src/tools.rs`; backlog 0734). A finding Checkov was told to skip is shown, marked.

**What to do.** See first whether Trivy has a setting that disregards the comment or reports what it hid. If not, look for the comment in the files it reads, and say the run was partial and name them, as for kube-linter. Not looked at here: whether `sv` runs Trivy anywhere
the same comment would matter, and which other forms of the comment Trivy honors. Then take the sentence about it out of `docs/CONFIGVET-TRUST.md`.
