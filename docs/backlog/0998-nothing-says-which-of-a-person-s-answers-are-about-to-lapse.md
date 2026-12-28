# Nothing says which of a person's answers are about to lapse

**Status:** claimed by the Claude Code session on the owner's Mac that built 1010, 28 December 2026

**Found** 28 December 2026, at the owner's word ("work from the perspective of the user and the integration into
processes like RMF/System Security Plan management"), by running `sv` (`ebe1f6629`) on a throwaway app with a
throwaway signing key, and by reading how the owner's continuous-authorization pipeline and SSP tool use what `sv`
writes.

**What happens.** An accepted risk, and a check by hand, lapse after 90 days. The report says so once they have. Nothing says it beforehand, so in a
pipeline an acceptance that held yesterday is an open finding today, with nobody warned.

**What to do.** Put the day each entry lapses in `report.json`, list those due in the next 30 days in the report and at the start of `sv review`, and
offer to renew one only by showing it again in full, never all at once. This is the calendar a continuous-monitoring plan needs.
