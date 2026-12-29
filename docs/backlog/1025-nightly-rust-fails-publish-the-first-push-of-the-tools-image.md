# Nightly: Rust fails: publish, the first push of the tools image to ghcr.io is denied

**Status:** open

Recorded by the nightly CI routine on 29 December 2026. This routine records; it does not fix.

**What failed.** The Rust workflow on push of 7fc7cdb (the merge of #3034), https://github.com/abbyshade111/StackVet/actions/runs/52428571063, at 01:52 UTC. Every build
and test job passed. Only the `publish (ghcr.io/abbyshade111/stackvet-sv-tools, stackvet/sv-tools)` job failed, at its
step "Publish them, as one image for both platforms". Its layers all said "Pushed", and then:

    The push refers to repository [ghcr.io/abbyshade111/stackvet-sv-tools]
    error from registry: denied

The other publish job, for `stackvet-sv`, passed in the same run.

**Was it there before.** No: this was the first run in which the tools image was published at all (backlog 1015). The
run before it, 31dfbb8, had one `publish` job only. The next run that published, e62f260 at 02:05 UTC,
https://github.com/abbyshade111/StackVet/actions/runs/52430296147, pushed the tools image without a fault, as has every run since. So it looks like the first push of a
new package on ghcr.io, before the package had its link to the repository or its permissions; the pull request that
brought the new job is #3034 itself (7fc7cdb, backlog 1015), the first change to `.github/workflows/rust.yml`
that added it.

**What to do.** Check that the package `stackvet-sv-tools` on ghcr.io is linked to this repository, public, and has the
images and signatures the later runs pushed. If so, close this as a first-push fault that passed.
