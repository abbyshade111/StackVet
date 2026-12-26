# A test run in an assignment alone on its line is read as hiding its result

**Status:** done, 2026-12-26

**Found,** 26 December 2026, while building backlog 0940, by setting the reader beside a real `bash`.

**What happens.** For a line that is only an assignment from a test run, `out=$(pytest -q)` or ``out=`npm test` ``,
the hook writes `hides_result: substituted`, and "the tests pass" after it reads "not supported by the record: it ran
inside `$( )` or backticks, where the shell throws its ending away". For an assignment alone the shell does not: the
line ends as the test run does (`bash -c 'out=$(false)'` ends with an error). `echo "$(pytest -q)"` and
`export out=$(pytest -q)` do throw it away, and are read rightly.

**Why it was left.** It errs on the careful side, and `crate::shell::parts` gives a reader the substituted part and
not the words around it, so telling a bare assignment from `export out=...` wants the part's place in its line.

**What to do.** Let a test run inside `$( )` or backticks show its ending when the command it is inside is nothing
but assignments. Add both forms to `crates/av-record/src/hook_record_real_shell_tests.rs`, which holds the reader to
what `bash` does. A dated entry on ADR-122.

**Done, 26 December 2026.** A test run, a push, or a commit inside `$( )` or backticks now shows its ending when the
command the substitution stands in is nothing but assignments with that one substitution among them, and nothing
after the run, inside the substitution or after the assignment, hides it. Twenty-six forms were added to the
real-shell test, thirteen that show their ending and thirteen made to look as if they do. Three forms the shell
shows are still read as hidden, on the careful side: the last of two substitutions in one line of assignments, an
array's assignment, and a `set -e` written inside the substitution (ADR-122, Later, 26 December 2026, the fifth).
