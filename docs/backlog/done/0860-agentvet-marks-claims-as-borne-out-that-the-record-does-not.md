# AgentVet marks claims as borne out that the record does not bear out

**Status:** done, 23 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (its item S8), and built at their
word ("start fixing those, then move to fixing all the other things in the report, in order of priority"). Six things,
each a way a report of `av`'s said more than the record showed.

**What happened.**

- A test command written to end without an error whatever its tests did read as a test run that finished without an
  error, and bore out "the tests pass": `npm test 2>&1 | tail -20`, `pytest; echo done`, `npm test || true`, a run
  inside `$( )`, and jest's `--passWithNoTests`. `cargo test --no-run`, which runs no test, read as a test run. So did
  a commit message with `; jest` inside its quotes, and one with `; git push` read as a push: a command was split at
  every `&`, `|`, and `;` wherever they stood.

- `av checkpoint` signed a record without looking at the checkpoints before it, and a report stopped at the newest
  checkpoint that was the owner's. A record's chain has no key, so a record rewritten whole checks out by itself: the
  owner's next routine checkpoint signed the rewritten record, and from then on every report said it stood as signed.

- When the hook stops writing partway through a session (the record reaches the size `sv` stops at, or its folder can
  no longer be written to), "I did not change that file" was in line with the record, because no write of it is
  recorded, though the transcript shows the call.

- A report quoted the tool's sentence before `av`'s verdict on it. A quotation mark inside the sentence closed the
  quotation early, so the tool could write its own "In line with the record:" and have it read as `av`'s.

- `av verify` said "nothing has changed it since" of a report whose seal holds. The seal's key is a plain file that
  anything running as the owner can read, so a tool can change a report and seal it again.

- A command that runs `sv hook-record` by hand, names the folder where the records, the checkpoints, and the keys are
  kept, stops `av`, or names Claude Code's settings file was recorded like any other and listed nowhere.

**Built,** 23 December 2026 (ADR-159 and ADR-122, Later, of that day).

- One reading of a command as a shell takes it, `crates/av-record/src/shell.rs`: quotes, the operator after each part,
  and what is inside `$( )` or backticks. A test command bears "the tests pass" out only when its own ending is the
  command's. Otherwise the claim is "not supported by the record", never contradicted, with the reason. `set -e` and
  `set -o pipefail` earlier in the command are kept to, and `|| exit 1` still fails. The hook reads the command whole
  and writes the reason on its line (`hides_result`), since the line keeps the command cut short and on one line; a
  record from before is read by the command it holds.

- A report looks at every checkpoint that is the owner's. `av checkpoint` says so when a record no longer passes
  through one, and signs it only when the owner types `sign anyway`; a checkpoint signed that way signs other words,
  so its mark cannot be written onto another, and a report says beside it what the owner knew. A checkpoint signed
  over a rewrite before this is shown as one. A first checkpoint is said to be the first.

- In a session where the hook writes a line as each call begins, a call of the transcript with no line of any kind in
  the record is a gap, and a verdict that rests on the record holding nothing after it is "could not be checked".

- A report's line gives the kind of claim, then `av`'s verdict and reason, and the tool's sentence last, with every
  double quotation mark in it (the curved ones too) made a single one.

- `av verify` says what a seal that holds rests on, and what it cannot show.

- `crates/av-record/src/watcher.rs` lists such a command under what the tool did that is worth a look, with no task
  file needed. It reads the command's text and says "names" where the text does not show whether a file was read or
  changed.

**How it was checked.** Each guard was broken on purpose and its tests read: with a hidden result never seen, 8 tests
fail; with quotation marks left in, 3; with only the newest checkpoint looked at and nothing asked, 2; with a gap
showing nothing, 3. Put back, all pass. The standing set of recorded sessions, the real one included, reads as before
apart from the order of a claim's line.

**What is not done.** A `git push` or `git commit` whose ending is hidden the same way is backlog 0861. `cv verify`
says the same sentence `av verify` did, backlog 0862. Whoever can write the file of checkpoints can remove every
checkpoint, and a report then says there is none: that is said at the next `av checkpoint`, and nothing on this
computer can show more. The shell reading knows no heredoc and no `if`; it errs toward "not supported". PowerShell
commands are read by the same rules.
