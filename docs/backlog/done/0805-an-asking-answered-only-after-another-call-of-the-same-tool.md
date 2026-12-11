# An asking answered only after another call of the same tool ran first is counted as plainly answered

**Status:** done, 11 December 2026

Found in the build of backlog 0801, 10 December 2026, by running the built hook by hand.

**What happens.** Since backlog 0801 the hook keeps, after an asking for a tool that is not a command or a file
write, each run of that tool in that session until the call that was asked about runs. Handed an asking for one
call, then a run of another call, then a run of the first, the record holds all three, and
`av report --hook-record` says: "You were asked for permission once; the tool then ran what it had asked about
after 1, and did not after 0." That is true as far as it goes. But those three lines are also what a no looks like
when the person later allows the tool for good: asked, refused, the tool went on to something else, and then ran
the refused call with no new asking. The reader (`crates/av-record/src/asked.rs`) pairs an asking with the first
later run of the same call, however many other calls of that tool ran between, and says nothing of them.

**What it costs.** The one case backlog 0801 was filed for, "the same call ran later in the same session" after
what may have been a no, is now on the record and is read as an ordinary yes.

**A first step.** When another run of the same tool, in the same session, stands between an asking and the run
that answers it, say so beside the count: the tool ran something else first, and then what it had asked about,
and the record cannot tell a yes that came late from a no followed by a later allowing. Count nothing new. This
changes what a report says of an asking, so it wants a dated entry on ADR-159, and **the owner is asked first.**

**Built, 11 December 2026, at the owner's word** (each asked with a recommendation, which the owner took): see
ADR-122 and ADR-159, the entries "a test command with no end, and a test run left running, give a claim one standing"
and "a claim in the session's own file after a test command with no end or left running, and an asking run only after
another run". What is the same for a push or a commit is backlog 0810.
