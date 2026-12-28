# The OSCAL export dates a person's word by the run, so old evidence looks new

**Status:** done, 28 December 2026

**Found** 28 December 2026, at the owner's word ("work from the perspective of the user and the integration into
processes like RMF/System Security Plan management"), by running `sv` (`ebe1f6629`) on a throwaway app with a
throwaway signing key, and by reading how the owner's continuous-authorization pipeline and SSP tool use what `sv`
writes.

**What happens.** Each observation's `collected` is the time the run started (`crates/sv-report/src/oscal.rs`, `"collected": started`). That is right
for a check `sv` ran and wrong for a person's word. A check made by hand on 20 December 2026 was exported as collected on 28 December. An answer can
be 90 days old, or older for a design answer. Whoever measures the age of evidence by that date, which is what it is for, is told it is fresh.

The observation also leaves out what the report has: the day, and what the person wrote. An assessor reading "Their word" cannot see the word.

**What to do.** For *checked by hand*, *attested*, and *documented*, give the day the person recorded it when it is known, and say so in words when it is
not, never the run's day in silence. Add the person's own words, whether the entry was signed, and the day it lapses (OSCAL's `expires`).
ADR-156 governs this and gains a Later entry.

**Done** 28 December 2026 (ADR-156, Later). An answer to a design question or in the security notes has no day to give, which the export says; backlog 1006 would record one.
