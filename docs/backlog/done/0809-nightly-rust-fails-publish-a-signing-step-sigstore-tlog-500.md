# Nightly: Rust fails: publish, a signing step (Sigstore tlog 500), 16 of 17 runs on 11 December

**Status:** done, 11 December 2026

Recorded by the nightly CI routine on 11 December 2026. This routine records; it does not fix.

**What failed.** The Rust workflow (`rust.yml`), on push to `main`, 16 times out of 17 between 07:49 and 12:02 UTC on
11 December. In every one, all the build and test jobs passed (`scope`, `lints`, `image`, `image-arm64`, the four
`suite` jobs, and `test`); only the `publish` job failed, at one of its signing steps (`actions/attest`), with:

    ##[error]InternalError: error creating tlog entry - (500) unexpected result from transparency log

So the Sigstore transparency log answered "500, server error" when asked to record a signature. The step it stopped at
varies from run to run, which points at the service rather than at one step: "Sign what it was built from, and push
that beside it" (7 runs), "Sign the arm64 image" (5), "Sign the amd64 image" (3), and "Sign the amd64 tag, an index
around the amd64 image" (1). The signing steps before the failing one in each run did succeed.

The first red run: commit cb30dea, the merge of #2705 (a backlog claim, 0791, which changed only `docs/backlog/`),
https://github.com/abbyshade111/StackVet/actions/runs/48739468764. The latest one read: commit 3552e3c,
https://github.com/abbyshade111/StackVet/actions/runs/48778659763. The one that passed in between: 386b1ab (10:09 UTC),
https://github.com/abbyshade111/StackVet/actions/runs/48761002702.

**Was it there before.** No. Last night's scheduled run (cef03a8, 03:26 UTC, run 48705795318) passed, as did every push
run from 04:43 to 07:34 UTC; the last green one before the red was ac925c0, the merge of #2704 (run 48737479030). The
pull request that merged last before `main` went red is #2705, a claim that touched no code or workflow, so the fault is
very unlikely to be in it. Two earlier, different `publish` failures on 10 December (3c81cab and 4bbdd77, around
20:45 UTC; the second said "latest is not the same image as 4bbdd77's, so its signature would not match") cleared on
the runs after them.

**What it means.** Each failed run may have pushed a `latest` image with one or more of its signatures missing from the
transparency log. Backlog 0741 (closed 4 December as a passing outage) was the same kind of fault with a 404 for one run;
this one is a 500, and it lasted hours rather than one run, which that item said would be the time to weigh a retry.

**What to do.** Look at whether the Sigstore public-good service reported an incident on 11 December. Once a `publish`
passes again, check that the current `latest` image's attestations are present (`gh attestation verify
oci://ghcr.io/abbyshade111/stackvet-sv:latest --owner abbyshade111`). If the 500s keep coming, consider retrying each
signing step once, without lowering what it checks (an ADR, since it changes what the workflow runs). If they stop by
themselves, close this as an outage.

**Closed, 11 December 2026, as an outage that passed (the same fault as backlog 0807).** After the runs above, five
more failed the same way, the last at 14:09 UTC (5027a14c3, run 48799337828), whose log answered 502 (Bad Gateway)
rather than 500. Every Rust run on `main` since has passed, nine in a row from e256530bb (14:32 UTC) to a39ec68f2
(18:27 UTC, run 48847490541), and `gh attestation verify oci://ghcr.io/abbyshade111/stackvet-sv:latest --owner
abbyshade111` verified the newest image's SLSA provenance, signed by `rust.yml` on `main` for a39ec68f2. Whether
Sigstore reported an incident was not looked up. No retry was added: it cleared by itself, and 0807 says the rest.
