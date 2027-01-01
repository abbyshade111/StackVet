# Only four readers are fuzzed

**Status:** partly done: fuzzing targets for the readers that have none, and the weekly run's list of them: code-owned, so a Mac session opens that pull request

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 3). The owner's
word was to fix what the review found in its order; this one is filed, not built, because the weekly fuzz run is a
workflow, a code-owned file; the targets themselves can be written by any session.

**What happens.** The fuzz folder has four targets, run weekly. The YAML reader, the tree walkers, `cv`'s readers, and
`av`'s transcript and HTTP readers take text an app or a tool wrote and have none.

**What to do.** A target for each of those, and a 60-second run on any pull request that changes a reader. The targets
first; the workflow is the owner's or a Mac session's.

**Built, in part,** on 1 January 2027: a short search in the ordinary tests, on every pull request (ADR-077, Later, 1 January 2027).

- **What it does.** It takes the files the tests themselves write, damages one in each folder, and gives the folder to `sv report`, `cv check`, and the scan both start from; and damaged text to the readers of other programs' output, of YAML, and of `av`'s commands, sentences, and records. About 220,000 readings in under half a minute here. None crashed.
- **What it can find.** Of four everyday faults put into the readers, a run caught two. The crash in `cv`'s Laravel reader that backlog 0883 fixed, put back, was met after 61,000 folders made from the two test files that matter: so by a long run, and not by an ordinary one. `SV_DAMAGE_SECONDS=60` makes a run long.

**What remains.** The fuzzing targets themselves: YAML, the syntax tree readers, `cv`'s readers, and `av`'s transcript and HTTP readers.
