# The check for long files and long functions cannot fail

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 5). The owner's
word was to fix what the review found in its order; this one is filed, not built, because making it fail in CI is a
workflow change, which is the owner's.

**What happens.** `tools/long_files.py` runs weekly and always exits 0, so the 100 functions over 150 lines grow
without anything saying so.

**What to do.** A file listing today's long functions and their lengths. The script fails when a listed function grows
or a new one passes 150 lines, and a pull request that shortens one updates the list.
