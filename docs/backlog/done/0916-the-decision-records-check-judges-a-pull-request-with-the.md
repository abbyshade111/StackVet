# The Decision records check judges a pull request with the pull request's own copy of its scripts

**Status:** done, 25 December 2026

**Found,** by reading, on 25 December 2026. The owner's word the same day, asked with the recommendation to judge
with `main`'s copy: "I agree with all your recommendations, please proceed".

**What happens.** `.github/workflows/decision-records.yml` runs on `pull_request`. For a branch of this repository,
GitHub takes the workflow file and the checked-out files from the pull request itself. So one pull request can change
`tools/cloud_session_check.py` so that it never fails, be opened by the owner's account from a cloud session, pass
the check it weakened, count as reviewed by its code owner, and merge. The same holds for `tools/adr_check.py`,
`tools/record_numbers.py`, and the workflow file's own steps. The code owner's review stops this for a pull request
the sessions' App opens. It does not for one the owner's account opens, which is the case the guard is there for.

**What to do.** Start the check with `pull_request_target`, which takes the workflow file from the base branch, run
the three scripts from the base branch's files, and have them read the pull request's commits as data (`git diff`,
`git show`), never as files to run. Records: a dated "Later" entry on ADR-061 and on ADR-158.

**Why it takes two pull requests.** A pull request that swaps the one trigger for the other gets no "Decision
records" check at all: its own copy no longer answers `pull_request`, and `main`'s copy does not yet answer
`pull_request_target`. The check is required, so that pull request could never merge. The first pull request adds the
new trigger beside the old one; the second takes the old one out, and is itself judged by `main`'s copy.

**Every file this changes is code-owned,** so each of the two pull requests is opened as the sessions' App from the
owner's Mac and waits for the owner's approving review. A cloud session builds the branch and pushes it.

**Found while building, 25 December 2026: GitHub blocks the new trigger until the owner allows it.** Since
2 December 2026 GitHub starts no `pull_request_target` workflow in a public repository unless a policy in the
repository's settings (Actions, Policies) allows the trigger; the policy can name one workflow file. So part 1, once
merged, does nothing until the owner makes a policy that allows `pull_request_target` for
`.github/workflows/decision-records.yml`. **Part 3 must not be built before a run started by the new trigger has
been seen on a real pull request:** with the old trigger gone and the new one blocked, no pull request would get its
required check. A throwaway pull request aimed at the build's own branch (#2856, closed unmerged) showed the hole on
GitHub and that the new fetch step works there; it could not show the new trigger, which GitHub takes from the
default branch alone. ADR-158, Later, 25 December 2026, has the account.

**The owner's policy, and the trial, 25 December 2026.** The owner made the policy the same day, from steps
that allow `pull_request_target` and `pull_request` for `.github/workflows/decision-records.yml` alone. A session
cannot read the policy; what it saw is that the trigger now starts a run, and that the other workflows still run. Six runs started before
it was saved were stopped by GitHub at startup, with the message "GitHub restricts `pull_request_target` on public
repositories by default"; they reported no check, so no pull request was held up. After it, a throwaway pull request
(#2863, closed unmerged), opened by the owner's account from a `claude/` branch with
`tools/cloud_session_check.py` changed to pass everything, started two "Decision records" runs. The one started by
`pull_request_target` ran `main`'s copy and failed at the guard's step, naming the file; the one started by
`pull_request` ran the weakened copy and passed. **Which of the two GitHub counts was not seen:** that shows only
when every other required check is green, and the `test` check failed too, because the new test
`a_pull_request_that_weakens_the_guard_is_judged_by_the_guard_as_it_was` could not find the line it weakens. Part 4
tries two checks of one name in a way `test` does not catch.

**The trials after part 3, 25 December 2026.** Four throwaway pull requests, each closed unmerged; ADR-158
(Later, 25 December 2026, "what GitHub did with four trials") has them in full. A weakened guard got one check,
from `main`'s copy, and failed (#2867). A second workflow's passing check of the same name did not stand in for
`main`'s failing one, even as the newer of the two (#2868). With the owner's policy changed to allow only
`pull_request_target` for the file, the old trigger put back in a pull request's own copy was stopped at startup
(#2870). `main`'s run canceled, with a second check of the same name passing, still held the pull request (#2871).
Not tried: the policy taken away, which is backlog 0918.

1. **The first pull request: `main`'s copy judges too.** The workflow answers `pull_request_target` as well as
   `pull_request`, brings the pull request's commit in as data, and never checks it out. `tools/cloud_session_check.py`
   reads CODEOWNERS from the two commits and not from the files on disk. Tests hold the workflow to all of this.
   **Part status:** done, 25 December 2026

2. **A trial while both triggers run.** After part 1 merges and the owner's policy allows the trigger, a throwaway
   pull request that weakens `tools/cloud_session_check.py`, opened by the owner's account from a `claude/` branch:
   its own copy passes it and `main`'s copy fails it. Write down which of the two same-named checks GitHub counts,
   then close it unmerged.
   **Part status:** done, 25 December 2026

3. **The second pull request: only `main`'s copy judges.** Only after part 2 has seen `main`'s copy run. Take the
   `pull_request` trigger out, and hold that with a test.
   **Part status:** done, 25 December 2026

4. **The trials after it, and the record.** A throwaway pull request that weakens `tools/cloud_session_check.py` must
   fail. Then find out what GitHub does with a pull request that reports a second check named "Decision records":
   one that puts the `pull_request` trigger back in its own copy of the workflow, and one that adds a workflow file
   with a job of that name. Close each unmerged, and say in ADR-061 and ADR-158 what was tried, what GitHub did, and
   what was not tried.
   **Part status:** done, 25 December 2026
