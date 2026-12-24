# Nothing checks that the tests would notice a changed line

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 4). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it needs a new tool in CI
and a workflow, and the owner's word on the time it takes.

**What happens.** The rule here is to break a guard and watch what goes red. It is done by hand, for the lines a
session thinks of. `cargo mutants` does the same for every line, and was not run.

**What to do.** A weekly run of `cargo mutants` over `status_of` and `av-record`, which decide what a report
concludes, with the surviving changes filed as items.
