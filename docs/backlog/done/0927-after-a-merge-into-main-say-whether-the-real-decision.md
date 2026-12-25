# After a merge into main, say whether the real Decision records run judged it

**Status:** done, 25 December 2026

From backlog 0918 (ADR-158, Later, 25 December 2026, "the check does not fail shut against a stand-in").

**The gap.** While no Actions policy allows `pull_request_target` for `.github/workflows/decision-records.yml`, a
pull request that adds a workflow with a job named "Decision records" passes the required check without the real
one ever running. `tools/rulesets_check.py` now says when the workflow's newest run was stopped at startup, but it
runs on Mondays, and it reads the newest run only: a stand-in merged on a Tuesday is not seen for six days, and not
at all if the policy is put right and a pull request is pushed before the next run.

**What to build.** Something that looks at each merge into `main` soon after it lands and says whether the
"Decision records" check on the merged commit came from `.github/workflows/decision-records.yml` started by
`pull_request_target`, and not from another workflow. GitHub gives each check its run, and each run its workflow
file and its trigger, so this can be read without any new access. Decide where it runs (a step on the push to
`main`, or the weekly check reading the week's merges), and what it does when it finds one: `main` going red is
the loudest, and it cannot undo the merge.

**Not this item:** closing the gap. Nothing in the repository can make GitHub tell two checks of one name apart;
a rule that names the workflow file is offered to organizations, not to a repository under a personal account
(not checked).

**Done, 25 December 2026.** `tools/merge_judged.py`, run by `.github/workflows/merge-judged.yml` on every push to
`main`: a merge the real check did not pass turns that run red. Run by hand it reported the trial commits of
backlogs 0916 and 0918 rightly. It runs from the pushed commit, so a pull request that gets through can take it out
in the same merge; ADR-158 (Later, 25 December 2026, "each merge into `main` is looked at afterwards") says so, and
what else it does not do.

