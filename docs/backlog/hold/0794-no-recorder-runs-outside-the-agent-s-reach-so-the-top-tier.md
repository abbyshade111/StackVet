# No recorder runs outside the agent's reach, so the top tier of evidence is empty

**Status:** on hold: the owner's word to start it, and for a recorder under another account, an administrator's set-up on the computer

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** ADR-159, decision 3 (the strongest tier is "recorded outside the agent's reach: a sandbox's
network and process log, or a recorder under another account") and decision 12: "A recorder under another account
is the stronger step, and is not in the first build." The owner's answer of 21 November 2026 put it later.

**What was checked.** Every record `av` reads is written by a program that runs as the person the tool runs as.
The report says so wherever it applies, and says of a task file: "The hosts the tool reached: no record read here
shows them, whatever [may] reach says" (`crates/av-record/src/held.rs`). What a script the tool started went on to do
is unseen for the same reason.

**A first step.** A proposal with the owner's choices in it: which witness first (the log a sandbox already keeps of
the hosts and programs a session used, read from a file the owner names; or a recorder under a second account,
which needs an administrator to set up), and what `av` says of a record it cannot tell was kept that way.

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here: no recorder outside the agent's reach for now.
