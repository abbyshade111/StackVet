# The test that times the search for a line allows two seconds, and a busy Windows runner took three

**Status:** claimed by cloud session funny-thompson, 2026-12-31

Found on 29 December 2026, when the Windows run on `main` at `37fdf4656` (1004's merge) failed on this test alone: `a_line_is_found_in_a_file_the_size_of_reach_json_in_seconds`, in `crates/sv-check/src/review_line_search_tests.rs`, said "finding the line took 2.9264671s". Its limit is 2 seconds.

**It is not `sv` getting slower.** The search alone took 0.07, 0.10, and 0.07 seconds on the owner's Mac that day, as the test's own note says it should ("under a tenth of a second"). 1004 changed neither the code nor the data it reads. None of the other nine Windows failures among the last 100 runs names it as the cause (one of them gave no test's name). What fits is a runner that stopped for a moment, with the rest of the suite running beside it; that was not seen directly.

**What to do.** The test is there for a fault that took 330 seconds. Every other test in `crates/` that times something this way allows 10 seconds or more, so allow this one 20: it still catches that fault sixteen times over. That is a looser limit, so the pull request says so and why. Then put the slow search back (one `line_fingerprint` for each line, as before backlog 0675) and see the test fail.
