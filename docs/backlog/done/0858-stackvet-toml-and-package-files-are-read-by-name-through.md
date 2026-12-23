# stackvet.toml and package files are read by name through links, pipes, and devices

**Status:** done, 23 December 2026

Found 23 December 2026 by the deep review of StackVet, ConfigVet, and AgentVet at the owner's word, checked against `main` at `a2d694c`; the owner asked for the review's findings to be fixed in its order of priority. Written with its fix, not before: the repository is public, and `SECURITY.md` asks that a fault of this kind not be described in the open while it stands.

**What happens.** The files `sv` walks to are never read through a link and never past a size (`sv_scan::files`). The files it opens by name were read with a plain read: `stackvet.toml`, a package's manifest, a lockfile, `.gitignore`, the security notes. In a folder somebody else prepared, `stackvet.toml` as a named pipe left `sv check` waiting forever; as a link to `/dev/zero` it ran the computer out of memory; and as a link to a file elsewhere it had a line of that file quoted in the error. Each reproduced.

**What to do.** One reader for a file opened by name: a plain file only, up to a size.

**Built, 23 December 2026.** `sv_frameworks::plain` reads a file only when it is a plain file of at most 32 MB, looking before it opens (so a pipe is never opened and a link never followed) and again once open; 53 reads of the app's own files by name, in `sv-manifest`, `sv-scan`, `sv-run`, `sv-check`, `sv-cli`, and `cv-cli`, go through it (ADR-164). A link at one of those names is already listed in the report as a link met and not followed. Tests: `crates/sv-frameworks/src/plain_tests.rs` and `crates/sv-cli/tests/files_by_name.rs`, which gives `sv check` two minutes and fails when it is still going. With the reader made a plain read again, two of its three tests fail by running out of time. Not done: the reads of `sv`'s own files (its data, its history, a report it wrote) are as they were; they are not the app's to plant.
