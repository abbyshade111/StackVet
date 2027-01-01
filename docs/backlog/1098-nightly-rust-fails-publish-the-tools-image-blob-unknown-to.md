# Nightly: Rust fails: publish, the tools image, blob unknown to registry, before the retry landed

**Status:** open

Recorded by the nightly CI routine on 1 January 2027. This routine records; it does not fix.

**What failed.** The Rust workflow on push of 4050675 (the merge of #3214), https://github.com/abbyshade111/StackVet/actions/runs/53009079616, at 17:32 UTC
on 31 December 2026. Every build and test job passed. Only the job `publish (ghcr.io/abbyshade111/stackvet-sv-tools, stackvet/sv-tools)` failed, at its
step "Publish them, as one image for both platforms". Its layers all said "Pushed", and then:

    error from registry: blob unknown to registry - sha256:ca3776f4...
    ##[error]Process completed with exit code 1.

The `stackvet-sv` publish job passed in the same run.

**Was it there before.** The same refusal, in other words, is backlog 1069 (done) and 0627 (done): the registry refusing an image it had just been sent.
The run an hour earlier, https://github.com/abbyshade111/StackVet/actions/runs/52997998969 (a7f29649d, #3208), failed the same way for both images and
is already named in 1069. This run is not named there, because it came after 1069 was written up and before its fix reached `main`.

**Which pull request merged last before it went red:** #3214 itself (4050675). The run before it, 84ecf8e, passed. The registry's refusal is not caused by
the merge. The fix of 1069, which asks the registry again up to five times, was on a branch at the time (f508c1d) and reached `main` with #3217
(6101339) at 18:01 UTC. Every Rust run on `main` from #3217 on has published without a fault, including the scheduled run of 1 January 2027
(https://github.com/abbyshade111/StackVet/actions/runs/53081711169, b0b403e).

**What to do.** Nothing in the code, unless it comes back. If a publish fails again with the retry in place, the log will show the tries; read them and
reopen 1069's question of why the registry refuses. Otherwise close this as a refusal that came before its fix.
