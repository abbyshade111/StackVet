# The test that sets the reader beside a real bash fails on a Mac, whose bash is too old for one of its commands

**Status:** done, 1 January 2027

**Found,** on the owner's Mac on 28 December 2026, while timing `av-record`'s tests for backlog 0980. It fails there
on `main`, with nothing changed. The checks on GitHub run on Linux, where it passes, so no pull request shows it.

**What happens.** `a_real_shell_ends_each_command_as_the_reader_says`, in
`crates/av-record/src/hook_record_real_shell_tests.rs`, runs each of a list of commands in whatever `bash` is first
on the `PATH` and sets how it ended against what the reader says. On the Mac that is `/bin/bash`, version 3.2.57,
which is what macOS ships. One command in the list is `pytest -q |& tee log.txt`, and `|&` came in with bash 4: the
old bash calls it a syntax error and ends with status 2, whatever `pytest` did. So the test reads "bash never ends
this command without an error", the reader says the command hides a failing run's result (right, for a bash that
knows `|&`), and the two disagree:

    pytest -q |& tee log.txt: bash says a failing test run never ends this command without an error

Checked by hand: `/bin/bash -c 'false |& cat'` on the Mac prints a syntax error and ends with status 2.

**Why it matters.** The test is the evidence that the reader agrees with a real shell (backlog 0940; ADR-122). On a
Mac it is red for a reason that has nothing to do with the reader, so anyone running `cargo test --workspace` there
sees a failure to explain away, and a real disagreement in that test would hide behind it. The other commands in the
list were not looked at for the same fault: the test stops at the first that disagrees.

**What is not known.** Whether any other command in the list is read differently by bash 3.2 (the test must get
past this one to say), and whether the reader should say anything different for a person whose tool runs commands
in such a bash. The second is a question about the reader, not the test, and is not answered here.

**What to do.** The test should first learn which bash it has (`bash -c 'echo ${BASH_VERSINFO[0]}'`), and assert
that it did. With a bash older than 4, leave out the commands that need a newer one and say so in what the test
prints, naming each one left out; never count them as agreeing. That is the honest-absence path the tests that need
Docker take. Do not point the test at another bash by a path of the owner's Mac. Then run it on the Mac and see
which other commands, if any, disagree.

**Order,** it waits on no other item.

**Fixed,** 1 January 2027, in the test alone. It asks `bash` which version it is, and with one older than 4 it leaves out the command written with `|&` and prints that it did. The old `bash` has to show that it refuses a command that is left out, by failing when every test run passes, and a newer one leaves out nothing.

**What was not known,** now looked at: all 64 commands were run in the Mac's `bash` 3.2.57 and in 5.2.37, each with no test run failing, with `pytest` failing, and with `npm` failing. They end alike in all but that one. The reader stays as it is: it says the command hides a result, and in the old `bash` the command ends with an error, so no run of it looks as if the tests passed.
