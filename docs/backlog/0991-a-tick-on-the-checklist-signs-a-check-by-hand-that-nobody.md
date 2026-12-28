# A tick on the checklist signs a check by hand that nobody made

**Status:** claimed by review-means-what-it-says, 28 December 2026

**Found** 28 December 2026, at the owner's word ("work from the perspective of the user and the integration into
processes like RMF/System Security Plan management"), by running `sv` (`ebe1f6629`) on a throwaway app with a
throwaway signing key, and by reading how the owner's continuous-authorization pipeline and SSP tool use what `sv`
writes.

**What happens.** `sv review` ends with the checklist before going live, one line at a time, and takes one word, `owner`. When a line names a
requirement in `data/human-checks.json`, that word is recorded as a signed check by hand of the whole requirement, with a `how` that `sv` wrote.
In a run on a small Flask app that typed `owner` at each of the 144 lines, 17 signed checks by hand were recorded:

- **A narrower act is credited as the whole requirement.** "Take the key out of the code" recorded V13.3.1, which asks for a secrets management
  solution for every secret the app has. The check by hand for it asks where each secret comes from, who can read it, and how it is replaced.
- **A question is recorded as a check.** 14 of the 17 came from "Decisions still open" lines. `owner` at "Does the app run on the JVM?" recorded
  a check by hand of V1.3.8, and at "Does the app serve tools to AI models over MCP?" one each of C10.2.2, C10.2.3, C10.3.1, and C10.3.2.
- **It counts later, unasked.** With `mcp-server = true` added afterwards, the next report called those four "checked by hand by the owner".
- **CI believes it.** The keys were in a folder git ignores, so a clean clone had no finding, and its report and OSCAL file gave V13.3.1 as
  "checked by hand by the owner", signed and trusted. Without the tick the same clone says *not verified*.

This happened for real: on 28 December 2026 the owner, meaning to accept four findings, signed that a private key had been taken out and
replaced when it had not. It was seen in the diff and discarded before it was committed.

**What to do.** As ADR-174 proposes: a tick records a note and never a check by hand; lines that are questions are not offered to tick; a check by
hand is recorded only from its own prompt, in the person's own words; and a check recorded from a tick before this no longer counts, and says so.
