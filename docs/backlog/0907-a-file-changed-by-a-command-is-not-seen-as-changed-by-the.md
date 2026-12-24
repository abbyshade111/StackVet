# A file changed by a command is not seen as changed by the tool

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 2). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it changes what the hook
writes and needs a decision record.

**What happens.** `av` knows a file changed when the tool used its edit or write tool. `sed -i`, `git checkout`, and a
script change files without either, so "I did not change X" can be borne out when it is false. This is the largest
hole under that claim.

**What to do.** Have the hook write a digest of the tracked files when a turn starts and when it stops, and compare.
Medium.
