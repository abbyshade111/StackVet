# The install test can pass without downloading anything

**Status:** done, 1 January 2027

**From** the trial of a development machine in the owner's lab, 1 January 2027, where containers reach the internet only through a proxy: the test failed there, and passed once an earlier run's download was still on the machine.

**What happens.** `an_app_that_needs_a_package_starts_with_it_installed_and_a_second_run_reuses_the_download` (`crates/sv-run/tests/install.rs`) is there to show that a package really arrives. `sv` keeps each download in a Docker volume named from the
dependency file, which for this test never changes, so after the first run ever on a machine the test reads the old download. It looks at whether the second run reused one, and not at whether the first did. On the owner's Mac the volume is from 10
December 2026: the test, and the nightly run with it, would pass there if downloading were broken. GitHub's machines start with none, so it is a real test there.

**What to do.** Give the test a dependency file no earlier run has had, say that its first run downloaded, and remove the volume it made.

**Fixed,** 1 January 2027, in the test alone: it gives the fixture a dependency file that differs each time, asserts that the first run downloaded, and removes the volume it made. With `pip` sent to an address where nothing answers, the old test still passed on the owner's Mac, and the new one fails. It needs the internet each time it runs, so it still fails where containers have none, as it should.
