# sv probe does not compare the address curl connected to with the ones it checked

**Status:** done, 2026-12-26

**Found,** in the deep review of 23 December 2026 (its item S17), by reading; the nearer fix is backlog 0863.

**What happens.** `sv probe` looks a host name up once, refuses an address that is not public, and holds curl to what
it found with `--resolve`. The hold works only if curl asks for the name as `sv` wrote it. Backlog 0863 refuses the
names known to be read another way. Nothing checks afterwards that curl connected where it was held: a name curl reads
differently in a way nobody has thought of yet would again be looked up by curl itself.

**What to do.** Ask curl for the address it connected to (`%{remote_ip}` in `--write-out`, which
`crates/sv-check/src/production.rs` already uses for the certificate) and, when it is not one of the checked
addresses, throw the answer away and say the probe could not be held to the address it checked.

**Built,** 26 December 2026 (ADR-027, Later, of that day).

- Every request asks curl for the address it connected to, and an answer from an address that was not checked is
  thrown away before it is read (`held`, `crates/sv-check/src/production.rs`). So is an answer that names no address.
  A failure that names none stays the failure it was: curl connected nowhere.
- The stapling question and the old TLS one are held the same way, where curl names the address after a handshake
  fails: its words about it would otherwise be read as the site's.
- The first answer from elsewhere ends the probe with one not-assessed line, and the command says its request went
  to an address it had not checked in place of "could not reach that address". Exit 2.
- **Measured on the real curl (8.5.0), against a listener on this machine:** an answer names the address; a refused
  connection names none; a handshake that fails after connecting names it. **On the checks' machines the curl named
  none after a failed handshake,** which the first run of this pull request's checks showed: a test of the real curl
  there failed, and was replaced by one with a stand-in (`crates/sv-check/tests/probe_connected_curl.rs`). On such a
  curl a failed handshake is held by `--resolve` alone, as before.
- **A guard caught the shared stand-in on the same run:** its source, inside `sv`'s own, ended with the call
  `crates/sv-cli/tests/one_way_out.rs` forbids there. It now ends by returning its exit code.
- **The stand-ins say where they connected,** as curl does: the compiled one is now shared
  (`sv_cli::test_support::curl_stand_in`, in place of two copies), and the two shell ones end with
  `sv_check::test_support::stand_in_curl_says_it_connected_to`.
- **Not verified:** that any name gets past the hold today (none is known); IPv6 against a real listener; the two
  handshake questions against a real curl, and on Windows.
