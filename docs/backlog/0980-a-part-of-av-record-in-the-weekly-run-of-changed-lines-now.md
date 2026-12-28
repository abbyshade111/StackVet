# A part of av-record in the weekly run of changed lines now takes three to four hours, and two were cancelled

**Status:** open

**Found,** in the run of 28 December 2026 (https://github.com/abbyshade111/StackVet/actions/runs/52213880161), the first after the weekly run was widened (backlog 0970).

**What happens.** On 26 December 2026 each of the six parts of `av-record` took 56 to 76 minutes (ADR-170). On
28 December the four that finished took 153, 192, 221, and 226 minutes, for 584 or 585 changes each: 16 to 23
seconds a change, where it was 6 to 8. The tool's own unchanged run of `av-record`'s tests took 11 to 16 seconds,
where on 26 December it took under one. Ten commits touched `crates/av-record` between the two runs, most of them
tests for the first run's survivors.

Two parts, the first and the third, did not finish: their runners stopped the step, after 110 and 51 minutes, with
"The operation was canceled" and no log kept. Why is not known. They were run again by hand.

Had the limit still been three hours, as it was until that day, three of the four parts that finished would have
been cut off. It is five now, and the longest took 226 minutes of the 300.

**What is not known.** Which tests account for the time, whether twenty-six jobs sharing twenty runners slowed each
one, and whether the two cancelled parts ran out of memory or disk.

**What to do.** Find what `av-record`'s tests now spend their time on (`cargo test -p av-record -- --report-time`
needs a nightly toolchain; timing each test program is a start). If it is a few slow tests, make them quick. If it
is the number of tests, deal `av-record` between more parts in `.github/workflows/mutants.yml` and its test, with a
dated entry on ADR-170; the workflow is a code-owned file. See whether a part is cancelled again on the next
scheduled run before deciding the cancellations need anything.
