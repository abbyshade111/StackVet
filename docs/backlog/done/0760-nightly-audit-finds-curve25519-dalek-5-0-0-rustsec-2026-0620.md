# Nightly: Audit finds curve25519-dalek 5.0.0: RUSTSEC-2026-0620

**Status:** done, 4 December 2026

Recorded by the nightly CI routine on 30 November 2026. The scheduled Audit run on `main` at `b9a3378` (pull request
#2561), run <https://github.com/abbyshade111/StackVet/actions/runs/46371205485>, failed in both of its audit steps:
`sv audit` compared 160 packages in the workspace's manifests and lockfile, and 117 in the fuzzing crate's, against
3,245 OSV records, and found the same one known vulnerability in each:

    [medium] curve25519-dalek 5.0.0 has a known vulnerability: RUSTSEC-2026-0620
       Scalar Multiplication Arithmetic Bug in AVX-512 Backend

The "medium" is `sv`'s placeholder: the advisory carries no CVSS vector `sv` can read. OSV lists versions 1.1.0 up to,
but not including, 5.1.0 as affected, and 5.1.0 as the fix. The routine ran the same steps in its cloud session, on
the same commit with the same OSV export, and got the same result (exit 1 for both folders).

- **How it reaches `sv`:** `cargo tree -i curve25519-dalek` shows it under `ed25519-dalek` 3.0.0, which `sv-check`
  depends on directly; every command-line crate reaches it through `sv-check`.
- **Does it matter here?** The advisory says only the AVX-512 backend gives wrong results, and in 5.0.0 that backend
  is used only when the crate is built with `--cfg curve25519_dalek_backend="avx512"`, or with the AVX-512 IFMA and VL
  target features (`-C target-cpu=native` on such a machine), and then run on a processor that has them. Nothing in
  the repository's `Cargo.toml` or its workflows sets those flags, which suggests the released `sv` uses another
  backend. That is a reading of the configuration, not something tested; someone building `sv` with
  `target-cpu=native` would get the affected backend. Read the advisory before deciding it does not matter.
- **Was it there the night before?** No. OSV dates the advisory 29 November 2026, 12:00 UTC. The Audit run started by
  hand on the same commit at 12:07 UTC that day passed
  (<https://github.com/abbyshade111/StackVet/actions/runs/46260601149>), before the record reached OSV's export. No pull
  request brought it; it is a new advisory against a crate already in the lockfile. No open pull request, Dependabot's
  included, updates `curve25519-dalek` yet.
- **What to do:** update `curve25519-dalek` to 5.1.0 or later in `Cargo.lock` (`cargo update -p curve25519-dalek`), if
  `ed25519-dalek`'s requirement allows it, let `fuzz/Cargo.lock` follow (`fuzz_lock.rs` holds it to the workspace's
  versions), and check that the Audit workflow passes. This routine records; it fixes nothing.

Seen again on 1 December 2026: the audit run in the nightly routine's cloud session, on `main` at `b72576f` with OSV's
export of 3,248 records (no Audit run on GitHub fell in the last 26 hours; the last, run
<https://github.com/abbyshade111/StackVet/actions/runs/46371205485>, is the one above), commit b72576f. Both folders
still report RUSTSEC-2026-0620 in curve25519-dalek 5.0.0 and nothing else.

Seen again on 2 December 2026: the audit run in the nightly routine's cloud session, on `main` at `b72576f` with OSV's
export of 3,252 records (again no Audit run on GitHub in the last 26 hours; the last is run
<https://github.com/abbyshade111/StackVet/actions/runs/46371205485>), commit b72576f. Both folders still report
RUSTSEC-2026-0620 in curve25519-dalek 5.0.0 and nothing else.

Seen again on 3 December 2026: Audit, run <https://github.com/abbyshade111/StackVet/actions/runs/47009489988>, commit
9eb9249 (pull request #2568, a Dependabot update that did not touch `curve25519-dalek`), and the four Audit runs on the
pushes just before it (`989c270`, `3df482a`, `d153db5`, and `35cc1f5`), all failing in both audit steps on this one
advisory and nothing else. The routine's own audit in its cloud session, on `main` at `0fbac18` with OSV's export of
3,253 records, gives the same result for both folders. Both lockfiles on `main` still pin 5.0.0.

Seen again on 4 December 2026: the audit run in the nightly routine's cloud session, on `main` at `25d2a9f` with OSV's
export of 3,254 records (no Audit run on GitHub fell in the last 26 hours; the last is run
<https://github.com/abbyshade111/StackVet/actions/runs/47009489988>), commit 25d2a9f. Both folders still report
RUSTSEC-2026-0620 in curve25519-dalek 5.0.0 and nothing else.

**Done, 4 December 2026.** `cargo update -p curve25519-dalek --precise 5.1.0`: `curve25519-dalek` moved from 5.0.0 to
5.1.0, OSV's fix for RUSTSEC-2026-0620, and nothing else in `Cargo.lock` changed; `ed25519-dalek` 3.0.0 asks for
`^5.0.0`, so no `Cargo.toml` changed. `fuzz/Cargo.lock` moves the same way, as `fuzz_lock.rs` holds it to the
workspace's versions. A move of pinned versions owes the decision records no line (ADR-128). `cargo clippy
--all-targets -- -D warnings` is clean, `cargo test --workspace` passes (4,871 passed, none failed, one ignored, over
388 result lines; the one test that needs Python's `py7zr`, which that Mac lacks, was skipped there and runs in CI), and the release build's `sv audit`, run as the Audit workflow runs it against
OSV's export of 3,274 records, finds nothing in either folder (160 and 117 packages), where the same command on the
lockfile before the move still reports RUSTSEC-2026-0620. The pull request's Audit run is the check on GitHub.
