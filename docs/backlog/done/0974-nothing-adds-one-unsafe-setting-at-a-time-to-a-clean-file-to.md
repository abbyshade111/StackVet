# Nothing adds one unsafe setting at a time to a clean file to see whether cv flags it, or changes a hook record to see whether av says contradicted

**Status:** done, 2026-12-31

**Asked for,** by the owner on 28 December 2026, as one of six ideas to file for a later session; the session that filed
them was asked not to build them.
Each is a new kind of check on the products, so it needs a decision record of its own when it is built (a dated
"Later" entry on `docs/adr/ADR-170.md`, or a new record where it is not the weekly run).

**Order,** by the owner's word of 28 December 2026: it waits on no other item.

**What happens.** The same gap as backlog 0973, for the other two products. `cv check` reads a Dockerfile, a compose
file, or a Kubernetes manifest; `av report` sets what an AI coding tool said against the record of what it did. Each
has tests for the cases its author thought of. Nothing takes a clean input and makes it unsafe one setting at a time.

**What to do.**

- **ConfigVet.** Take a clean Dockerfile, compose file, and Kubernetes manifest. Add one unsafe setting at a time
  (`privileged: true`, no `USER`, the Docker socket shared, a host folder shared, `latest` for a version) and
  require `cv check` to flag each. The tests under `crates/cv-cli/tests/` (`check_compose_privileged.rs` and its
  neighbors) show the settings already held one by one; the work is the list of settings nobody tried.
- **AgentVet.** Take a hook record and a transcript that agree. Change the record so the tests failed while the
  transcript says they passed, and require `av report` to call the claim contradicted. Do the same for the other
  kinds of claim `av` judges.

A setting or a changed record that goes unnoticed is a finding: file it. Both parts read files only, and run anywhere.

**Built,** 31 December 2026, for `cv` and for `av`. The record is a dated entry on ADR-169.

- **ConfigVet:** `crates/cv-cli/tests/one_unsafe_setting.rs`. Fifteen clean apps, with 121 unsafe settings put in one at a time. Each must be found by the rule it is for, by no other, and in the file that was changed, and a credit
  for the setting must go. `nginx`, Caddy, Traefik, systemd, Terraform, CloudFormation, Fly.io, Render, Vercel, Django, and Express are there beside the three kinds this item names. A last test holds that every rule `cv check` has is tried, but one that needs a live account.
- **AgentVet:** `crates/av-cli/tests/sessions_set/record_changed.rs`. Four of the five kinds of claim (the tests pass, pushed, committed, and a named file not changed), each from a session whose claim holds, made untrue in one way at a time.

**Tried by hand first:** 247 settings, and some 340 changes to a record. No rule `cv` has missed what it is for. What went unnoticed is filed: backlog 1081 (commands that did nothing) and 1082 (settings `cv` has no rule for and does not name).

**Not tried.** The claim that `sv check` found nothing, which the standing set already holds both ways and which rests on `sv`'s own record; a change made to a file by a command, which `av` says it cannot see here; and the live readings (`cv live`).
