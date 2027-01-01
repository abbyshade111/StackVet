# Nothing stops a key before it is committed

**Status:** done, 31 December 2026

**From** backlog 0897, which lists it among the smaller things `sv` does not do yet and asks that each be an item of its own. Proposed as ADR-195.

**What happens.** `sv` finds a key in the app's files, and one that was committed and later taken out. Both are after the fact: once a key is in a commit that was shared, every copy of the repository holds it, and the only fix is to replace the key. A
pipeline finds it later still. Nothing in `sv` looks at a commit before it is made.

**What to do.** A command that looks for keys in what the next commit would add, and ends in a way that a git hook can stop on; and the hook itself, for the person to put in place.

**What could fool it,** each tried on 31 December 2026 with git 2.54.0:

- A file changed after `git add`: what is committed is the version that was added, and not the one on disk.
- `git commit -a`: git gives the hook a temporary list of what goes in (`GIT_INDEX_FILE`), and the usual one is still the old one.
- `git commit --no-verify` skips every hook. So the hook shows nothing to anybody else, and can credit no requirement.

**Built,** 31 December 2026: `sv staged`, and `sv staged --hook`, which prints the hook and never writes it (ADR-195, the owner's choices). A key stops the commit; what could not be looked at is named and let through. **Not tried:** the hook on Windows.
