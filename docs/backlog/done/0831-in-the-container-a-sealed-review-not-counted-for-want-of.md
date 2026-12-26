# In the container, a sealed review not counted for want of trusted keys says to run sv review, not to connect with --keys

**Status:** done, 2026-12-26

Found 19 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`; see backlogs 0820 to 0829), using Homebrew's `sv` and `av` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Checked against `main` at `f5fe520bb` before filing.

**What happens.** The owner sealed a false alarm with `sv review` at their terminal (`ast.sql-built-by-hand`,
`by = "owner"`, a signed `v3:` seal). Their terminal `sv report` set it aside. `stackvet_check` from the MCP container
still listed the finding, showed "set-aside (0)", and put the sealed entry among "Reviews in stackvet.toml that were
not counted". It also kept V1.2.4 as needing attention. So an AI coding tool reading the check sees a decision the owner
already made as still open, and may "fix" code the owner cleared.

**Why, very likely.** The app's `.mcp.json` mounts only the app's folder and the loop-notes folder, not the list of
trusted keys. Without the list, a signed seal is not counted (`Unrecorded::NoTrustedList`,
`crates/sv-check/src/seal.rs`, about line 652). The way to give the container the list exists: `sv connect --docker
... --keys DIR` (backlog 0581). Not confirmed by running the container on this app. The two builds were also different
commits (backlog 0826).

**What is wrong on `main`.** The reason printed beside the entry says "run `sv review` once on this computer, or set
SV_TRUSTED_SEALS". In the container that does not help: `sv review` there cannot see the owner's key, and the variable
is not passed in. And nothing at setup says that without `--keys` the owner's sealed reviews will not count in the
container.

**What to do.** In the container, give the reason that fits: this container was started without `--keys`, so it
cannot check the owner's seals; reconnect with `sv connect <tool> --docker <path> --keys <the key folder>`. Say this once
at the top of the check's not-counted section rather than on every entry. Consider whether the setup prompt and `sv
connect --docker` should offer `--keys` by default when the key folder exists.

**More evidence, 19 December 2026 (still open).** With `sv`'s MCP image `904046d`, and the app's `.mcp.json` mounting
the owner's list of trusted keys by hand (`~/.config/stackvet/allowed_signers` at
`/sv-config/stackvet/allowed_signers`, read-only, with `XDG_CONFIG_HOME=/sv-config`), the owner-sealed
`ast.sql-built-by-hand` review (`v2-6043acbd12640ba6`) was set aside, its seal read as `signed`, `from:
this-computer`. The app's seven other sealed reviews, all of Semgrep findings, were listed as not counted, each "not
looked for this time (outside tools left out with --no-tools)": the MCP server runs no outside tools, so their
findings never came up. That is not about the seal. So giving the container the trusted list fixes what was seen.
The wording this item asks for (say the container was started without the keys, and how to connect with `--keys`) is
still open. The reasons could be read only from `report.json` (backlog 0840).

**Built in part, 21 December 2026.** In the container, `stackvet_check` says once, before the reviews that were not
counted, that the container was started without the list of trusted keys (`sv connect` without `--keys`), so it cannot
check the owner's seals though their own `sv report` counts them, and how to connect it again with `--keys`; each such
entry points there in place of advice that cannot help in the container (`not_counted_here`,
`crates/sv-cli/src/mcp/check_text.rs`; the reason's text is shared from `crates/sv-check/src/seal.rs`). Outside the
container the lines stand as written. Tests: `crates/sv-cli/src/mcp/not_counted_container_tests.rs`. What remains is
whether the setup prompt and `sv connect --docker` should offer `--keys` by default when the key folder exists.

**The owner's choice, 26 December 2026.** Asked, with a recommendation for each item that waited on a decision, the owner answered "I agree with all of your recommendations." The recommendation here was: yes, offer the trusted keys to the container by default when the key
folder exists. `sv connect --docker` can be built by any session; the setup prompts are code-owned, so a session on
the owner's Mac changes those.

**Done, 26 December 2026.** On the person's own computer, `sv connect --docker` gives the container the list of
trusted keys in their key folder without `--keys` being typed, when the list is there; `--no-keys` leaves it out,
and the line beside the settings says which happened. In the container `sv` cannot see their folders, so nothing is
given by default there and the line says to name the folder with `--keys`. The setup prompt already makes the list
and passes `--keys` itself, so nothing in it wanted changing. A list in the app's folder is never the one given
(ADR-101, Later, 26 December 2026; ADR-169). Tests: `crates/sv-cli/tests/connect_keys_by_default.rs`.
