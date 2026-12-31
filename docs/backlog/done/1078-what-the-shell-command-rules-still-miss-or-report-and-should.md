# What the shell-command rules still miss, or report and should not

**Status:** done, 2026-12-31

Left over from backlog 1077 (31 December 2026), which reads a shell given its command in a list, and stopped the rules reporting ordinary calls. Each line here was run and seen, save the one that says otherwise.

- **A value quoted for the shell is still reported:** PHP's `system('ls ' . escapeshellarg($dir))`, and by the same reading Python's `shlex.quote` (not run). It was left on purpose. The quoting is
  undone when it stands inside quotes of the command's own (`"grep '" . escapeshellarg($x) . "'"`), and does nothing for a value a second shell reads (`'sh -c ' . escapeshellarg($cmd)`). A rule that
  takes it as safe must turn both of those away.
- **An option between the shell and its `-c` hides it from the list rule:** `["bash", "-o", "pipefail", "-c", cmd]`. In PHP, and in an array given to Java's or Kotlin's `exec`, the older rule still reports it.
- **PHP's own `exec("ls $d")` is also reported as SQL built by hand,** since that rule goes by the name `exec` alone.
- **PHP's `exec` on a connection to another computer** is read only where the variable is named for ssh or sftp.
- **C# was tried on samples alone,** with no real program at hand.

**How it ended,** 31 December 2026 (ADR-135, the second Later of that day). The first three lines are built, and C# was tried on five real programs, which showed a false alarm no sample
had: `Process.Start(psi)` was reported whatever `psi` held, and now what its `FileName` is set to is judged. **Left as it was:** a connection's own `exec` in PHP is still read only where
the variable is named for ssh or sftp, though the built-in `ssh2_exec` is now read. A command put in a name first (`$cmd = 'ls ' . escapeshellarg($d); exec($cmd);`) is still reported, and so
is one with a `$` or a backslash in its fixed text.
