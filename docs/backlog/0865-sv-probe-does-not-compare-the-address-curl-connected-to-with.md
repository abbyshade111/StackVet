# sv probe does not compare the address curl connected to with the ones it checked

**Status:** claimed by cloud session funny-thompson, 2026-12-26

**Found,** in the deep review of 23 December 2026 (its item S17), by reading; the nearer fix is backlog 0863.

**What happens.** `sv probe` looks a host name up once, refuses an address that is not public, and holds curl to what
it found with `--resolve`. The hold works only if curl asks for the name as `sv` wrote it. Backlog 0863 refuses the
names known to be read another way. Nothing checks afterwards that curl connected where it was held: a name curl reads
differently in a way nobody has thought of yet would again be looked up by curl itself.

**What to do.** Ask curl for the address it connected to (`%{remote_ip}` in `--write-out`, which
`crates/sv-check/src/production.rs` already uses for the certificate) and, when it is not one of the checked
addresses, throw the answer away and say the probe could not be held to the address it checked.
