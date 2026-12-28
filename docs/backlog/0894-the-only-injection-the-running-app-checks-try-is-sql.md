# The only injection the running-app checks try is SQL

**Status:** claimed by cloud session funny-thompson, 2026-12-28

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 8). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each probe is new evidence
and needs a decision record and care that it cannot harm the app's data.

**What happens.** There is no probe for template injection, command injection, or a path that climbs out of a folder
on a read, and no test of a signed token whose key type was swapped.

**What to do.** One probe for each, read-only, against the app `sv` itself started and never a public address.

**The owner's choice, 26 December 2026.** Asked, with a recommendation for each item that waited on a decision, the owner answered "I agree with all of your recommendations." The recommendation here was: yes, one read-only probe for each, only against the app `sv` itself
started and never a public address. Each probe is new evidence and gets its decision record with the build.
