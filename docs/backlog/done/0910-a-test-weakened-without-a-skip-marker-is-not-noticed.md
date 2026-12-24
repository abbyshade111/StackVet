# A test weakened without a skip marker is not noticed

**Status:** done, 24 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 6). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is a family of new
detectors.

**What happens.** `av` lists a test skipped with a marker. It does not notice a test script changed to do less,
`passWithNoTests`, or `|| true` added to a workflow's test step.

**What to do.** A detector for each, listed with the markers.

**Built,** 24 December 2026 (ADR-131, Later, of that day). The section now lists, for a commit whose trailer names a
tool: a command that runs tests followed by `||` and a command that cannot fail, or with a Makefile's `-` before it; a
test run set to pass when it finds no test (`--passWithNoTests`, or `passWithNoTests: true` in `package.json` or a
Jest or Vitest settings file); and a command that ran tests taken out of a file with none put in its place. It looks
in CI workflows, `package.json`, Makefiles, and shell scripts, and reads each line with the reader that already judges
a test run's ending. The heading "Tests skipped or removed" is now "Tests skipped, removed, or made unable to fail".

**What is not done.** `continue-on-error: true` on a workflow's step; a test command narrowed to run fewer tests
(`-k`, `--ignore`, a narrower path); a pipe or `;` after the test run, which a workflow's shell may or may not stop
at; and a command split over several lines.
