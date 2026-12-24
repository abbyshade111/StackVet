# Small quality fixes from the review of 23 December 2026: one command reader, typed states, and no unwrap outside tests

**Status:** done, 23 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, items 6, 7, and 11, and
process change 6), and built at their word.

**What happened.**

- **AgentVet read a command line in more than one way.** After backlog 0860, two readers still cut a command at every
  `&`, `|`, and `;` wherever it stood: the one that finds a delete, a push, or an install for the task file's
  `ask-first`, and the one that finds a package manager's install. So `git commit -m "tidy; rm the old file"` was
  listed as a delete that ran with no asking on record, a command inside `$( )` was not read, and neither was one
  after `then` or `do`.

- **ConfigVet told two states apart by a phrase.** A tool not run because the folder has none of its files, and one
  not run because it is not installed, were told apart by looking for the words "has none of the files" in what the
  tool's line said. Rewording that sentence would have changed what the report's "examined" list concluded, and
  nothing would have failed.

- **A manifest under its older name lost a finding.** The check for signing in by a code sent by email looked only for
  `stackvet.toml`. An app set up before 8 October 2026 has `securevibe.toml`, which every other part of `sv` reads,
  and lost the finding without a word.

- **Nothing refused `unwrap()` outside tests.** There were twelve, each one a place the program can stop with no
  reason given.

**Built,** 23 December 2026.

- Both readers go through `shell::parts` (ADR-159, Later, of that day). A test reads the source of `av-record` and
  `av-cli` and fails when a new split at `&`, `|`, or `;` appears outside that reader, unless it is listed with why it
  is not a command being split.

- `cv`'s tool line carries a `Status` of four values. `report.json` and the terminal say what they said: "ran", "ran
  in part", or "not run".

- The email sign-in check finds the manifest as the rest of `sv` does, and names the file it read.

- Every crate's root refuses `unwrap()`, `dbg!`, `todo!`, and `unimplemented!` outside tests, and a test holds that
  each root says so. The eleven fixed patterns say why they cannot fail, and the one other was rewritten.

**How it was checked.** Each guard broken on purpose and put back: both readers put back to cutting at every operator,
6 tests fail, one of them the test of the source; the phrase's state given the other's name, 1; the older name not
looked for, 2; an `unwrap()` added to a crate, the build is refused; a root's line shortened, 1.

**What is not done.** The list of commands worth a look still reads a command as text (backlog 0867). Reading by
position in outside text is not yet refused (backlog 0883). The other checks that say nothing when a read fails want a
sweep (backlog 0876). The rest of what the review found and this session did not build is backlogs 0868 to 0913, one
item each.
