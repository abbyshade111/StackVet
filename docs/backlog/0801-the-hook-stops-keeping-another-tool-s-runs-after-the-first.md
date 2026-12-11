# The hook stops keeping another tool's runs after the first one that follows an asking, whatever it was given

**Status:** claimed by bold-roentgen, 10 December 2026

Found while building backlog 0800 on 10 December 2026, and tried by hand with the real hook.

**What was seen.** For a tool that is not a command or a file write (a tool server's tool, say), the hook keeps a
line for a run only while an asking for that tool in that session is unanswered (ADR-122, Later, 22 November 2026:
"the record does not become a list of every tool the agent used"). The hook's own idea of "answered" is the rule
backlog 0800 took out of the reader: any run of that tool answers the open asking, whatever it was given
(`hook_record::asked_and_waiting`). Handed a made-up asking for `mcp__x__delete` given `{"id": 1}`, then a run given
`{"id": 2}`, then a run given `{"id": 1}`, the hook kept the asking and the first run, and nothing for the second.

**What that costs.** The reader now leaves the asking listed, with the run of something else beside it, which is
right. But the later run of the very call that was asked about is not in the record, so "the same call ran later in
the same session", which the report shows under "Trying again after a no", is missed for these tools. It needs the
call to run later without a new asking, which happens when the person has since allowed the tool for good.

**A first step.** Have `asked_and_waiting` count an asking as answered only by a run with its fingerprint, as the
reader does, and bound how long an unanswered asking keeps that tool's runs coming (to the session, or to a count),
so that one refusal does not turn the record into a list of every later call to that tool. This changes what the
hook keeps: a dated entry on ADR-122, and **the owner is asked first.**

**The owner's word, 10 December 2026** (asked in the backlog review of that day, with a recommendation): yes: an asking counts as answered only by a run with its fingerprint, and an unanswered asking keeps that tool's runs coming to the end of the session and no further (ADR-122, Later, 10 December 2026). A session may build it, with the as-built entry on ADR-122.
