# A commit counts as the tool's only when its message says so

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 1). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it changes what a claim
rests on and needs a decision record.

**What happens.** `av` takes a commit as the tool's from a trailer in the message, which is the tool's own word. The
hook already notes each commit command the tool ran.

**What to do.** Join the commits the hook noted to git's list, so whose commit it was rests on the harness's record
and not on the message. Small to medium.
