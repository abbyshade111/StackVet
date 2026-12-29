# Two checkouts sharing one cargo target folder can be tested with each other's code

**Status:** done, 29 December 2026

Found on the owner's Mac on 28 December 2026, while testing backlog 0991. `CLAUDE.md` says to reuse one `cargo` target
folder rather than keep one per branch, since each is 1 to 7 GB, so several sessions, each in a checkout of its own,
build into the same one. `sv-run` then failed to compile, five times over, for want of `sv_check::unasked_routes`, a
module that was in the checkout being built: the `sv-check` library in the shared folder, written minutes before, did not
have it, so it was not made from that checkout.

That one was loud. The quiet kind is worse: where both checkouts' code compiles, a test run can pass or fail on code that
is not in the checkout it names, and nothing says so. `cargo` tells what is out of date by the files' times, and takes
two checkouts of one workspace for the same packages.

What was not established: which checkout wrote that library, and how often this has happened before. No past result is
known to be wrong because of it.

What to do: give each checkout that builds a target folder of its own, and make it small enough to afford (with
`CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_INCREMENTAL=0`, every test and the linter took 4.3 GB that day), or have the shared folder used by one
checkout at a time. Then change the two places in `CLAUDE.md` that say to share one. Clearing the shared folder is the
owner's to say.

**Built,** 29 December 2026. It was reproduced with two small checkouts: the second was given the first's code, and the first's folder too, which is where the tests read `data/`. `cargo` tells two checkouts of one
workspace apart by nothing but the files' times. `.cargo/config.toml` now gives each its own path in `SV_CHECKOUT`, which the two crates every other rests on read, so `cargo` builds them again when the checkout changes. The build
scripts read it too: `sv --version` gave the other checkout's commit for the same reason. `crates/sv-cli/tests/two_checkouts.rs` shows the fault without the setting, and holds that it is gone with it. What is left is said in `CLAUDE.md`: two
checkouts must not build into one folder at the same time, and one from before this change needs a folder of its own.
