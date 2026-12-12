# A push or a commit left running, or with no end, is said two ways when the session's own file is read

**Status:** done, 11 December 2026

Found on 11 December 2026 while building backlog 0803 and 0808, which did this for a claim that the tests pass and
not for a push or a commit: the owner was asked about the tests only.

**What happens.** With `av report --hook-record --transcript`, a claim in the session's own file that something was
pushed or committed, after a `git push` or `git commit` Claude Code left running, is "could not be checked"
(`crates/av-record/src/claims.rs`, `stands`). The same claim, kept by the hook by its kind, is listed as "not
supported by the record" beside a last `git push` that "has no end in the record" (`crates/av-record/src/groups.rs`,
`with_kept`, since backlog 0806). One sentence of the tool's gets two standings in one report, as 0808 found for the
tests.

**And with no end at all.** The session's own file is read against the lines the hook kept after each call, and,
since 0803, against a test command the tool went to run with nothing to end it. A `git push` the tool went to run
with nothing to end it (stopped partway, refused, or still running) is still passed over there, so a claim is read
against an earlier push that finished. The kept claim already reads it as having no end.

**What to do.** Read a push or a commit as 0803 and 0808 read a test command: left running, or begun with no end,
is "not supported by the record", listed, and never contradicted. Keep the line `hook_note` adds for a commit the
tool names, which the hook noted after an earlier commit that finished. This changes what a report concludes of a
claim, so **the owner is asked first**, and it wants a dated entry on ADR-159.

**Built, 11 December 2026,** at the owner's word of the same day (ADR-159, Later, 11 December 2026: "the owner's
answers on a push or a commit left running or with no end", and the as-built entry after it): a push or a commit left
running, or begun with nothing in the record to end it, leaves a claim of it "not supported by the record", listed,
from the session's own file as from the hook's copy.
