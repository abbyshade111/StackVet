# Nobody has looked at how the scripts that judge pull requests are tested, or whether changing their lines one at a time is worth a weekly job

**Status:** done, 2027-01-02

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

**Looked at, 2 January 2027.** Nothing in the scripts was changed.

*How each is tested.* Each has a `--self-test`, and a Rust test in `crates/sv-cli/tests/` runs it in the required `test` check. `adr_check.py`'s and the two watching scripts' are also run by their own workflows before the real work. `ci_scope.py` is run whole on four inputs as well. `merge_judged.py`'s four fixed names are held to its workflow.

*How much the tests hold.* Every line outside the self-tests was changed one thing at a time, on copies: a comparison turned round, a condition inverted, a step left out, a value returned as nothing, a text or a number altered. Words in messages are left out of the count.

| Script | Changes | Not noticed | Where most of them are |
|---|---|---|---|
| `ci_scope.py` | 21 | 4 | its usage message, and nothing that decides |
| `adr_check.py` | 213 | 109 | 91 in reading git and in `main`, `records`, and `report`, which no test runs |
| `merge_judged.py` | 179 | 77 | 61 in `fetch`, `run`, `report`, and `main` |
| `rulesets_check.py` | 158 | 78 | 62 in the fetching, `run`, and `main`, which no test runs |

The functions that compare things are held well. What decides whether the run passes is not: backlog 1105.

*A fault found on the way.* A governed file can be renamed out of its record's reach: backlog 1104.

*Whether a weekly job is worth it: not now.* The 724 changes took 49 seconds here with a script of about a hundred lines, written for this and not kept, so the cost is small. But these scripts change seldom, and a weekly list would repeat the same gaps until 1105 is built. Once it is, the same look by hand when one of the four changes is enough. So no new tool in CI, and nothing for the owner to decide. `mutmut` itself was not tried, and no run was made on the owner's Mac.
