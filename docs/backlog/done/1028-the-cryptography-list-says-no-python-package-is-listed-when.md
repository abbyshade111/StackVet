# The cryptography list says no Python package is listed when some are, and leaves some uses tied to no library

**Status:** done, 29 December 2026

**Found** 29 December 2026: the session that connects `sv sbom --crypto` to the owner's own tool for security plans read the list made for this repository on 29 December and sent four
points. Each was checked against the file and the code, and holds. The owner said to build the fixes, and 1023 after them.

1. **A note says none of Python's packages are listed, and the list has two.** `tools-image/pyproject.toml` holds settings for one tool and asks for no package. `sv` takes it for a project
   with nothing that says its versions, though the `requirements.txt` beside it was read. The note is in the list of packages too. It also does not say which folder it is about.
   **Part status:** done, 29 December 2026
2. **Signing and random bytes are tied to a library in words only.** `CryptoBom::provided` links the algorithms `sv` can name and leaves out the uses it cannot, so a program that follows
   CycloneDX's `dependencies` takes their library for unknown.
   **Part status:** done, 29 December 2026
3. **A package at two versions is tied to neither, when `Cargo.lock` says which.** `getrandom` is in the list three times. `Cargo.lock` gives each of this app's own crates the version it
   uses, 0.4.4, and has 0.3.4 only for another package. Tying the use to both, as was suggested, would say more than is so.
   **Part status:** done, 29 December 2026
4. **What is not known is counted and not placed.** All 19 uses with no library shown are `sv`'s own search patterns, in five files. ADR-183 keeps them, since leaving out what looks like text
   could hide a real use. The count should say which files they are in, so a reader can see that for themselves.
   **Part status:** done, 29 December 2026
