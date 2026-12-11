# Main's Rust workflow fails at the signing step: the transparency log answers 500

**Status:** open

Found by a session on 11 December 2026 while merging its own pull requests. It records; it changes nothing.

**What happens.** Since 07:49 UTC on 11 December 2026 the Rust workflow has failed on every push to `main`, eight runs in a row when this was written at 09:25 UTC (commits cb30dea71, 7bbcd413c, ab9bc53c3, 57c32473a, afebbeaae, c8706c1a7, a1001bfa7, 83a83c997). Every build and test job passed each time. The `publish` job failed while signing, at one of its signing steps ("Sign the arm64 image", "Sign the amd64 image", "Sign what it was built from, and push that beside it"), with:

    InternalError: error creating tlog entry - (500) unexpected result from transparency log

The run before the first failure (ac925c055, 07:34 UTC) passed, and the eight changes are backlog claims, a reading, and builds in the AgentVet crates that touch nothing the workflow signs with. It looks like an outage of the outside signing service's log and not a fault in this repository, but that was not proved here.

**Seen before.** Backlog 0741 (done) is one such failure on 22 November 2026, a 404 from the same log, closed as a passing outage after 32 clean runs. This one had lasted an hour and a half.

**What it means.** `main` shows red though no merged change broke it. An image pushed by one of these runs may be on the registry without its signature, or with one signature of two, until a run's `publish` job passes again.

**What was not done.** No run was started again: a session's token for pushing and pull requests does not start workflows again, and the owner's sign-in is not a session's to use for it. Nothing was changed.

**What to do.** When the log answers again, check that a `publish` job passes on `main`, and that the newest image's signature is there (`gh attestation verify oci://ghcr.io/abbyshade111/stackvet-sv:latest --owner abbyshade111`). If it keeps failing, weigh trying a signing step again once in the workflow, without lowering what it checks (the same thought as in backlog 0741, and backlog 0627 is the same kind of passing fault, on hold). The workflow is a file the owner reviews.

**Later the same day, 11:00 UTC.** It comes and goes, and has now lasted three hours. After the eight runs above, the runs for ddaa2ce1e and cd5aa73d0 failed the same way, the run for 386b1ab8d passed whole (so the log answered for a few minutes around 10:15 UTC), and the runs for de1968437 and 70adbeafc failed the same way again. Every failure is in the `publish` job, at one of its signing steps, with the same sentence; every build and test job passed each time, and so did the Windows workflow on every commit it has finished. Nothing was run again: the sessions' GitHub App cannot run a workflow again, and that is the owner's to do or to leave.

