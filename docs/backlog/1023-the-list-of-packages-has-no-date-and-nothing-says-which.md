# The list of packages has no date, and nothing says which commit it is of

**Status:** claimed by the cryptography list session, 29 December 2026

**Found** 28 December 2026: the session that reads `sv`'s lists into the owner's tool for security plans could not tell a fresh list from an old one. Checked: `sv sbom`, and the
`sbom.cdx.json` beside each report, have no `metadata.timestamp` and no `serialNumber`.

**What happens.** A reader cannot tell when the list of packages was made, or for which commit. Two lists of one app cannot be put in order. The cryptography list has the same fault, which
backlog 1021 mends.

**What to do.** Decide whether the packages' list has the time, a serial number, and the commit it was made from. ADR-183 left that file as it was, and `crates/sv-cli/tests/sbom_file.rs`
holds that the report's copy equals what `sv sbom` prints, which a time in each would break: the test would compare them without it. Someone who keeps the file in git would see it change on every
run, which is the reason against.

**Order,** by the owner's word of 29 December 2026: after 1028. That is also the owner's yes to giving the list a time, a serial number, and its commit.
