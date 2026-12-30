# A test of the services says only that one had stopped, and not why

**Status:** done, 30 December 2026

**Found,** on 29 December 2026, running every test on the owner's Mac for backlog 1034 and 1035.

**What happens.** `each_runs_hardened_with_no_volume_and_no_way_out` (`crates/sv-run/tests/services.rs`) failed in two full runs out of two, and passed both times it was run alone. Each time MySQL's container was no longer running when the test looked at it, and every setting it checks was right. The
message shows `false true [ALL] ...` beside `true true [ALL] ...`, and not why the container had stopped, so a real fault and a busy computer look the same.

**Not known.** Why it stopped. Docker's machine there has about 2 GB of memory and `sv` allows each container up to 2 GB (`MEMORY_LIMIT` in `crates/sv-run/src/docker.rs`), and other tests had containers running at the same time, so memory is a guess. Docker's list of events showed no
`oom` in the hour and a half before.

**What to do.** Have the test say the container's exit code, whether Docker marks it as out of memory, and the last lines of its log when it is not running. Then run the whole suite again and read it. Do not loosen what it checks, and do not try again until it passes: a service that stops under
`sv` would be a real fault.

**Why it stopped,** found on 30 December 2026 while building backlog 1040, on `main` at a6b1d5110. Docker ran out of memory: its events show `oom` and then `die` with exit 137 for MySQL's container, twice in one run of `cargo test -p sv-run --test services`. That file's six tests run at the same time and
start up to nineteen containers between them, on a machine of about 2 GB. The test run alone passed, with MySQL using about 390 MB. So it is the tests side by side, and not a service that stops under `sv`. The test should still say so itself, as above.

**Built** on 30 December 2026. The test says why a container is not running: its exit code, whether Docker ran out of memory for it, and the last lines of its log (`crates/sv-run/tests/services/side_by_side.rs`). The runs that start MySQL or MongoDB, about 330 and 490 MB each, take turns; the
rest run beside them. What the test checks of each container is as it was, and nothing is tried again.

**Measured** on the owner's Mac, whose Docker machine has 2 GB: three runs of the file passed, and Docker reported no `oom` in the two it was watched for. With the turns taken out, MySQL was stopped again and the test said "exited, with exit code 137. Docker ran out of memory for it." The file takes
about 65 seconds, and took 55.

**What is left.** The turns are kept within this one file. Two whole test runs at the same time on one small Docker machine can still run it out of memory, and the test would then say so. What `sv` itself does when a database stops partway through a person's run is backlog 1050.
