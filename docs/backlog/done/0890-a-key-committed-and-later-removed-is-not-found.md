# A key committed and later removed is not found

**Status:** done, 2026-12-28

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 4). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it changes what `sv` reads
and how long a run takes, which wants a decision record.

**What happens.** `sv` reads git's history only for files named like `.env`. A key pasted into `settings.py`,
committed, and taken out in the next commit is still in the repository and is not reported.

**What to do.** Run the existing secret rules over the lines each commit added, within a bound on commits and bytes,
and report a key with the commit it arrived in. Small to medium.

**The owner's choice, 26 December 2026.** Asked, with a recommendation for each item that waited on a decision, the owner answered "I agree with all of your recommendations." The recommendation here was: yes, within a cap on commits and bytes, reading only the local
repository. It changes what `sv` reads and how long a run takes, so it gets a decision record with the build.

## Done, 28 December 2026 (cloud session funny-thompson)

Built as `config.key-in-history` (`crates/sv-check/src/key_in_history.rs`, `crates/sv-check/src/git_history.rs`), with
ADR-172 for what is read, the limits, what is left out, and what is not seen. It reports and credits nothing.

Two faults found on the way are fixed in the same pull request: `config.secrets-file-committed` passed an app whose
`.env` was added and taken out on a branch before the merge, and the reading of commits lost the name of a file with
both a space and an accented letter in it.
