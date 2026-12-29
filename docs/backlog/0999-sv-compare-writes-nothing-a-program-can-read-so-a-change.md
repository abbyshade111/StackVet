# sv compare writes nothing a program can read, so a change that matters cannot reopen the security plan

**Status:** claimed by user-and-rmf, 29 December 2026

**Found** 28 December 2026, at the owner's word ("work from the perspective of the user and the integration into
processes like RMF/System Security Plan management"), by running `sv` (`ebe1f6629`) on a throwaway app with a
throwaway signing key, and by reading how the owner's continuous-authorization pipeline and SSP tool use what `sv`
writes.

**What happens.** `sv compare` tells well what changed. For an app that gained an MCP server and an outside sign-in it listed each requirement that
began to apply. It prints that for a person and has no form a program reads.

**What it means.** Under the Risk Management Framework a significant change means looking at the system security plan again. A new way to sign in, a new
kind of data, or a new outside service is that kind of change, and `sv` sees it in the commit that makes it. Today nobody is told.

**What to do.** `sv compare --json`: what `stackvet.toml` now says that it did not, the requirements that began or stopped applying, those that moved,
and the NIST SP 800-53 controls each relates to from `data/asvs-800-53-crosswalk.json`, named as "read this part of the plan again" and never as met or
unmet. A pipeline can then open a review of the plan. `sv` decides nothing about what is significant.
