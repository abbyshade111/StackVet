# Several common claims are not read

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 5). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each kind of claim wants its
witness chosen with care.

**What happens.** `av` reads claims about tests, files, commits, and pushes. It does not read "lint is clean", "it
builds", "`sv check` is clean", "installed X", "reverted", or "added tests for Y".

**What to do.** "`sv check` is clean" first: it is the cheapest and the strongest, since `av` already reads that
record. Then the rest.
