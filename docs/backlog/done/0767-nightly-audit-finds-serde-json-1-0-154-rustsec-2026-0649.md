# Nightly: Audit finds serde_json 1.0.154: RUSTSEC-2026-0649, RUSTSEC-2026-0650, and RUSTSEC-2026-0659

**Status:** done, 9 December 2026

Recorded by the nightly CI routine on 8 December 2026. No Audit run on GitHub fell in the last 26 hours (the last, the
Monday run <https://github.com/abbyshade111/StackVet/actions/runs/47769029662> on `be08500` at 07:05 UTC on 7 December,
passed), so this comes from the routine's own audit in its cloud session: the same steps as the Audit workflow, on
`main` at `681705b` (pull request #2596), with OSV's export of 3,288 records. Both audit steps exit 1: `sv audit`
compared 162 packages in the workspace's manifests and lockfile, and 119 in the fuzzing crate's, and found the same
three known vulnerabilities in each:

    [medium] serde_json 1.0.154 has a known vulnerability: RUSTSEC-2026-0650
       Parsing Value from untrusted input can overflow stack
    [medium] serde_json 1.0.154 has a known vulnerability: RUSTSEC-2026-0649
       Deserializing RawValue from Map skips JSON validation
    [medium] serde_json 1.0.154 has a known vulnerability: RUSTSEC-2026-0659
       Deserialization of `bool` in a map key can produce non-UTF-8 error message

The "medium" is `sv`'s placeholder: none of the three carries a CVSS vector `sv` can read. OSV's affected ranges are
1.0.29 up to 1.0.157 (RUSTSEC-2026-0650), 1.0.131 up to 1.0.157 (RUSTSEC-2026-0649), and 1.0.105 up to 1.0.156
(RUSTSEC-2026-0659), each not including its end; 1.0.157 fixes all three.

- **How it reaches `sv`:** directly. The workspace's `Cargo.toml` asks for `serde_json = "1"`, and nearly every crate
  takes it from there (`sv-check`, `sv-cli`, `sv-frameworks`, `sv-report`, and others), so `Cargo.lock` and
  `fuzz/Cargo.lock` both pin 1.0.154.
- **Does it matter here?** Not judged by this routine. `sv` reads JSON written by other tools and by the apps it
  checks, and its MCP server reads JSON lines, so a stack overflow on deeply nested input (RUSTSEC-2026-0650) is worth
  reading closely. Read each advisory before deciding how urgent it is.
- **Was it there the night before?** Not on GitHub: the Monday Audit run above passed. OSV dates all three advisories
  6 December 2026, 12:00 UTC, so they most likely reached OSV's export after that run. No pull request brought them; they
  are new advisories against a crate already in the lockfile. No open pull request updates `serde_json` yet.
- **What to do:** `cargo update -p serde_json` to 1.0.157 or later (the `"1"` requirement allows it, so no `Cargo.toml`
  changes), let `fuzz/Cargo.lock` follow (`fuzz_lock.rs` holds it to the workspace's versions), and check that the
  Audit workflow passes. This routine records; it fixes nothing.

Seen again on 9 December 2026: the nightly routine's own audit (no Audit run on GitHub in the last 26 hours), the
same steps as the Audit workflow on `main` at `4ba2b67` (pull request #2597), with OSV's export of 3,289 records. Both
steps exit 1 with the same three advisories against serde_json 1.0.154 and nothing else: 162 packages in the
workspace, 119 in the fuzzing crate. No open pull request updates `serde_json` yet.

**Done, 9 December 2026.** Each advisory names a fixed version (rustsec.org, read 9 December 2026): 1.0.157 for
RUSTSEC-2026-0649 and 0650, and 1.0.156 for 0659. So the ranges above end before 1.0.157, not at it. `serde_json` is
updated to 1.0.157 in `Cargo.lock` and `fuzz/Cargo.lock`. Which applied here:

- **0650 did:** parsing untrusted JSON into `serde_json::Value` could overflow the stack, a crash. `sv` and `cv` do that
  with an app's own files and the outside tools' SARIF.
- **0649 and 0659 did not:** nothing here deserializes a `RawValue` from a `Map` or a map keyed by `bool`.

Checked as the audit workflow runs: `sv audit` on the same manifests, against OSV's crates.io data downloaded on
9 December 2026, found the three on `main`'s lock and nothing on the updated one, for both the workspace and `fuzz/`.
