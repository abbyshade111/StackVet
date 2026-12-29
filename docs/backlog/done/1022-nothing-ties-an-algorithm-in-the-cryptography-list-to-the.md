# Nothing ties an algorithm in the cryptography list to the library it comes from

**Status:** done, 28 December 2026

**Found** 28 December 2026: the owner had `sv sbom --crypto` read by the session that connects it to the owner's own tool for security plans. Its feedback called this the most valuable
fact missing. The owner said to build it next ("Library link first").

**Order,** by the owner's word of 28 December 2026: after 1021 and before 1012.

**What happens.** The list names each algorithm the code uses and, apart from them, each cryptography package. Nothing says which package an algorithm comes from. A security plan is
usually asked which module does the encryption, and whether that module is validated, before which algorithm it is.

**What to do.** Say which package, or which language's own library, each algorithm is used from, in the field CycloneDX has for it (`dependencies`, with `provides`):

- only where the code says so: the call names the package (`ed25519_dalek::`), or the file imports the name it calls from it. Two packages can offer one algorithm, so the algorithm's name alone
  ties it to nothing;
- a language's own library, such as Node's `crypto` or Python's `hashlib`, as a component of its own, since it is not a package and has no line in a lockfile;
- a use whose library the code does not show says that, and is not tied to a likely one.

**What it must not do.** Say or suggest that a module is validated. That is looked up by its exact version and build, which code does not show, and the file says so. CycloneDX itself says
that `provides` does not mean the implementation is the one in use, so the place of each use says which library it is from as well.

**Done** 28 December 2026: ADR-183's second entry of this date. On this repository every real use names its library, and the 19 that do not are `sv`'s own patterns and tables of names. Trying it on the
examples showed two more faults, mended here: a call after `!`, as in `if (!crypto.verify(...))`, was not placed, and Rust's `pbkdf2` was not listed.

**Not done:** Java and .NET packages are not in the app's lists of packages, so a use from one of those (Bouncy Castle, say) is said not to be shown.
