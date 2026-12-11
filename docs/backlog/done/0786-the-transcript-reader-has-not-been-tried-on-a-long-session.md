# The transcript reader has not been tried on a long session whose history was summarized

**Status:** done, 11 December 2026

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** ADR-159, Later, 9 and 10 December 2026, under "Not tried": "a long session, or one whose
history the tool had summarized", and "One session only, of a few minutes, following a script. What a tool says
unprompted over a long piece of work will hold sentences no rule here was written for."

**What was checked.** Every real session the readers have seen is a few minutes long and under 120 lines of the
session's file. Backlog 0771's last part holds the command-line tool, PowerShell, and another version of Claude
Code; it does not hold this.

**A first step.** A session made for the purpose in the practice app, long enough that Claude Code summarizes its
history, then `av report --transcript --hook-record` on its file: is every line still read, are claims from before
the summary still placed among the commands, and does a claim repeated inside the summary's own text come out as a
second claim? **It spends some of the owner's usage, so ask before running it.** The owner's own long sessions are
never used for this.

**The owner's word, 10 December 2026** (asked in the backlog review of that day, with a recommendation): yes, one long session, in the practice app only, never the owner's own sessions (ADR-159, Later, 10 December 2026).

**What the practice session showed, 11 December 2026** (the owner's word that day: "Yes, start both"; ADR-159,
Later, 11 December 2026, "what two practice sessions showed"). One session in the practice app, Claude Code
2.1.345, summarized five times over sixty long commands. Every line was read (1,239 lines, 8.2 MB). The claims
made before the first summary were placed among the commands as in a short session. No claim repeated in a
summary came out as a second claim: the summaries repeat "tests pass" thirty-one times, and the report holds the
tool's own five claims. Claude Code adds a summary to the file and takes nothing away.

One fault was found, by a made-up session and not by the real one: a summary was taken for the person writing,
so it began a turn, and a file written before it and then said to be unchanged read as "not supported" where it
should read "contradicted". Fixed here, and held by four made-up sessions and a test of the reader.
