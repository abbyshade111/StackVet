# The cryptography list takes imports and jwt.signature for uses, and misses some

**Status:** done, 28 December 2026

**Found** 28 December 2026: the owner asked to see `sv sbom --crypto` run on this repository, and reading the result against the code showed four faults. Asked whether to fix them before
1012, the owner said "Fix them first".

**Order,** by the owner's word of 28 December 2026: before 1012.

**What happens.** Of the 23 uses the list said it could not name here, two were real.

1. An import is listed as a use. `import { createHash } from 'node:crypto'` is "algorithm not named", even when the next line names SHA-256, and the list is then `incomplete`. Many
   JavaScript apps import by name.
2. `jwt.signature`, a token's own signature being read, is taken for `jwt.sign`: the pattern does not end at the end of the word.
3. bcrypt-pbkdf, which `crates/sv-check/src/ssh_format.rs` calls to open an SSH key with a passphrase, is listed as a package and not as an algorithm.
4. A test written inside a Rust source file, under `#[cfg(test)]`, is read as the app, though a file of tests is left out.

The first, second, and fourth are in the draft beside the key-management questions as well (`crates/sv-check/src/crypto_inventory.rs`), which the list takes these lines from.

**What to do.** Mend all four where both read them, with tests made of whole files, imports and all: the tests there now give one call at a time, which is why none of this was seen. For the
fourth, use the reading of tests inside a file that findings already use (`crates/sv-check/src/finding.rs::rust_test_lines`), not a second one.

**What it must not do.** Hide a real use. An import line that also calls something is still read, and a name imported and used where `sv` cannot name the algorithm is still listed, at the
place it is used.

**Added** 28 December 2026, from what the owner's session for security plans said after reading the list, and from trying whole files: a name imported from `hashlib` and then called was
missed; a signing call was listed twice, with its hash said to sign; the list had no date; its caveats were only in fields `sv` made up; AES in counter mode had no mode; and a key on
a curve was called "EC key". Tying each algorithm to its library is an item of its own.

**Done** 28 December 2026: all of it, in ADR-183's entry of this date. On this repository the list went from 23 uses not named to 19, of which 2 are real and 17 are `sv`'s own patterns,
which look like calls. Every place that left the list was read: each was an import, a token's own signature, or a test.
