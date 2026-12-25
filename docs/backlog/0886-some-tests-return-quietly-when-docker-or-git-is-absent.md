# Some tests return quietly when Docker or git is absent

**Status:** claimed by cloud session funny-thompson, 2026-12-25

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 10). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it wants each of about
thirty tests read before it is changed.

**What happens.** CI sets `SV_REQUIRE_BACKEND=1` so a test that needs Docker fails without it. Some tests return early
instead (`killed_run.rs` is one), and about 25 of `av`'s return when git is absent. A test that returns early is
counted as passed.

**What to do.** One helper each for Docker and git that fails where CI requires the tool and otherwise prints that the
test did not run; use it in every such test.
