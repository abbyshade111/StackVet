# Several common claims are not read

**Status:** partly done: The first claim, that StackVet's check found nothing, is built (ADR-159, Later, 25 December 2026). The rest are not read: lint is clean, it builds, installed X, reverted, and added tests for Y. Each wants its witness chosen, as the first did. Also open: reading the sealed report as a second witness.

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

**The owner's word, 25 December 2026, on the first claim's witness.** Asked, with the recommendation "count only a
StackVet record made after the last file change; otherwise say 'could not be checked'", the owner answered "I agree
with all your recommendations, please proceed". The first claim is built on that; the other claims stay open here.

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here: a counted check that had findings is not called contradicted, since "clean" can mean "nothing serious". It is called not supported, as `av` does already. Recorded on ADR-159 the same day. Reading the sealed report as a second witness is still open.
