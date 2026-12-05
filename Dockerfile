# sv in a container, for somebody who is not going to install Rust.
#
#   docker pull ghcr.io/abbyshade111/stackvet-sv                              (the published one)
#   docker build -t ghcr.io/abbyshade111/stackvet-sv .   (or build it, from the repository root)
#
# The build context is the repository root; the `.dockerignore` beside this file keeps everything but the
# Rust workspace, `data/` and the examples out of it.
#
# With nothing beside the program and no `SV_DATA_DIR`, `sv` finds its data through the folder it was
# compiled in (`env!("CARGO_MANIFEST_DIR")`, ADR-036), so the runtime image keeps that folder at the same
# path, `crates/` included: the paths are `crates/<crate>/../../data/...`, and `..` only resolves through a
# folder that exists. Nothing in the code changes for the container.
#
# What this image is for: `sv mcp` for an AI coding tool, and `check`, `scope`, `notes`, `questions`,
# and `report` without `--run`. Not `--run`: that starts the app in containers of its own, which from
# in here would mean handing `sv` the Docker socket, and with it the owner's machine. Run it without a
# network (`--network none`) and the promise that `sv` opens no connection is enforced, not only kept.
# See docs/BACKLOG.md, "Packaging `sv` for somebody who is not technical".
#
# Both base images are pinned to an exact fingerprint (the `@sha256:` part) as well as a name, as the
# workflow steps are: a name like `trixie-slim` can be moved to point at a different image, a fingerprint
# cannot. Dependabot proposes a new fingerprint each week (.github/dependabot.yml), which is how security
# fixes to the system underneath `sv` still arrive, and CI builds and drives the image before it merges.

FROM rust:1-slim-trixie@sha256:4cd829461bd5c4d511c32e269da9cb8929223b666519d8004e35fc8d1d771ab7 AS build
WORKDIR /src
# The dependencies first, in a layer of their own (backlog 0357): the manifests and the lock, each crate with
# an empty source, built once. A change to `sv`'s own code then rebuilds only `sv`'s crates on a machine that
# kept this layer, rather than every outside crate and the grammars' C. CI starts from nothing each time, so
# there it is the same work in two steps. The hand-rolled form of `cargo chef`, with no tool added.
COPY Cargo.toml Cargo.lock ./
COPY crates/sv-check/Cargo.toml crates/sv-check/
COPY crates/sv-cli/Cargo.toml crates/sv-cli/
COPY crates/sv-core/Cargo.toml crates/sv-core/
COPY crates/sv-frameworks/Cargo.toml crates/sv-frameworks/
COPY crates/sv-manifest/Cargo.toml crates/sv-manifest/
COPY crates/sv-report/Cargo.toml crates/sv-report/
COPY crates/sv-run/Cargo.toml crates/sv-run/
COPY crates/sv-scan/Cargo.toml crates/sv-scan/
COPY crates/sv-yaml/Cargo.toml crates/sv-yaml/
COPY crates/cv-rules/Cargo.toml crates/cv-rules/
COPY crates/cv-live/Cargo.toml crates/cv-live/
COPY crates/cv-cli/Cargo.toml crates/cv-cli/
COPY crates/av-record/Cargo.toml crates/av-record/
COPY crates/av-cli/Cargo.toml crates/av-cli/
RUN for c in sv-check sv-cli sv-core sv-frameworks sv-manifest sv-report sv-run sv-scan sv-yaml cv-rules cv-live cv-cli av-record av-cli; do \
      mkdir -p "crates/$c/src" && : > "crates/$c/src/lib.rs"; \
    done \
 && echo 'fn main() {}' > crates/sv-cli/src/main.rs \
 && echo 'fn main() {}' > crates/cv-cli/src/main.rs \
 && echo 'fn main() {}' > crates/av-cli/src/main.rs \
 && cargo build --release --locked -p sv-cli \
 && rm -rf crates
# Then `sv`'s own sources and the data they compile in. Every source file is touched, since a copied file can
# carry a time older than the empty build above, and `cargo` would then keep the empty crates.
COPY crates ./crates
COPY data ./data
# The build context has no `.git`, so the commit is given here for `sv --version` and the reports to name
# (crates/sv-cli/build.rs). The workflows pass `github.sha`; built by hand without it, `sv` says `unknown`.
ARG SV_GIT_COMMIT=
RUN find crates -type f -exec touch {} + \
 && SV_GIT_COMMIT="$SV_GIT_COMMIT" cargo build --release --locked -p sv-cli

FROM debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
# git answers whether a secrets file was ever committed. It refuses a repository owned by another
# user, which a mounted folder often is on Linux, and then that check is quietly not assessed.
RUN apt-get update \
 && apt-get install -y --no-install-recommends git ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && git config --system --add safe.directory '*'
COPY --from=build /src/crates /src/crates
COPY --from=build /src/data /src/data
# The examples are read at run time, never compiled in, so they come from the build context straight into this
# stage, and a change to one rebuilds nothing.
COPY examples /src/examples
COPY --from=build /src/target/release/sv /usr/local/bin/sv
# Tells `sv` it is in this container, so what it tells an AI coding tool to have the person run
# (`--run`, which cannot work from in here) names `sv` installed on the computer instead.
ENV SV_IN_CONTAINER=1
# Not root. The image reads the owner's folder and writes reports into it, and as root a mistake
# could write anywhere in it, as root. An unprivileged user of its own, by number so a platform that
# refuses root images can tell. On Linux, `--user "$(id -u):$(id -g)"` in the `docker run` line
# replaces it with the owner's own, so what it writes is theirs; Docker Desktop on a Mac makes what
# any user writes the owner's.
# What GitHub's package page and other registries show for the image, and the repository it was built
# from, which is how the published package links back to it (backlog 0219, part 4).
LABEL org.opencontainers.image.title="StackVet" \
      org.opencontainers.image.description="A security check for apps built with AI. It says plainly what it checked, and what it didn't." \
      org.opencontainers.image.url="https://github.com/abbyshade111/StackVet" \
      org.opencontainers.image.source="https://github.com/abbyshade111/StackVet" \
      org.opencontainers.image.licenses="MIT"
# A home folder of its own (backlog 0753): without one, `sv` cannot make the folder its report-sealing key is kept in,
# so every report in the image was unsealed and `sv report --oscal` exited 3. The key lasts as long as the container,
# as it does under the GitHub Action, which starts the image with `HOME=/tmp`.
RUN useradd --system --uid 10001 --user-group --create-home --home-dir /home/sv --shell /usr/sbin/nologin sv
USER 10001:10001
ENTRYPOINT ["sv"]
