# Comments and one message the week's changes left behind

**Status:** open

**Found,** by reading, in the fourteenth weekly review of the decision records (0981), 28 December 2026.

1. `.github/workflows/release.yml`: two comments say only the `release` job can write anything. Since backlog 0917 the
   `image` job writes packages, as ADR-108 says. Code-owned, so a session on the owner's Mac opens the pull request.
   **Part status:** open
2. `.github/workflows/mutants.yml`: the comment on `timeout-minutes` gives the first run's times (56 to 76 minutes) and
   says the seals' part has not been timed; ADR-170's last entry has 153 to 226, and 48 to 82. Code-owned too.
   **Part status:** open
3. `crates/sv-check/src/adapters.rs` and `crates/sv-check/tests/suppressed.rs` cite `obeyed_settings_file`, which ADR-165
   took out the day it was made.
   **Part status:** done, 2026-12-29
4. `crates/sv-check/src/adapters.rs`: the message for a private copy that could not be made has about twenty spaces in
   the middle of its sentence.
   **Part status:** done, 2026-12-29
5. `tools/framework_pages.py` is imported by `tools/website.py`, which is code-owned because it decides what the site
   publishes, and is not code-owned itself. `tools/_shared.py` was made so on 25 December 2026 for a like reason. The
   owner's to decide.
   **Part status:** open

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here, for part 5: `tools/framework_pages.py` becomes code-owned, as `tools/_shared.py` was. A session on the owner's Mac opens the pull request.
