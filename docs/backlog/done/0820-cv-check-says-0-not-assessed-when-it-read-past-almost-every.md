# cv check says 0 not assessed when it read past almost every compose and Dockerfile setting

**Status:** done, 31 December 2026

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** On a compose file with `read_only: true`, `cap_drop: [ALL]`, `no-new-privileges`, a port published
as `127.0.0.1:8770:8000`, memory and process limits, and a Dockerfile `FROM python:3.12-slim` with no digest, `cv`
assessed one setting (`cv.container-root`) and said nothing of the others, safe or not. Its `not-examined.md` listed
only kube-linter, so a reader takes the rest as checked.

**Why.** `cv` reads only `image`, `build`, `environment`, `env_file`, `user`, `ports`, and `network_mode: host` of a
compose service (`crates/cv-rules/src/compose.rs`, about lines 53 to 84), and only `FROM`, `ENV`, and `USER` of a
Dockerfile (`crates/cv-rules/src/dockerfile.rs`). Its "not examined" list holds tools that did not run, files it could
not read, and parts read in part (`crates/cv-cli/src/main.rs`, about lines 754 to 776), never a setting read past. No
native rule flags a base image with no digest, and hadolint, Checkov, and Trivy were silent on it here too.

**What to do.** Each compose and Dockerfile setting `cv` knows of is credited, flagged, or listed as not assessed:
never left out of the count. An unpinned base image is worth a finding of its own.

**Built in part, 22 December 2026.** `cv check` now names, for each compose service, the settings other than `image`,
`build`, `environment`, `env_file`, `user`, `ports`, and `network_mode`, and, for each Dockerfile, the instructions other
than `FROM`, `ENV`, and `USER`, as read past with no rule for them, so not assessed, safe or not: on the terminal, in
`not-examined.md` and the other pages' list of what was not examined, and in `report.json` (`checked.read_past`). They
are neither findings nor credits, and the exit code is as before (`ReadPast`, `crates/cv-rules/src/lib.rs`;
`compose::read_past`, `dockerfile::read_past`). Tests: `crates/cv-cli/tests/check_read_past.rs`. What remains: a
finding of its own for a base image with no digest, and rules for the settings now listed as read past.

**Claimed again, 31 December 2026, for what remains.** Checked against `main` at `e3cff2316`: the unsafe values have had rules since
25 December (backlogs 0919 to 0930), so what is still read past is what makes a service safer. The plan:

- `cap_drop` and `no-new-privileges`: the twins of the two Kubernetes rules (ADR-157, Later, 29 December 2026), Low, citing
  no requirement. `read_only: true` is credited in part, and a service without it is not a finding, as for Kubernetes.
- An image named with no digest, in a Dockerfile or a compose file: a finding of its own, Low.
- **A trap found on the way:** `cv.compose-privileged` calls every capability under `cap_add` but `NET_BIND_SERVICE` High, so
  a service that drops them all and adds back the few its image needs is told off harder than one that drops none.
  Adding back one Docker gives anyway should not be a finding.
- Limits on memory, processors, and processes stay listed as read past: whether a number is right for an app is not in the file.

**Built, 31 December 2026** (ADR-157, Later, of that day). Three rules for a compose service (`cv.compose-capabilities-kept`, `cv.compose-privilege-escalation`, and `cv.compose-read-only`, in
`crates/cv-rules/src/hardening.rs`) and one for an image with no digest (`cv.image-no-digest`, in `crates/cv-rules/src/images.rs`), which a Dockerfile's `FROM`, `COPY --from`, and `RUN --mount` and a compose service's
`image` are asked. The trap is gone for compose; Kubernetes' and ECS's rules still have it (backlog 1083). Limits stay read past, on purpose.
