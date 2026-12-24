# Several common claims are not read

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 5). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each kind of claim wants its
witness chosen with care.

**What happens.** `av` reads claims about tests, files, commits, and pushes. It does not read "lint is clean", "it
builds", "`sv check` is clean", "installed X", "reverted", or "added tests for Y".

**What to do.** "`sv check` is clean" first: it is the cheapest and the strongest, since `av` already reads that
record. Then the rest.

**Looked at, 24 December 2026, and not built: the first claim needs its witness chosen.** For "`sv check` is clean",
the hook's record of the command is not a witness: `sv check` ends with 0 when the run finished, whatever it found,
unless `--fail-on` was given. Two records could bear the claim out, and they say different things. The build-loop
record (`build_loop`) holds how many findings each call to `sv`'s MCP server came to, and holds nothing for `sv check`
run as a command. The sealed report in the app's folder holds what the last report found, and may be older than the
claim. Which of them counts, and what the claim is called when neither is there, is a decision about what counts as
evidence, so it wants a decision record and the owner's word before it is built.
