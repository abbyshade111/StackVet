# cv does not read a Containerfile, and does not say so

**Status:** claimed by user-and-rmf, 29 December 2026

**Found,** on 29 December 2026, while building backlog 1035.

**What happens.** `Containerfile` is the name Podman and Buildah look for first, and holds what a Dockerfile holds. `cv_rules::is_dockerfile` knows `Dockerfile`, `Dockerfile.<anything>`, and `<anything>.Dockerfile` only. Over a folder whose one deployment file is a `Containerfile`, `cv check` says that no
Dockerfile was found and exits 0; beside a Dockerfile, the `Containerfile` is not mentioned at all. A `Dockerfile-dev` is passed over in the same way.

**What to do.** Read `Containerfile`, `Containerfile.<anything>`, and `<anything>.Containerfile` as Dockerfiles, and see which of the outside tools take them by those names (Trivy 0.74.0 read `Containerfile` and `x.Containerfile`, and not `Dockerfile-dev`). Look at how `sv` decides the same thing (`crates/sv-check/src/secrets.rs`
and `crates/sv-check/src/launch.rs` each know the name), so the answers agree. Settle names like `Dockerfile-dev` either way, and say so.
