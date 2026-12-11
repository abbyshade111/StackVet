# A claim the hook kept is not set against the commands in the record when no transcript is read

**Status:** claimed by bold-roentgen, 11 December 2026

Filed while building backlog 0780 (11 December 2026), which is where the gap is said: ADR-122, "as built, the hook
keeps the kind of three more claims", "Not built, and an item of its own if wanted".

**What is there.** For a message of the tool's, the hook keeps the kind of a claim that something was pushed,
that something was committed, or that a file was not changed. `av report` uses those kinds for one thing only: with
both `--hook-record` and `--transcript`, it says when the hook kept a kind and the transcript read holds none
(`crates/av-record/src/kept_claims.rs`).

**What is missing.** With the hook record alone, nothing is said of them. A session whose hook kept "pushed" and
whose record holds no `git push` before it is told to no one unless a transcript is also read, and a transcript is
the tool's own file. The claim that the tests pass is already set against the record this way, with no transcript.

**A first step.** For a kept "pushed" or "committed", say whether the record holds a `git push` or a `git commit`
in that session before the message, as a line to read and never a verdict: the hook keeps the kind and not which
branch or commit, so it cannot say the right thing was pushed. A kept "not-changed" names no file in the record,
so nothing can be set against it, and the report should say so. What a report shows changes, so the claim carries
a proposal.
