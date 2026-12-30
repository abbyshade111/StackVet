# Checkov and kube-linter pass over a manifest they cannot read, and cv says that they ran

**Status:** done, 30 December 2026

**Found,** on 29 December 2026, while building backlog 1035, with Checkov 3.4.6 and kube-linter 0.8.3.

**What happens.** Over a folder with a good manifest and one whose image is a bare `{{ .x }}`, each reports on the good one and says nothing of the other, and `cv check` says that both ran. Both files are handed to them, since `cv`'s own reader takes the second. Alone, the second makes kube-linter say
that it found no object, which `cv` reads (`unfinished_when`); Checkov says nothing then either. For Trivy the same was settled by comparing the files handed over with the ones its JSON report names as read (backlog 1035; ADR-157, Later, 29 December 2026).

**What to do.** See whether either can say what it read. Checkov's JSON lists the checks that passed, each with its file, so a file named in none was not read or holds nothing Checkov has a check for: tell those two apart before leaning on it. For kube-linter, see `--verbose`. If neither can,
consider not handing over a manifest whose values are unfilled placeholders, and naming it as not assessed by them. Then take the sentence about it out of `docs/CONFIGVET-TRUST.md`.

**Done,** on 30 December 2026 (ADR-157, Later, that day). Checkov's CycloneDX report names every object it read, the ones it has no check for among them, and kube-linter is run once more with a check that finds something in every object. `cv` compares each list with the objects it read itself, and
names the files where one is missing. Found on the way: Checkov passes over an ordinary manifest that mentions `{{ .Values.` in a comment. A Terraform plan is not compared, since Checkov's list can leave out one that it read.
