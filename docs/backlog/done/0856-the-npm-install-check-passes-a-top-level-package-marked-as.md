# The npm install check passes a top-level package marked as bundled, which npm clones

**Status:** done, 23 December 2026

Found 23 December 2026 by the deep review of StackVet, ConfigVet, and AgentVet at the owner's word, checked against `main` at `a2d694c`; the owner asked for the review's findings to be fixed in its order of priority. Written with its fix, not before: the repository is public, and `SECURITY.md` asks that a fault of this kind not be described in the open while it stands.

**What happens.** With `install = true`, `sv` reads `package-lock.json` before `npm ci` runs and refuses a package from anywhere but the npm registry (ADR-052). It passed over any entry marked `inBundle`, as downloading nothing of its own. npm takes the mark that way only for a package inside another package: a top-level entry with `"resolved": "git+https://…"` and `"inBundle": true` was clean to `sv` and cloned by npm, which runs a cloned package's `prepare` script even under `--ignore-scripts`, in the one container of `sv`'s that can reach the internet. Tested in part: the check's reading was reproduced; the install was not run. Two more ways around the same check were found while fixing it: a file with clean `packages` and something else under `dependencies`, which npm reads when the file says version 1; and `package.json` asking for a git address outright.

**What to do.** Honor the mark only where npm does; read both halves of a lockfile; refuse a `package.json` that asks for anything but a registry version.

**Built, 23 December 2026.** `not_from_the_registry` passes over a bundled entry only when it is inside another package and names no download address, and reads `packages` and `dependencies` both when a file has both; `asked_for_elsewhere`, new, refuses a `package.json` dependency that is a git address, a web address, a GitHub `owner/repository`, or a folder (ADR-052, Later, 23 December 2026). Tests: `crates/sv-run/tests/npm_bundled.rs`, whose controls are a bundled package as npm itself writes one and every form a registry version is asked for in. With the three guards removed, four of its five tests fail.
