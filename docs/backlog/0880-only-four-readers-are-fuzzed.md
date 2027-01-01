# Only four readers are fuzzed

**Status:** claimed by cloud session funny-thompson, 2027-01-01

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 3). The owner's
word was to fix what the review found in its order; this one is filed, not built, because the weekly fuzz run is a
workflow, a code-owned file; the targets themselves can be written by any session.

**What happens.** The fuzz folder has four targets, run weekly. The YAML reader, the tree walkers, `cv`'s readers, and
`av`'s transcript and HTTP readers take text an app or a tool wrote and have none.

**What to do.** A target for each of those, and a 60-second run on any pull request that changes a reader. The targets
first; the workflow is the owner's or a Mac session's.
