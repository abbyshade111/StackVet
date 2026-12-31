# A database that has just stopped can be taken for running, and what was asked last is then kept

**Status:** done, 2026-12-31

**Found** on 31 December 2026, when a test of ADR-177's failed once on `main` (the Rust run at c89b4aa99).

**What happens.** After each group of questions `sv` asks Docker whether every database it started is still running, and drops what a group showed
when one was not. A Redis told to stop closes its connections a moment before its container has ended. When `sv` looks in that moment Docker still
says `running`, so the group is kept, and the stop is put down to the next one: the report said "After the last look at whether the app was still
up" where the app had stopped Redis when asked as an MCP server.

**Why it matters.** What the app answered in that group, it may have answered with no database: a finding the app does not deserve, or a refusal
taken for a protection. The moment is short, and how often it is met outside a test is not known.

**What was done meanwhile.** The test's app waits two seconds after stopping its Redis, so the tests no longer meet it. `sv` still can.

**What to do.** Look at whether asking the database itself (a `ping` where Redis or Postgres would answer) beside asking Docker closes it, or whether a
group followed at the next look by a stopped database should be dropped too, since nothing shows which of the two it stopped in. The second needs no
new command and errs toward claiming less. It changes what counts as evidence, so ADR-177 gets a Later entry.

**How.** Pull request 3172: sv asks the database itself beside asking Docker, the first of the two ways named here (ADR-177, Later, 31 December 2026).
