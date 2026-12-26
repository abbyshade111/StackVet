# Twelve more rules give every finding in one file the same fingerprint, so one review verdict sets them all aside

**Status:** claimed by cloud session funny-thompson, 2026-12-26

**Found,** 26 December 2026, while building backlog 0824, by reading the code (a survey of every rule whose id
starts with `config.`, `sbom.`, `tests.`, or `advisory.`). Two of the twelve were then checked by hand in the code
(`config.certificate-checks-off` and `config.supabase-table-without-rls`); none was tried with a test.

**What happens.** A finding of a rule that does not read a line of code (`reads_code`, `crates/sv-check/src/finding.rs`)
gets its fingerprint from its rule, its file, and its title (`crates/sv-check/src/review.rs`). Where a rule can report
two things in one file under one title, both have one fingerprint, and one `sv review` verdict on one sets aside the
other, and any the rule reports in that file later. Backlog 0824 fixed this for
`config.sign-in-pathway-not-listed` by putting the way in into the title. These twelve have the same shape:

1. `config.mcp-transport-unencrypted` (one finding for each link, `crates/sv-check/src/launch.rs`).
2. `config.mcp-server-unpinned` (one for each launch, the same file).
3. `config.certificate-checks-off` (one for each line, `crates/sv-check/src/cert_checks.rs`).
4. `config.client-tech-unsupported` (several ended libraries in one package.json, or several in one page,
   `crates/sv-check/src/client_tech.rs`).
5. `config.email-sign-in-package` (one for each package in one manifest, `crates/sv-check/src/email_sign_in.rs`).
6. `config.firebase-rules-open` (one for each rule, `crates/sv-check/src/hosted_rules.rs`).
7. `config.supabase-table-without-rls` (one for each table in a migration, the same file).
8. `config.supabase-policy-allows-all` (one for each policy, the same file).
9. `config.secret-under-public-name` (one for each variable name, `crates/sv-check/src/public_keys.rs`).
10. `config.session-timeout-differs-from-policy` (one for each setting over the limit,
    `crates/sv-check/src/session_settings.rs`).
11. `config.turn-relay-reaches-reserved-addresses` (one for each coturn service in one compose file,
    `crates/sv-check/src/turn_relay.rs`).
12. `config.turn-relay-unlimited` (the same).

Not settled by the survey: `advisory.` findings, which could share a fingerprint only if one package and version is
listed twice in the bill of materials.

A neighbor, not the same fault: several rules report one finding for a whole file under one title (most of the
workflow rules, for one). A verdict on that finding keeps matching when a second thing of the same kind is added to
the file later.

**What to do.** Decide first, with a record, between naming the thing in each title (as 0824 did: simple, and the
fingerprint does not move when the line does) and one rule for all of them in `Texts::fingerprint`. Either way
every earlier verdict on these rules stops matching and the finding comes back for review, which is the point: say
so in the release notes. Then a test that would have caught all thirteen: for each such rule, two things in one file
give two fingerprints.

**What must not change.** A finding that is about one thing keeps its fingerprint when its line moves.
