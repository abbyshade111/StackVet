# Signing the published image is refused now and then, and main goes red with every test passing

**Status:** done, 31 December 2026

**Found** on the evening of 30 December 2026 (Eastern time), in three Rust runs on `main`, each with every test passing. Runs between them published.

- 3acd053de and 2ccce7ce8: the step "Sign the amd64 image" of `stackvet/sv`. GitHub's registry answered the upload of the signature with 400 where
  201 was expected (`Error uploading artifact to container registry`).
  https://github.com/abbyshade111/StackVet/actions/runs/52863983721 and https://github.com/abbyshade111/StackVet/actions/runs/52869711715
- b0f1dbae0: the step "Publish them, as one image for both platforms" of `stackvet/sv-tools`. The registry said the image it had just taken was not found.
  https://github.com/abbyshade111/StackVet/actions/runs/52856688655

Backlog 0627, on hold, is an earlier refusal by the same registry with other words ("unknown blob"). It says one is not worth a change, and to look
again if it came back.

**What it costs.** `latest` stays at the last image that was signed, so nobody is given an unsigned one. But `main` is red for no fault of the merge,
and each time somebody has to read the log to learn that.

**What to do.** See what the 400 says beyond its number, and whether two runs were publishing at the same time. If nothing explains it, let the push and the
signing try again a few times, a little later each time, and still fail when the last try is refused. The change is in `.github/workflows/rust.yml`,
which the owner reviews. A test must hold that a step refused every time still turns the run red.

Backlog 1070 was the same fault, filed by a second session, and was closed for this one.

Seen again on 31 December 2026: Rust, publish (both images), "Publish them, as one image for both platforms": the registry said the amd64 image it had just been sent was not found. Run https://github.com/abbyshade111/StackVet/actions/runs/52784285697, commit d9cabcc (#3115), 30 December 2026 at 15:47 UTC.

Seen again on 31 December 2026: Rust, publish (`stackvet/sv`), "Publish them, as one image for both platforms": every layer said "Pushed", then "error from registry: blob unknown to registry" (the words of backlog 0627). Run https://github.com/abbyshade111/StackVet/actions/runs/52891153053, commit 17b77af (#3179), 31 December 2026 at 03:05 UTC. The Rust runs after it on `main` published.

**Done** on 31 December 2026. Seen a sixth time that day (both images, "not found",
https://github.com/abbyshade111/StackVet/actions/runs/52997998969, commit a7f29649d, #3208). Each request to the registry is now asked up to
five times and each signature made up to three, a little later each time, and the last refusal still turns the run red (ADR-080, Later, 31
December 2026). The 400 said no more than its number. Two runs do not publish one image at the same time: each image has a concurrency group of
its own. Why the registry refuses was not found.
