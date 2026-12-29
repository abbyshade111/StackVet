# One set of hostile folders that all three programs must get through (29 December 2026)

Four faults the deep review of 23 December 2026 found were each one missing test folder, and each was fixed with a test in
one program while the other two were not asked the same question (backlog 0879).

**Now there is one set and one judge** (`crates/sv-frameworks/src/hostile.rs`, for tests only). Forty-eight folders on Linux
and a Mac, and the 22 of them that need no links, pipes, or odd names on Windows. In most of them every file name the programs look
for (a `Dockerfile`, a `package.json`, a `.env`, and thirty-three more) is made hostile at once: a link out of the folder, a named pipe,
a file of six gigabytes, sixty thousand levels of brackets, the same key twice, and so on. The app's own folder has a name
that clears a terminal's screen. The rest are about names that
write to a terminal, a report folder that is not ours, and a `.git` made to hang git or run something. `sv check`,
`sv report`, `sv sbom`, `sv doctor`, `cv check`, and `av report` are each run over all of them.

**What each run must do:** end by itself with a status that says it finished; name the file it could not read; repeat
nothing a link outside the folder points at; write nothing in the app but its report, and nothing outside; let no name
put a control character, or a line of its own, on the screen or on a page; and print JSON a program can read, where JSON is
what it prints.

**What it found** in the programs as they were:

- `cv check` overflowed its stack on nginx and Caddy blocks tens of thousands deep. Both are read to 100 levels.
- Git waits for good on a named pipe inside `.git`, and nothing limited how long `sv` and `av` waited for git (ADR-032).
- A `Dockerfile` that is a link or a pipe was, to `cv`, no `Dockerfile` at all (ADR-157).
- Terminal control characters in a file's name reached `cv`'s screen and every page of both `sv` and `cv`.
- A line break in a file's name began a line of its own on those pages and in some of `sv`'s lists on the screen, where the
  rest of the name read as the program's own words. Findings, credits, and what was not examined now write it out where they
  are made, so a check written later is covered too.
- `sv sbom` wrote an invisible character in a way JSON does not have, so a package
  with one in its name made a document no program could read. It uses JSON's own escape now, and so do `sv export --oscal`,
  `cv export --oscal`, and `av report --json`, where no such document was seen.

`report.json` still holds each file's name as it is, for whatever opens the file.

**To add a folder:** one entry in the set, and all three programs are asked. A fault of this kind found in one program goes
there, not only into a test of that program.

Not covered: `sv report` starting an app (`--start`), the MCP servers, `cv live`, and `av`'s hook.
