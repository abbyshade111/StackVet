# sv, cv, and av each parse their arguments, and say their exit codes, in their own way

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 5). The owner's word
was to fix what the review found in its order; this one is filed, not built, because it changes every command's front
door and wants a pull request of its own.

**What happens.** None of the three uses a library for its command line, and each wrote its own rules: what an unknown
flag does, whether `--flag=value` is read, what `--help` prints. Exit codes and the macro that cleans output are also
written three times. The sealed report writer was the fourth such copy until backlog 0851 made it one.

**What to do.** One small helper that reads a table of flags (name, whether it takes a value, its help line) and gives
each program the same behavior for unknown flags, `=`, and `--`; and one place for the exit codes the three share.
