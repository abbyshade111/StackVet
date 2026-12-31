# cv names the settings it has no rule for in some files and not in others

**Status:** done, 2026-12-31

**Found,** 31 December 2026, by the session that built backlog 0974. `docs/CONFIGVET-TRUST.md` says that `not-examined.md` lists "the settings it has no rule for". For a compose service, a Dockerfile, a systemd service, a Kubernetes container, Terraform, and
CloudFormation it does (backlog 0820 and 0849). For these it says nothing, so a reader takes the setting as looked at:

- **nginx and Caddy:** every directive with no rule, among them `proxy_ssl_verify off`, `autoindex on`, and Caddy's `tls_insecure_skip_verify` and an `admin` address open to the network.
- **Traefik:** every setting but the five it judges.
- **Fly.io, Render, and Vercel:** every setting but those it judges, such as a header that lets any site read the answers.
- **Kubernetes:** a pod's own settings beside its containers (`automountServiceAccountToken`, `shareProcessNamespace`, `hostUsers`), and every object that is no workload: a `ClusterRoleBinding` to `cluster-admin`, a `Secret`, a `Service`, an `Ingress`.
- **Compose:** what is under `build:` (`privileged`, `entitlements`).

**What to do.** Name them the same way, in `checked.read_past`, keeping the list short enough to read: for nginx and Caddy, name each directive once for the file, and leave out those that say only where a request goes. An object `cv` does not read is named by
its kind, as Terraform's are. Do not add rules here; one of these that is worth a rule is an item of its own.

**Built, 31 December 2026.** Every setting above is named, in `checked.read_past` and `not-examined.md`, by its name and without its value. The names come from `crates/cv-rules/src/skipped.rs`; a pod's settings and a compose `build:` are named where the rest of theirs are. ADR-157's entry of
this date has what is left out and why. Netlify's file is named too, which the item did not list.

- **No rule was added.** What is worth one is still to be filed.
- **Found with it:** a Debian site file, `sites-enabled/default`, is not read at all (backlog 1085).
