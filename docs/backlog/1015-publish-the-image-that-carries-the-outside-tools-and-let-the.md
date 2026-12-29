# Publish the image that carries the outside tools, and let the GitHub Action use it

**Status:** claimed by confident-feynman, 29 December 2026

**Found,** building backlog 0896 on 29 December 2026: the half that is the owner's, or changes files a cloud session may not
open a pull request for (`.github/workflows/rust.yml`, `action.yml`, and `tools/image_smoke.py`). A session on the owner's Mac
opens it. The design is ADR-182.

**What is there already.** `tools-image/` builds on StackVet's own image and adds Semgrep and Bandit. `sv mcp --tools` runs
them, and Semgrep reads its rules from the folder `SV_SEMGREP_RULES` names, with no network. Nobody can pull the image yet.

**What to do.**

- In `.github/workflows/rust.yml`, build it in the `image` and `image-arm64` jobs on the image just tested (`docker build
  --build-arg SV_IMAGE=stackvet/sv -t stackvet/sv-tools tools-image`), drive it, and publish and sign it as the first one is, under
  a package name of its own, `stackvet-sv-tools`. A new package on GitHub is the owner's to make public.
- `tools/image_smoke.py`: with no network, Bandit ran, and Semgrep ran with a folder of rules and is reported as not run
  without one.
- `action.yml`: an input `tools`, off by default. When it is `true`, a step on the runner downloads the three files of rules
  before the app is read, the container is given that folder read-only, and `--no-tools` is not passed. ADR-081 and ADR-111
  (decision 4) each get a Later entry.
- `sv connect --tools`, which prints the settings with the image, the folder of rules, and the option already in them. Only
  once the image can be pulled, or it would print settings that do not work.
- Take "It is not published yet, so you build it yourself" out of the README.

**Built,** 29 December 2026: the workflows, the smoke test, and the Action's option, in one pull request; the release workflow
too, which gives each release's image a tag of its own and now does it for both. **Left:** the owner makes the package
`stackvet-sv-tools` public once `main` has published it; then `sv connect --tools`, and the README's two sentences that say
the image cannot be fetched yet (under "Without installing Rust: the container" and in the Action's list).
