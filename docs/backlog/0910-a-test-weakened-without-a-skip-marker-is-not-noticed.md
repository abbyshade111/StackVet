# A test weakened without a skip marker is not noticed

**Status:** claimed by the cloud session of the 23 December review (claude/funny-thompson-4fr82v), 24 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 6). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is a family of new
detectors.

**What happens.** `av` lists a test skipped with a marker. It does not notice a test script changed to do less,
`passWithNoTests`, or `|| true` added to a workflow's test step.

**What to do.** A detector for each, listed with the markers.
