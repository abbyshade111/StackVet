# The cryptography list takes imports and jwt.signature for uses, and misses some

**Status:** claimed by funny-user-view (216226f2), 28 December 2026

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
