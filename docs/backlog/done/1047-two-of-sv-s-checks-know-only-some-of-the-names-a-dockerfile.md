# Two of sv's checks know only some of the names a Dockerfile goes by

**Status:** done, 29 December 2026

**Found,** on 29 December 2026, while building backlog 1041.

**What happens.** `crates/sv-scan/src/dockerfiles.rs` now says for `cv` and for two of `sv`'s checks which names are a Dockerfile's. Two places in `sv` still have lists of their own:

- `data/claim-corroborators.json`, the files that bear out an answer about infrastructure code, lists `**/Dockerfile` and `**/Containerfile`. An app whose only such file is `Dockerfile.prod` or `api.Dockerfile` has none to that list, and for this question finding none agrees with an owner who said no.
- `private_kind` in `crates/sv-check/src/running.rs`, the files that should not be served to a visitor, knows `dockerfile` alone.

Both were read in the code; neither was tried.

**What to do.** Try each. Have both use the shared names, and see whether the claim's file can name a kind of file in place of a list of patterns.

**Done,** on 29 December 2026 (ADR-015, Later, that day). Both were tried first, and both were so: six of eight names were answered "no infrastructure files", and a `Containerfile` was not asked for. Both now use the shared names. The claim's file has a setting of its own, `"dockerfiles": true`, since `Dockerfile-prod`
can also be a script's name and a pattern cannot look inside. The files `sv` asks a running app for are still at most sixteen, build files after keys and dumps and before server code, so in an app with many Dockerfiles fewer of its server code files are asked for.
