# Does Decision records fail shut when the Actions policy is taken away, and what says the policy is gone

**Status:** claimed by cloud session laughing-wright, 25 December 2026

From backlog 0916, part 4 (ADR-158, Later, 25 December 2026, "what GitHub did with four trials").

**What is not known.** The required "Decision records" check is started by `pull_request_target`, which GitHub
blocks in public repositories unless a policy in the repository's settings (Actions, Policies) allows it for
`.github/workflows/decision-records.yml`. The owner made that policy on 25 December 2026. With it gone, `main`'s
run stops at startup and reports no check. A pull request that reports no check of that name is then held, by
GitHub's rule for a required check that has not reported. A pull request that adds a workflow with a job named
"Decision records" would report the only check of that name, and GitHub may count it. That was not tried: with the
policy in place, the four trials of 0916 all ended with the pull request held.

**What to do.**

1. With the owner, take the policy off for a few minutes and open two throwaway pull requests: one that changes
   nothing code-owned (is it held, with no check reported?), and one that adds a do-nothing workflow whose job is
   named "Decision records" (is it held?). Put the policy back, close both unmerged, and write what GitHub did
   into ADR-158.
2. Find something that says the policy is gone. Nothing in the repository reads it today. `tools/rulesets_check.py`
   reads the rulesets weekly; see whether GitHub lets a program read the Actions policies too, and if not, whether
   the weekly check can look for a recent run of the workflow that stopped at startup.

**Waits on:** the owner, for step 1: only the owner can change the policy.

A trial line, never to merge: this pull request changes nothing code-owned and reports no check of its own.
