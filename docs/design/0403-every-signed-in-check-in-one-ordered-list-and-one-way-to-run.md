# Every signed-in check in one ordered list, and one way to run it (29 December 2026)

Sixty-five checks ask the running app things as somebody signed in. They were called in turn by one function of 785 lines
and a second it had grown into. Around each call, by hand, went the check's name, the requirements it speaks to, a macro that
timed it and held it to saying what it found, and on some a word for the runs where a proxy signs people in. A test read the
file as text to see that no call had been written without the macro (backlog 0868).

**Now each check is an entry in one list** (`crates/sv-check/src/signed_in/suite.rs`): its name, what it speaks to, whether
it may say nothing, whether it is asked of an app a proxy signs people in for, when else it is not asked, and its run. The
list is in the order the checks are asked, and each entry says why it stands there: signing out ends the first user's
session, so what needs that session comes before it, and the check that sets out to be refused comes last. One runner
(`guard.rs`) does the rest for all of them. There is nothing to forget, because an entry with a part missing does not
compile, so the test that read the source is gone.

**What is not in the list** is what the checks stand on: the accounts, the private pages refused to a stranger, and the first
user signed in and shown to be (`start.rs`). When one of those does not hold, no check can say anything. One step stays in
the loop itself: after the check that waits out the session timeouts, the first user is signed in again.

**Nothing a report says was meant to change, and that was measured.** A recorder, not kept, wrote down every request in
order and every finding, credit, line not assessed, and step, for each run sv-check's tests make of this suite. Old code and
new gave the same in all of them, with random names and measured milliseconds set aside. One thing differs on purpose: every
check is timed now, where the 23 that may say nothing were not, though one of those waits for the app's own token to expire.

**To add a check:** write its function in the file of its area, and one entry in the list.

Not done: the checks still take their settings as separate arguments, as before; changing each one's signature would have
made the comparison above harder to trust, and gains little.
