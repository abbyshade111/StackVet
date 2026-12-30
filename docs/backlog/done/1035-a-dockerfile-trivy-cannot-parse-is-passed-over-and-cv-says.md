# A Dockerfile Trivy cannot parse is passed over, and cv says that Trivy ran

**Status:** done, 29 December 2026

**Found,** on 29 December 2026, while building backlog 1034, with Trivy 0.74.0.

**What happens.** Given a Dockerfile its parser refuses (`FROM ubuntu:latest #a comment`, or an instruction it does not know), Trivy writes `Failed to parse file` to its log, reports nothing for that file, and exits 0. `cv` starts it with `--quiet`, which takes that line
out of the log too, so `cv check` says that Trivy ran and found nothing. Without the fault, the same file has three findings. Beside a Dockerfile it can parse, the good one's findings come and the other is not mentioned. Both Dockerfiles tried are ones Docker refuses too;
not looked at: whether there is newer syntax that Docker takes and Trivy's parser does not, which would matter more.

**What to do.** Let the errors through (Trivy without `--quiet`, or a log level that keeps errors: see what each does to the output) and read `Failed to parse file` with the runner's `unfinished_when` setting, as is done for kube-linter's `no valid objects found`, so the run is
partial and names the file. See what Trivy does with a manifest and a Terraform plan it cannot parse, and whether Checkov passes over a file the same way.

**Done,** on 29 December 2026 (ADR-157, Later, that day), another way than proposed: Trivy's log says nothing of most files it passes over, an ordinary `kind: List` among them, so reading it would have missed them. Trivy now writes its JSON report, which names every Dockerfile and manifest it read, and
turns that into SARIF. A file it was handed and does not name makes the run partial, by name; so does a list inside a file it does name, and more than one Terraform plan. No newer Dockerfile syntax was found that Trivy cannot parse, of about seventeen tried. Checkov and kube-linter pass over
a manifest in the same way, filed as backlog 1040.
