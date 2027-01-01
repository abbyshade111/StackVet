# stackvet_status does not say when the MCP server is a different build from the sv on the computer

**Status:** done, 1 January 2027

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** The MCP container said "sv 0.4.0 (commit 92b9d73…)" while Homebrew's `sv`, `av`, and `cv` 0.4.0
said `f5cbf90`. The image is published from each push to `main` and takes that push's commit
(`SV_GIT_COMMIT=${{ github.sha }}`, `.github/workflows/rust.yml`), so the same version number names two builds.
`stackvet_status` shows only the server's own version line (`crates/sv-cli/src/mcp/tools.rs`), and `sv connect
--docker` names the image with no tag, which was the owner's choice of 22 November 2026 (backlog 0721, part 5), and
warns beside it.

**What to do.** Say plainly, in `stackvet_status`, that the server's version line is the container's and may not be the
release of the same number. Consider whether a version number on an image built from `main` should carry the commit,
or a `-dev` mark, so two builds never share one name. The untagged image stays the owner's decision unless they
revisit it.

**More evidence, 19 December 2026** (from the Watch Later session, at the owner's word). The owner ran `docker pull
ghcr.io/abbyshade111/stackvet-sv`, as `sv connect` advises. Docker reported a newer image (digest
`sha256:b440f3d2ee351fa854bce94e58bea61690c1d778ea8a6fb1e5667eefacce87a0`), and `docker run --rm --network none
ghcr.io/abbyshade111/stackvet-sv --version` then printed `sv 0.4.0 (commit 904046dffe87585ebb52dbfaec29091b7c2b8584)`.
So three builds call themselves 0.4.0: Homebrew's (`f5cbf90`), the image before the pull (`92b9d73`), and the image
after it (`904046d`). `sv connect` says to pull "or the tool may start an older sv than the one that printed this",
which reads as if the pull gives you that one. It does not: the untagged image follows `main`. The session suggests
that `sv connect` pin the image to the tag or digest of the release that printed it, and that a build from `main` call
itself something other than a bare release number (`0.4.0+904046d`, or `0.5.0-dev`). Pinning reopens the owner's
choice of 22 November 2026 (backlog 0721, part 5), so it is theirs to make; the wording of the advice is not, and is
wrong as it stands.

**Built in part, 21 December 2026.** The wording only. `sv connect --docker` still advises `docker pull`, and now says
the image is built from StackVet's newest code, not from the release that printed the advice, so after a pull it can be
a later build with the same version number, and that `sv --version` in it names its commit. In the container,
`stackvet_status` (and `sv doctor`) say beside the version line that it is the image's own build, which can share a
release's number without being that release (`CONTAINER_BUILD`, `crates/sv-cli/src/doctor.rs`). Tests:
`crates/sv-cli/src/doctor/container_build_tests.rs`, `crates/sv-cli/tests/connect_image_build.rs`. What remains is the
owner's: whether to pin the image, and whether a build from `main` names itself apart from a release.

**The owner's choice, 26 December 2026.** Asked, with a recommendation for each item that waited on a decision, the owner answered "I agree with all of your recommendations." The recommendation here was: `sv connect` pins the container image to the release's tag. The other
half of what remains, whether a build from main carries the commit or a -dev mark in its version, was not asked and
is still open.

**Built in part, 26 December 2026.** The pin. With `--docker`, `sv connect` names the image of the release this `sv`
is a version of (`ghcr.io/abbyshade111/stackvet-sv:v0.5.0` for 0.5.0), from the first release whose image has a tag
of its own; `--newest` prints the image with no tag, as before. Version 0.4.0 prints what it did, because no image
was ever tagged for it (the registry was asked: there is none). `sv` cannot look whether a tag is there, so the line
beside the settings says which release's image they start, which build printed them, and what to do when Docker
cannot find it (ADR-101, Later, 26 December 2026). Tests: `crates/sv-cli/src/connect/release_image_tests.rs`,
`crates/sv-cli/tests/connect_release_image.rs`. What remains: whether a build from `main` names itself apart from a
release, which is the owner's; and the setup and update prompts, which still fetch and name the image with no tag
(code-owned). Not tried with a real Docker: no release has an image under its own tag yet.

**Built in part, 26 December 2026.** The prompts. Prompt 3 for a Mac or Linux has the AI coding tool read which image
the settings start and run the `docker pull` that `sv connect` names before the tools first start, and prompt 6's
update step reads which image the settings name: a pull for the image with no tag, `sv connect` again for a release's,
and nothing for an image the person chose by hand (ADR-101, Later, 26 December 2026, the prompts). Tests:
`crates/sv-cli/tests/setup_prompt_release_image.rs`. Not tried in any AI coding tool. What remains is the owner's:
whether a build from `main` names itself apart from a release.

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here: a build from `main` names itself apart from a release, with a mark and its commit, such as `0.5.0-dev+904046d`, so that no two builds share one name. A release keeps its bare number.

**Built, 1 January 2027: the rest.** The version in `Cargo.toml` ends in `-dev` between releases, and each of the three programs adds its commit when it is built, so a build of `main` is now `0.5.0-dev+904046d` in `--version`, every report, each list of
parts, the OSCAL export, and what the MCP servers call themselves (ADR-198). The mark is in `Cargo.toml` and not put on by the workflow, because a release's image is the one `main` built for that commit, given a second tag: a mark from the workflow would have
been on the release's own image. Before an image is published, `tools/release_number.py` asks GitHub whether a release already has its number at another commit. `stackvet_status` and `sv connect --docker` say how to tell the two kinds of build apart. Found on
the way: the list of packages gave `sv` no version at all, and does now. Tests: `crates/sv-cli/tests/build_name.rs`. Not tried: a release made this way.
