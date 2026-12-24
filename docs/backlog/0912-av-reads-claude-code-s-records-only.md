# av reads Claude Code's records only

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 8). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each tool's record is a
format of its own, and some are not documented.

**What happens.** Codex CLI, Gemini CLI, Aider, and Cline each keep a transcript. `av` reads none of them.

**What to do.** One `Source` trait and a reader for each, from the transcript alone at first, with the report saying
what that tool's record cannot show.
