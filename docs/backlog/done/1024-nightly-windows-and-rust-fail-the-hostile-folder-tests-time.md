# Nightly: Windows and Rust fail: the hostile-folder tests time out on larger than is read

**Status:** done, 2027-01-01

Recorded by the nightly CI routine on 29 December 2026. This routine records; it does not fix.

**What failed.** Two tests in `crates/sv-cli/tests` that run `sv` over the set of hostile folders from backlog 0879,
`sv_check_holds_on_every_hostile_folder` and `sv_report_holds_on_every_hostile_folder`, failed on both Linux (the Rust
workflow's `suite (cli-2)` job) and Windows, on the folder "larger than is read". Both panicked at
`crates/sv-frameworks/src/hostile.rs:552` with:

    sv "check" on "larger than is read": did not say that 0-hostile/Dockerfile was not read
    sv "check" on "larger than is read": still running after 100 s
    sv "report" on "larger than is read": still running after 100 s

So `sv` took longer than the test's 100 seconds on that folder, on a GitHub runner.

**The runs.**

- Windows, push: 784edbd (#3052), https://github.com/abbyshade111/StackVet/actions/runs/52449018082; ce29241 (#3055), https://github.com/abbyshade111/StackVet/actions/runs/52451549729; 9cdfd2c (#3056, one test only),
  https://github.com/abbyshade111/StackVet/actions/runs/52453393970; 213a0c6 (#3054), https://github.com/abbyshade111/StackVet/actions/runs/52453941474.
- Windows, last night's scheduled run: ce29241, https://github.com/abbyshade111/StackVet/actions/runs/52451884051. Counts: 6658 passed, 2 failed, in 531 groups.
- Rust, push: 84f79d4 (#3053), https://github.com/abbyshade111/StackVet/actions/runs/52450185228; 9cdfd2c (#3056, one test only), https://github.com/abbyshade111/StackVet/actions/runs/52453394010; 213a0c6 (#3054),
  https://github.com/abbyshade111/StackVet/actions/runs/52453941608. The Rust run on 784edbd passed, so on Linux the time-out did not hit every run.

**Was it there before.** No. The scheduled Windows runs on 27 and 28 December passed. The set of hostile folders came in
with #3052 (784edbd, backlog 0879), the first red run on Windows; on Rust the first red run was the next merge, #3053.
So the pull request that brought it is #3052.

**Already fixed forward.** A session claimed it (3bba230, "Take the hostile-folders time-out that turned main red") and
#3057 (2feeae2, "Three checks pass over large files that cannot hold what they look for") landed at 05:21 UTC. Every
Rust and Windows run on `main` from 2feeae2 to 9680c43 passed. What is left: confirm that tonight's scheduled Windows
run passes too, and then close this item.

**Seen again,** 30 December 2026, after the fix: Windows, push, da5cade91 (#3131, which changes documents alone), https://github.com/abbyshade111/StackVet/actions/runs/52816929340. `sv_report_holds_on_every_hostile_folder` alone, on the same folder: "still running after 100 s". The
Windows runs before it and after it on `main` that had ended by then passed, so it comes and goes, and this item is not ready to close.

**Built,** on 1 January 2027. `sv` was not stuck: alone, it takes about 15 seconds over that folder in a build made for tests, and 5 released. The seven tests of the program each ran four programs at once, and up to 28 competed while each was held to 100 seconds. On a computer made 2.7 times slower, the tests failed just as on Windows; sharing one turn for each processor, they passed, in the same total time. Counting the line breaks of a file read in pieces is also faster. If this folder ever takes more than 100 seconds again, the cause is `sv` or a much slower computer, and not the other tests.
