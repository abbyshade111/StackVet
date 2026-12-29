# Nothing writes the app's cryptography as a list a program can read

**Status:** done, 28 December 2026

**Found** 28 December 2026: the owner asked whether `sv` should write other bills of materials, such as one for cryptography or for hardware, and after hearing what each
would take, said to add this one ("I agree, yes please").

**Order,** by the owner's word of 28 December 2026: after 0997.

**What happens.** `sv` drafts a cryptographic inventory from the code (`crates/sv-check/src/crypto_inventory.rs`, backlog 0494): where the app hashes, encrypts, signs, or
makes keys, the files named as keys, the cryptography libraries, and the settings it reads secrets from. It is shown only beside a question in the security notes. V11.1.2 asks for
a cryptographic inventory that is kept up to date, and V11.1.4 for a plan to move to new standards, such as post-quantum cryptography.

**What to do.** An optional file, written only when asked for, in CycloneDX's form for cryptography (a cryptography bill of materials, or CBOM):

- each algorithm `sv` can name from the code, with its mode and key size where the code says them, and each place it is used. A call whose algorithm the code does not say is
  listed as one `sv` could not name, never guessed;
- the cryptography libraries, and the key files and settings by name only. No key, and no part of one, is read or written;
- which algorithms a large quantum computer would break, such as RSA and elliptic curves, each from a published source the file names;
- in the file itself, what was not seen: keys in a cloud key service, TLS set at the host, cryptography inside compiled packages, languages not read, and any place left out. The
  draft shown beside the question keeps 25 places of each kind; the file keeps them all.

**Check first.** CycloneDX added cryptography in version 1.6, and `sv` writes its bill of materials as 1.5. Decide whether the packages' file moves too, and check the output against
the published schema, as the OSCAL export is.

**What it must not do.** Credit V11.1.2, V11.1.3, or V11.1.4 because the file exists. It is a list to start from, and it does not know what each key may be used for. Its decision
record says so, and a test holds it.

**Done** 28 December 2026 (ADR-183). `sv sbom --crypto` prints the app's cryptography as CycloneDX 1.6: each algorithm the code names, with every place; each use whose algorithm it does not
name; key files and secret settings by name only; the cryptography packages; and what is known to be missing. It never says it is complete, and no requirement's status changes because
of it, which a test holds. The packages' list stays at 1.5 and is unchanged. The output is held to CycloneDX's own schema. Run on this repository and on seven packages others wrote, it showed
three gaps that the tests written first had not: Rust's Ed25519 and AES, named by the package and not by a call, were missing; a hash handed on without being called was said not to be
named; and an HMAC given a bare `sha256` lost its hash. All three are read now. The guide is `docs/LISTS-FOR-PROGRAMS.md`.
