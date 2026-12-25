# cv verify says nothing has changed a report without saying what its seal rests on

**Status:** claimed by cloud session funny-thompson, 2026-12-25

**Found,** 23 December 2026, while building backlog 0860, by reading; not built there.

**What happens.** `cv verify` says "nothing has changed it since" of a report whose seal holds
(`crates/cv-cli/src/main.rs`). Its seal is made the way `av`'s is, with a key kept in a plain file that anything
running as the owner can read, so the sentence says more than the seal shows, as `av verify`'s did before backlog
0860. What `sv`'s own check of a report says was not looked at.

**What to do.** Say what the seal rests on after the sentence, in the words `av verify` now uses, from one place all
three tools share; look at what `sv` says of its own sealed reports at the same time.
