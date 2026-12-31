# Rules on shell commands and run-time code report ordinary calls, and miss one that is not

**Status:** done, 2026-12-31

**Found** on 31 December 2026, building backlog 1073, by giving each rule everyday code in the languages that had no sample. Each line here was run and seen.

**Reported, and not a fault.** The rules match a call by its name alone, whatever it is called on.

- `ast.shell-command`, Kotlin: `server.start(wait = true)`, which is how a Ktor server is started, and `Runtime.getRuntime().exec(arrayOf("git", "log", b))`, a list with no shell.
- `ast.shell-command`, C#: `timer.Start(s)`, `thread.Start(s)`, and `Process.Start(new ProcessStartInfo("git"))`.
- `ast.shell-command`, PHP: `$pdo->exec($sql)`, which is a database call; `proc_open(['git', 'log', $branch], ...)`, a list; and `system('ls ' . escapeshellarg($dir))`.
- `ast.shell-command`, Java: `bus.command(b)`, and `exec` given a `String[]`.
- `ast.shell-command`, Ruby: `conn.exec(sql)`, which is a database call.
- `ast.dynamic-code-execution`, PHP: `assert($count > 0)` and `assert($user instanceof User)`, which have run no text as code since PHP 8, and `$twig->eval($x)`.

**Missed, and a fault.** C#'s `Process.Start("cmd.exe", "/c dir " + d)`: only the first argument is read, and it is fixed text. **This is the worse half:** with nothing else
found, V1.2.5 is credited in part for the app that holds it. Take it first.

**What to do.** Ask what the call is made on, as the JavaScript and Go halves of the shell rule do (`modulePatterns`), and read a list as arguments and not a command (ADR-135). For
C#, read the second argument where the first is a shell. Each line above then becomes a sample in `WITNESSES` (`crates/sv-check/src/ast/tests.rs`).

**How it ended,** 31 December 2026 (ADR-135, Later of that day). The miss was wider than C#: ten languages did not see a shell given its command in a list, so that is a rule of its own,
`ast.shell-command-as-list`. The false alarms above are gone, save two. `escapeshellarg` is still reported on purpose, and backlog 1078 says why. And `$twig->eval($x)` was wrongly on this list:
an object's `eval` nearly always runs code, as Redis's does, so it is still reported.
