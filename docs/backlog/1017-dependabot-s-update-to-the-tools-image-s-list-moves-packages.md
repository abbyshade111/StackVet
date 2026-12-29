# Dependabot's update to the tools image's list moves packages apart that must move together

**Status:** claimed by confident-feynman, 29 December 2026

**Found,** building backlog 1015 on 29 December 2026. `tools-image/requirements.txt` lists Semgrep, Bandit, and every package
they pull in, chosen together by `uv pip compile`. Dependabot reads it as a list of packages with nothing to do with each
other and moves each to its newest. Its first update (pull request 3033) moved `mcp` to 2.3.0, while Semgrep asks for exactly
1.29.0, and 2.3.0 needs a package the list does not have. `pip` then refused the list, so the image on `main` could not be
built, and neither could a copy built by hand from the README. No check built the image on that pull request.

**What is there already.** Backlog 1015 put the last list that worked back, and the `image` and `image-arm64` jobs now build and
drive the image, so the next such update shows red. They are not required checks, so it could still be merged.

**What to do.** One of these, which is a decision (ADR-128 governs `.github/dependabot.yml`, ADR-182 the list):

- keep the three names Semgrep, Bandit, and its SARIF writer in a file of their own that Dependabot works the whole list out from,
  if it keeps the hashes and picks for the image's Python and both architectures;
- or have Dependabot watch those three only, and make the list again by hand with the command at its top, which leaves a
  security fix to one of the others waiting for somebody;
- or stop it there, with a weekly session making the list again.

**Since,** 29 December 2026 (backlog 1019): pip is told not to compare the list with what each package asks for, and the recipe
compares it itself, letting only Semgrep's `mcp` and `wcmatch` differ. An update that moves `mcp` to version 2 still stops the
build, since Semgrep does not start with it. What this item asks is not settled by that.
