# cv does not read a Containerfile, and does not say so

**Status:** done, 29 December 2026

**Found,** on 29 December 2026, while building backlog 1035.

**What happens.** `Containerfile` is the name Podman and Buildah look for first, and holds what a Dockerfile holds. `cv_rules::is_dockerfile` knows `Dockerfile`, `Dockerfile.<anything>`, and `<anything>.Dockerfile` only. Over a folder whose one deployment file is a `Containerfile`, `cv check` says that no
Dockerfile was found and exits 0; beside a Dockerfile, the `Containerfile` is not mentioned at all. A `Dockerfile-dev` is passed over in the same way.

**What to do.** Read `Containerfile`, `Containerfile.<anything>`, and `<anything>.Containerfile` as Dockerfiles, and see which of the outside tools take them by those names (Trivy 0.74.0 read `Containerfile` and `x.Containerfile`, and not `Dockerfile-dev`). Look at how `sv` decides the same thing (`crates/sv-check/src/secrets.rs`
and `crates/sv-check/src/launch.rs` each know the name), so the answers agree. Settle names like `Dockerfile-dev` either way, and say so.

**Done,** on 29 December 2026 (ADR-157, Later, that day). `cv` reads every name asked for, and `sv` and `cv` now share one list. `Dockerfile-dev` and `Dockerfile_dev` are read when they hold a `FROM` line, since a script can have such a name. hadolint and Trivy read a `Containerfile`; Checkov passes over
it with no word, so its run is said to be partial and the file is named. A compose service with only a `Containerfile` in its folder is judged by it. Found on the way and mended: a service that writes its Dockerfile inside the compose file was credited with the settings of an unrelated `Dockerfile`
beside it. Two of `sv`'s checks still have lists of their own, filed as backlog 1047.
