# Nightly: Rust fails: image-arm64, Set up job times out fetching an action

**Status:** open

Recorded by the nightly CI routine on 29 December 2026. This routine records; it does not fix.

**What failed.** The Rust workflow on push of 08ecad4 (the merge of #3038), https://github.com/abbyshade111/StackVet/actions/runs/52429673071, at 02:00 UTC. The
`image-arm64` job failed before running any step of its own, in "Set up job":

    ##[error]The HTTP request timed out after 00:01:40.
    ##[error]Failed to resolve action download info.

So the runner could not reach GitHub to download the actions the job uses. `publish` was skipped as a result; nothing
was tested or published wrong. No test ran in this job.

**Was it there before.** No. The run before (7fc7cdb) and the run after (e62f260, https://github.com/abbyshade111/StackVet/actions/runs/52430296147) both passed
`image-arm64`. This is a fault on GitHub's side, not in any pull request.

**What to do.** Nothing unless it comes back. If it does, look at GitHub's status page for Actions on that date; close
this as an outage that passed if it does not recur within a week.
