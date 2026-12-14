# A cv live test trusts the computer's own GitHub token, so it fails wherever one is set

**Status:** claimed by bold-roentgen, 14 December 2026

Found by the twelfth weekly review of the decision records (0815), 14 December 2026, running
`cargo test --workspace` in a cloud container, where `GH_TOKEN` and `GITHUB_TOKEN` are set for the `gh` command.
Severity: low. It touches no report and no check: it is a test whose setup depends on the computer it runs on.

**What happens.** `crates/cv-cli/tests/live_cloudflare.rs` starts `cv` through one helper, which removes
`CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_API_KEY`, and `CLOUDFLARE_EMAIL` from the child's environment, and nothing else.
Its test `app_must_be_a_folder_and_is_taken_by_both_providers` then runs `cv live github o/r --app .` and expects
exit 3 with "no token in GH_TOKEN". Where the computer has a GitHub token in its own environment, `cv` takes the
other path: it reads the repository's settings through the stand-in `curl` the test plants, writes its report, and
exits 2, since checks could not be settled. The test fails with `left: 2, right: 3`.

**Nothing leaves the computer.** The helper sets `CV_CURL_FOR_TEST`, so every request in that run goes to the
planted stand-in, which answers 404 for a path it has no canned answer for; that is where the run's "GitHub answered
404" comes from. The failure is the assertion, not the fence.

**Why it reads this way.** The sibling file `crates/cv-cli/tests/live.rs`, which is GitHub's own, removes both
`GH_TOKEN` and `GITHUB_TOKEN` in its helper and is right. `live_cloudflare.rs` was written for Cloudflare, and
gained its one GitHub run on 10 December 2026 with backlog 0733's drift, when `--app` became GitHub's too; the
helper was not given the two settings to remove.

**What to do.** Remove `GH_TOKEN` and `GITHUB_TOKEN` in `live_cloudflare.rs`'s helper, as `live.rs` does. Then look
for the same shape elsewhere: a test that reads a setting of the computer's own without saying so is a test whose
setup can fail quietly, and the rule is that such a test asserts its setup first (`CLAUDE.md`). Break the guard to
see it: with the two settings put back in the child's environment, the no-token test goes red.

**Done when** `cargo test -p cv-cli` passes on a computer that has `GH_TOKEN` or `GITHUB_TOKEN` set, and the
helper says why it removes them.

**Claimed 14 December 2026,** at the owner's word ("it looks like there's one new item in the backlog to tackle"),
checked against `main` first: `live_cloudflare.rs`'s helper still removes only the three Cloudflare settings. The fix,
then the look for the same shape in other tests that start `sv`, `av`, or `cv`.
