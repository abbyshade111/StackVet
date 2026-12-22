# av counts a command that only names a test runner as running the tests

**Status:** claimed by review-fixes, 22 December 2026

Found 22 December 2026 by the review of StackVet, ConfigVet and AgentVet at the owner's word, checked against `main` at `7fb6aee`; the owner asked for this and the four items beside it (0845 to 0849) to be fixed.

**What happens.** `runs_tests` (`crates/av-record/src/hook_record.rs`) counts a command as a test run when a
runner's name appears anywhere in it, so `pip install pytest`, `npm i -D vitest`, `grep -rn pytest .`, and
`pytest --version` each count as running the tests, and a later claim that the tests pass is judged as backed up.

**What to do.** Count a command only when the runner is the command itself (after `cd ... &&`, an environment
setting, or a wrapper such as `python -m`, `npx`, or `uv run`), not an install, a search, or `--version`. Tests
plant each of those cases.
