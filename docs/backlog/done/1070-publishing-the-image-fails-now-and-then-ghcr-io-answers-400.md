# Publishing the image fails now and then: ghcr.io answers 400 to a signature

**Status:** done, 2026-12-31

**Found** on 31 December 2026, looking at why `main` was red after a merge that changed only documents.

**What happens.** In the Rust workflow, the job `publish (ghcr.io/abbyshade111/stackvet-sv, stackvet/sv)` failed twice within an hour at its step
"Sign the amd64 image", with the same words:

    OCIError: Error uploading artifact to container registry
    Error fetching https://ghcr.io/v2/abbyshade111/stackvet-sv/manifests/sha256:... - expected 201, received 400

The runs are https://github.com/abbyshade111/StackVet/actions/runs/52863983721 (3acd053de) and
https://github.com/abbyshade111/StackVet/actions/runs/52869711715 (2ccce7ce8). The step before it, which signs the image both platforms share with the same
action and the same login, passed both times, and the runs of other commits around them published and signed without a fault. Why ghcr.io
answers 400 is not known.

**What it leaves behind.** It fails safely. The steps after it are skipped, and one of them is the step that points `latest` at the new image, so
`latest` stays on the last one that was signed. The image is there under its commit's name with only a part of its signatures, and `main` is red
until the next publish passes.

**A sign of the same kind, not the same fault.** On 30 December 2026 three publish jobs failed one step earlier, at "Publish them, as one image for both
platforms", in runs 52784285697 (both images) and 52856688655 (the tools image). Their logs were not read closely.

**What to do.** Read those logs first. Then have each signing step tried again when the registry refuses it, a small number of times, with the check
that everything is signed left as it is, since that is what keeps `latest` honest. The steps are in `.github/workflows/rust.yml`, which is
code-owned: a session on the owner's Mac opens the pull request as the App, and it waits for the owner's review.

**Closed,** 31 December 2026, as a duplicate of 1069, which another session filed the same evening and which says more. The owner agreed. Nothing was built
for this item; the fault is still open there.
