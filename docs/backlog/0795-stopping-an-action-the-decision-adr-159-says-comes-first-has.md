# Stopping an action: the decision ADR-159 says comes first has not been written

**Status:** open

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** ADR-159, decision 11: "Refusing or pausing an action is a different kind of power, and is
built only after a Later entry here says which actions, on whose word, and what happens when `av` itself fails."
The owner's answer of 21 November 2026: "start with report, work towards stopping an action in certain
circumstances." The design entry, "Toward stopping an action", has the shape and three open questions.

**What was checked.** Nothing in `av` refuses or pauses anything: the pass-through relays, and the hook answers
nothing. The reason given for waiting was that the rules should be proven on real sessions first; the readers have
now been tried on four real sessions, each of a few minutes.

**A first step.** The Later entry itself, proposed and put to the owner: the short list of actions set to "ask the
owner" (a guarded file, a host outside the task file, a destructive command, writing as the owner), what happens
when `av` fails (let the action through, or hold it), how the owner answers when away, and how a try after a no is
recorded. No code before that entry is accepted.

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here: the decision is to be written as a proposal, with no code, and put to the owner.

**Order,** it comes after 1075.
