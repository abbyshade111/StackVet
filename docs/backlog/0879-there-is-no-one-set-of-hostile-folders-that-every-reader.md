# There is no one set of hostile folders that every reader must pass

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 2). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is new test support
shared by three programs and wants a pull request of its own.

**What happens.** Backlogs 0851, 0854, 0857, and 0858 were each one missing test folder: a link where a file was
expected, a setting spelled another way, a file nested thousands of levels deep, a file read by name through a link.
Each was fixed with a test of its own, in one program, and the other two programs were not asked the same question.

**What to do.** One set of folders (links, named pipes, very large files, deep nesting, repeated keys, odd spellings,
names with control characters) and one test in each of `sv`, `cv`, and `av` that runs the program over every folder
and holds that it ends, says what it could not read, and writes nothing outside its report folder.

**Tried first, on 29 December 2026,** with about 40 such folders made by a script and the programs as they were on `main`.
Most held: nothing was written outside the report folder, no link out of the folder was followed, and a report folder
that is a link, a pipe, or somebody else's was refused. Three things did not:

- `cv check` ends with a stack overflow on an nginx configuration or a Caddyfile with tens of thousands of blocks inside
  one another.
- `sv check`, `sv plan`, `sv doctor`, `sv report`, and `av report` never end when a file git reads inside `.git` is a named
  pipe: git waits on it for good, and nothing limits how long `sv` waits for git.
- A file name with terminal control characters in it reaches the screen from `cv check`, and the Markdown and HTML pages of
  both `sv` and `cv`, as it is. On the screen `sv` already writes such a character out.

The fixes for these three go in the same pull request, with the folders that show them.
