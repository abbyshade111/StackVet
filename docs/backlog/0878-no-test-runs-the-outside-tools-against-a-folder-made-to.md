# No test runs the outside tools against a folder made to mislead them

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 1). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it needs a workflow, which
is a code-owned file a cloud session does not change by pull request.

**What happens.** CI runs none of hadolint, Checkov, Trivy, or kube-linter. The fault in backlog 0855, where Checkov
ran Python from the folder it was checking, would have been caught by one weekly run of each tool over a folder that
holds a hostile settings file, with the network denied.

**What to do.** A weekly workflow that installs the measured version of each tool, runs `cv check` and `sv report`
over a folder of hostile settings files, and fails when a tool runs anything from that folder or a finding goes
missing. For the owner, or a session on the owner's Mac.
