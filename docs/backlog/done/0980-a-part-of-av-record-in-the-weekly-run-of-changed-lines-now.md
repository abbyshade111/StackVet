# A part of av-record in the weekly run of changed lines now takes three to four hours, and two were cancelled

**Status:** done, 28 December 2026

**Found,** in the run of 28 December 2026 (https://github.com/abbyshade111/StackVet/actions/runs/52213880161), the first after the weekly run was widened (backlog 0970).

**What happens.** On 26 December 2026 each of the six parts of `av-record` took 56 to 76 minutes (ADR-170). On
28 December the four that finished took 153, 192, 221, and 226 minutes, for 584 or 585 changes each: 16 to 23
seconds a change, where it was 6 to 8. The tool's own unchanged run of `av-record`'s tests took 11 to 16 seconds,
where on 26 December it took under one. Ten commits touched `crates/av-record` between the two runs, most of them
tests for the first run's survivors.

Two parts, the first and the third, did not finish: after 110 and 51 minutes GitHub reported "The hosted runner lost
communication with the server", which it says happens when something stops the runner's own program or starves it of
processor, memory, or network. No log was kept. Those two were run again by hand, alone, with nineteen runners idle:
both lost their runners again, within a second of each other, 123 minutes in. The other four parts have never lost
one. So the run of 28 December ended red, with the list not whole.

Had the limit still been three hours, as it was until that day, three of the four parts that finished would have
been cut off. It is five now, and the longest took 226 minutes of the 300.

**The scheduled run, later the same day**
(https://github.com/abbyshade111/StackVet/actions/runs/52276986962), was the third of three in which the first and
third parts did not finish: the first lost its runner after 131 minutes, and the third was stopped after 95 with "The
operation was canceled". The second, fourth, and fifth took 228, 277, and 234 minutes. The sixth, which had taken 192
minutes that morning, was cut off by the limit of five hours. So a part that does finish can now run past the limit
too, and the same part's time differed by more than 100 minutes between two runs of the same code.

**What is not known.** Which tests account for the time, and what takes the runner away. The same two parts twice,
and the second time with nothing else running, points at something in those parts (a changed line that makes a test
fill the memory or the disk before the tool's time limit ends it) more than at chance, but nothing here shows it: the
log goes with the runner. Both stopping in the same second the second time is not explained by that either.

**What to do.** Find what `av-record`'s tests now spend their time on (`cargo test -p av-record -- --report-time`
needs a nightly toolchain; timing each test program is a start). If it is a few slow tests, make them quick. If it
is the number of tests, deal `av-record` between more parts in `.github/workflows/mutants.yml` and its test, with a
dated entry on ADR-170; the workflow is a code-owned file. For the two parts that lose their runners:
list what each is dealt (`cargo mutants --package av-record --list --shard 0/6 --sharding round-robin`, and `2/6`),
set that against the lines the ten commits added, and run the likely ones one at a time under a memory limit, on a
machine whose loss does not matter. Until this is settled the weekly run is red every week, which is the run saying
truthfully that its list is not whole.

**What was found and done, 28 December 2026.**

- **Why the parts got slow.** Five tests added on 27 and 28 December for the first run's survivors each fill a
  record to its limit of 16 MB with blank lines, sixteen million of them, and the readers take those a line at a
  time. Run one at a time on the owner's Mac, those five took 26 of the suite's 41 seconds; every other test that
  uses the state folder waits its turn behind them. They are in `hook_record_file_tests.rs`,
  `record_read_for_tests.rs`, and `claims_edges_tests.rs`.
- **What was changed.** The filler is now one line of spaces ended by a line break: the same number of bytes, and
  still nothing a reader counts. The suite takes 17 seconds one test at a time and about 5 as it is normally run,
  where it took 25 to 42. Each of the six lines that set the limit (`hook_record.rs` twice, `claims.rs` twice,
  `ask_first.rs`, and `asked.rs`) was then broken by hand in turn, and each break turned a test red.
- **What takes the runner away is not shown.** One guess was tried and did not hold: a change that makes a loop in
  `held.rs` push without end, which timed out on 26 December, grows by about 9 MB a second on the Mac, too slowly to
  fill a runner inside the tool's time limit. The limit is five times the unchanged run, so it rose with the slow
  tests and falls again with this change; whether that is what let something run away is not known.

**What is left.** Start the weekly run by hand once this is on `main`. If the first and third parts finish, say so
here and on ADR-170 and close this. If they still lose their runners, the slow tests were not the cause: deal those
two parts between more jobs on a branch (a part `0/6` is the parts `0/60`, `6/60`, and so on to `54/60`), run that
branch's workflow by hand, and see which small job dies.

**What the next run showed, 28 December 2026.** The weekly run was started by hand on `main` once the change was
in, at 16:32 UTC (https://github.com/abbyshade111/StackVet/actions/runs/52337707597). It ended green, with all 26
parts run. The six parts of `av-record` took 128, 100, 120, 85, 72, and 123 minutes; the first and third, which had
not finished on any of three runs, both did. In `av-record` 16 changes went unnoticed, none of them in the lines
that set the 16 MB limit, so the quicker tests hold those lines as the slow ones did. Two of the 16 are new and
neither is a fault in a test: they are in backlog 1008.

**Not shown.** Why the runners were lost. One green run is one run. The likeliest account is that the slow tests
lengthened the tool's time limit, and a change that loops without end then ran long enough to starve the runner, but
that was never seen directly. If a part of `av-record` loses its runner again, open a new item and start from the
last paragraph of "What is left" above. The parts also still take longer than the 56 to 76 minutes of 26 December,
with more tests and more lines to change than there were then.
