# The weekly run of changed lines changes a helper in a test file, and lists changes no test can notice

**Status:** open

**What was seen.** The weekly run started by hand on 28 December 2026
(https://github.com/abbyshade111/StackVet/actions/runs/52337707597) ended green, with every part run. In `av-record`
it listed 16 changes no test noticed, where the first run on 26 December listed 529. Fourteen were on that first
list. Two are new:

- `crates/av-record/src/plain_quiet_tests.rs`, `replace close with ()`. This is a helper inside a test file, which
  closes the two ends of the terminal a test made. The tool leaves test code alone when a file is marked
  `#[cfg(test)]`, and this one is marked `#[cfg(all(test, unix))]` in `lib.rs`, which the tool does not read as test
  code. No test should notice this change: it only leaves two files open until the test program ends.
- `crates/av-record/src/transcript.rs`, `|` to `^` in `open_in_place`, on the line
  `libc::O_NOFOLLOW | libc::O_NONBLOCK`. Each of the two is a single bit, and not the same bit, so joining them with
  `|` or with `^` gives the same number. No test can tell them apart.

**The fourteen older ones.** Three are in `plain.rs`, in `sha256`, and backlog 0944 says why no test can notice
them. Eleven are in `claims.rs` (one in `hook_note`, ten in `stands`). Backlog 0947 says the same of ten in that file,
one in `hook_note` and nine in `stands`. So one in `stands` is not accounted for. The lines have moved since, and
which one it is was not worked out.

**What to do.**

1. Work out which change in `stands` is the one backlog 0947 does not name: write a test that notices it, or say
   here why none can.
2. Keep the tool out of `plain_quiet_tests.rs`, and out of any other test file the crate marks with something other
   than a plain `#[cfg(test)]`. Look for others first (`grep -n "cfg(all(test" crates/*/src/lib.rs`).
3. Decide whether the changes no test can notice (the sixteen here, less whatever part 1 finds) should go on being
   listed every week. `cargo mutants` can be told to leave a function or a line alone, and the cost is that a real
   change to those lines would then go unlisted too. Leaving them listed, with this item and 0944 and 0947 saying
   why, is also a fair answer. This is the owner's choice, and it wants a dated entry on `docs/adr/ADR-170.md`
   whichever way it goes. Parts 2 and 3 may change `.github/workflows/mutants.yml`, which is a code-owned file.

**Order,** it waits on no other item.

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here, for part 3: the changes no test can notice stay on the weekly list, with the reason beside each, since leaving a line out would also hide a real change to it later. Recorded on ADR-170 the same day. Parts 1 and 2 are left.
