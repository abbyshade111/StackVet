# Nobody has looked at how the scripts that judge pull requests are tested, or whether changing their lines one at a time is worth a weekly job

**Status:** open

**Asked for,** by the owner on 28 December 2026, as one of six ideas to file for a later session; the session that filed
them was asked not to build them.
Each is a new kind of check on the products, so it needs a decision record of its own when it is built (a dated
"Later" entry on `docs/adr/ADR-170.md`, or a new record where it is not the weekly run).

**Order,** by the owner's word of 28 December 2026: it waits on no other item.

**What happens.** Four scripts judge every pull request: `tools/adr_check.py`, `tools/rulesets_check.py`,
`tools/merge_judged.py`, and `tools/ci_scope.py`. All four are code-owned (`.github/CODEOWNERS`). A wrong line in
one lets through a pull request it should stop, or stops every pull request. `adr_check.py` and `ci_scope.py` have a
`--self-test`; how the other two are tested, and how much of each script any test holds, nobody has looked at.

**What to do.** Look first, build second.

1. For each of the four, say how it is tested today: what its `--self-test` covers, which workflow runs it, and
   whether a guard broken by hand in it turns a test red (break two or three and see).
2. Then say whether a Python tool that changes one line at a time (`mutmut` is one) is worth a weekly job: how many
   changes it would make, how long one takes, and what a first run by hand on the owner's Mac lists. A new tool in
   CI is the owner's decision and a record of its own.

The four scripts are code-owned, so a change to one is opened by a session on the owner's Mac as the sessions' GitHub
App and waits for the owner's review. The looking needs no such pull request.
