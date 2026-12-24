# There is no one set of hostile folders that every reader must pass

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 2). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is new test support
shared by three programs and wants a pull request of its own.

**What happens.** Backlogs 0851, 0854, 0857, and 0858 were each one missing test folder: a link where a file was
expected, a setting spelled another way, a file nested thousands of levels deep, a file read by name through a link.
Each was fixed with a test of its own, in one program, and the other two programs were not asked the same question.

**What to do.** One set of folders (links, named pipes, very large files, deep nesting, repeated keys, odd spellings,
names with control characters) and one test in each of `sv`, `cv`, and `av` that runs the program over every folder
and holds that it ends, says what it could not read, and writes nothing outside its report folder.
