# sv review does not say what it will ask, what it signed, or how to take it back

**Status:** done, 28 December 2026

**Found** 28 December 2026, at the owner's word ("work from the perspective of the user and the integration into
processes like RMF/System Security Plan management"), by running `sv` (`ebe1f6629`) on a throwaway app with a
throwaway signing key, and by reading how the owner's continuous-authorization pipeline and SSP tool use what `sv`
writes.

**What happens.** The owner ran `sv review` to accept four findings. It offered none of them, since they had no entry in `stackvet.toml`, and went on
to other questions and the checklist. Nothing at the start said so, nothing at the end listed what had been signed, and the way back was to throw
the file away with git. The last report had no advisory data, so the four findings were not in it either, and that was not said.

**What to do.**

- **At the start,** what is waiting, by kind and count, and what is not: findings with no entry, and families the last report did not look for
  (`examined`, state `not-run`).
- **At the end,** every statement signed in this run, in one sentence each, before the report is written again.
- **A way back:** take one or all of this run's entries out again.

**Order,** build after 0992.

**Done** 28 December 2026 (ADR-175). Entries signed in an earlier sitting can be changed or taken back too, with `sv review --signed`.
