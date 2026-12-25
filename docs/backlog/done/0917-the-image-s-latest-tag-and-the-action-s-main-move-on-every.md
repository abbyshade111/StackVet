# The image's latest tag and the Action's main move on every merge

**Status:** done, 2026-12-25

**The owner's word, 25 December 2026: keep `latest` as the newest `main`, add a tag for each release, and have the
Action's documents and its default name a released version.** Asked on 25 December with the recommendation "move
them only at a release", the owner agreed; building it showed that every guide uses the bare image name and that the
install guide's way to update depends on `latest` being the newest `main`, so the session went back with two ways.
The owner chose the second, as recommended: "I agree with all your recommendations from earlier as well".

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (the process items that were the
owner's). It had no item of its own until now.

**What happens.** `ghcr.io/abbyshade111/stackvet-sv:latest` is pushed on every merge to `main`, and the documents
show the Action used as `abbyshade111/StackVet@main`, whose default image is that same tag. So a project that checks
its pull requests with the Action runs whatever merged last, and a merge that is wrong reaches every such project at
its next run, with no release in between.

**What to do.** Keep `latest` as it is, since the install guide's way to update rests on it. At a release, also tag
the image with the version (`:0.4.0`), from the image already built and signed for that commit, never built again.
Have the Action's documents show a released version (`@v0.4.0`), and have the Action's default image be the version
it was released with. It changes `.github/workflows/` and `action.yml`, which are code-owned: a cloud session pushes
the branch, and the pull request is opened as the sessions' App. It needs an entry on the record that governs the
image (ADR-081) or the Action.

**Done, 25 December 2026.** The release workflow's new `image` job gives the released commit's image the version's
tag, once; `latest` stays the newest from `main`. The Action, with no image asked for, runs a release's own image
when it is used at that release, and says which image it ran. ADR-081 has the entry. **What remains:** neither
script has run on GitHub, which the first release after this will show; and the README's example still shows
`@main`, to be changed to that release's name once its image is there.
