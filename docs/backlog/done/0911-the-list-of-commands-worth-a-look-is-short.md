# The list of commands worth a look is short

**Status:** done, 24 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 7). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it follows backlog 0867,
which moves that list onto the shared reader.

**What happens.** Not listed: reading `~/.ssh` or a `.env` file, sending data out, the other ways to run a script from
the network (`sh -c "$(curl …)"`, `bash <(curl …)`), `git push origin +main`, a cron entry or a shell profile changed,
and `docker run --privileged`.

**What to do.** Add each once the list reads commands through `shell::parts`.

**Built,** 24 December 2026 (ADR-131, Later, of that day), with backlog 0867. Listed now: a private key or a file of
saved sign-ins read or copied; a `.env` file read or copied; a file or a command's output sent to another computer;
something set to run again later (a `crontab`, a service enabled, a line written into a shell's start-up file); a
container started with the computer's own powers or files; a force-push written `+main`; and a download run as `sh -c
"$(curl …)"`, `eval "$(…)"`, or `bash <(curl …)`.

**What is not done.** A download saved to a file and run in the next command is two commands and is not joined. A
program not on the short list of those that print, copy, or pack (an editor, `grep`) that reads a key is not listed.
