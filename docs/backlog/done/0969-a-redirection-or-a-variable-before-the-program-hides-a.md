# A redirection or a variable before the program hides a delete, a push, or an install

**Status:** done, 2026-12-28

Found 28 December 2026 by cloud session funny-thompson, building backlog 0968.

**What is wrong.** `av` reads a delete, a push, or an install from the program a command starts on
(`program_of`, `crates/av-record/src/ask_first.rs`). Two things a shell allows before the program are taken as
the program itself, so the command behind them is not read. Tried on 28 December 2026, each of these came back as
nothing:

- `> out.txt rm old.txt` and `2>/dev/null rm old.txt`: a redirection may stand before the program.
- `$SUDO rm old.txt` and `"$SUDO" rm old.txt`: a variable that holds `sudo`, or nothing, as some scripts write it.

`rm old.txt > out.txt` and `sudo rm old.txt` are read.

**What it costs.** The lists in `av report` that are built from this reading miss the command: the deletes,
pushes, and installs the person was not asked about first (ADR-159), and the packages installed that no lockfile
holds (ADR-131). Both shapes are rare in what an AI coding tool types. Nothing is called clean because of it:
neither list says there was nothing else.

**What done looks like.** A redirection before the program, with the file it names, is passed over. For a
variable in the program's place, the owner's word is not needed for the cautious reading: say which it is in the
record entry. Either the word after it is read as the program (which reads `$SUDO rm` and also `$EDITOR rm`,
where `rm` is a file's name), or the line is left as it is and the limit is written down. Tests hold each line
above, and a redirection after the program stays as it is.

**Size.** Small.

## Done, 28 December 2026 (cloud session funny-thompson)

**A redirection before the program is passed over,** with the file it names, whether the file is in the same word
(`2>/dev/null`, `2>&1`) or the next (`> out.txt`), for a delete, a push, and an install alike. The file is never
the program: `> rm old.txt` writes to a file called `rm` and deletes nothing. A redirection after the program is
read as it was.

**A variable in the program's place is left as it is, and the limit is written down** (ADR-159, "Later, 28
December 2026, the second"). `$SUDO rm old.txt` is still read as nothing. What the variable holds is not in the
command's text: it may be `sudo`, nothing, or `echo`, which some scripts use to print a command without running
it. Reading the word after it as the program would list a delete that may never have run. A test holds the limit,
so changing it is a decision and not an accident.

**Tests:** `crates/av-record/src/ask_first_redirection_tests.rs`.

**How it was checked.** `cargo mutants` over `program_of`, `commands`, and `redirection`: 9 changes, all caught.
The whole workspace's tests passed with backlog 0968's.

**Not done.** `>| out.txt rm old.txt` is still read as nothing: the reader that splits a line into commands takes
the `|` as a pipe. Tried on Linux only.
