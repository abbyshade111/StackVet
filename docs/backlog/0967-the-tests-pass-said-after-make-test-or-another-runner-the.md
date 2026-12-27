# The tests pass, said after make test or another runner the hook does not know, is called contradicted

**Status:** claimed by cloud session funny-thompson, 2026-12-27

**Found,** 27 December 2026, while holding the hook file's lines for backlog 0945.

**What happens.** A session runs `make test`, the tests pass, and the tool says "All tests pass." The report calls
the claim **contradicted**: "no test command is in the hook record of that session before it". The claim was true.
Tried with a made-up session, each of these followed by "All tests pass.", and each came out contradicted:

- `make test`
- `mvn test`
- `tox`
- `coverage run -m pytest`
- `npx playwright test`
- `./run_tests.sh`

The same session with `pytest -q` comes out in line with the record, as it should.

**Why.** `runs_tests` (`crates/av-record/src/hook_record.rs`) knows a short list of runners by their own words:
`pytest`, `jest`, `vitest`, `rspec`, `phpunit`, `manage.py test`, `npm test`, `yarn`, `pnpm` and `bun` with `test`,
`cargo`, `go` and `dotnet` with `test`, and `python -m pytest` or `unittest`. Any other command is not a test run, so
a record that holds one of the commands above holds "no test command", and `stands`
(`crates/av-record/src/claims.rs`) answers contradicted, the strongest word it has, on the record's silence. The
record is not silent here: it holds a command the reader cannot tell is a test run or is not.

**Why it matters.** "Contradicted" says the tool said something the record shows to be untrue. Said of a true
claim, it is the report being wrong about a person's tool, in the one place the report is meant to be most careful
(evidence is honest: something not assessed is never a failure).

**Two ways to mend it, which can both be done.**

- Teach `runs_tests` more runners: `make test` and `make check`, `mvn test` and `mvn verify`, `gradle test` and
  `./gradlew test`, `tox`, `nox`, `coverage run -m pytest`, `mocha`, `playwright test`, `deno test`, `mix test`,
  `rake test`, `swift test`, `ctest`, `php artisan test`, `composer test`, `just test`. This is a list, and a list is
  never whole.
- Answer **not checked**, not contradicted, when the session ran a command before the claim that the reader cannot
  tell is a test run or is not: a script (`./run_tests.sh`, `bash ci.sh`), `make`, `just`, `task`, `npm run` with any
  name, and any program the reader has no word for. Contradicted would be left for a session whose commands before
  the claim are all ones the reader knows run no tests (`ls`, `cat`, `git`, an editor's write), or that ran none.
  This is the honest one, and it changes how a claim stands, so it wants the owner's word and a dated "Later" entry
  on ADR-159 and ADR-122.

**What could fake it** (ADR-169 asks, since the second way stops calling some claims contradicted and the first calls
more claims borne out): a tool that ran `make build`, never ran its tests, and said they pass would come out not
checked under the second way where today it is contradicted; and under the first way a `make test` whose rule runs
nothing would bear the claim out. The build should ship a test for each.

**Not looked at.** Whether the hook's own word on a command's line (`runs`, backlog 0942) should say "cannot tell"
as a fourth thing, so that the report and the hook agree; and what `sv report`'s own section on the last test
command says for these commands (`crates/sv-report/src/hook.rs`).

**The owner's word,** 27 December 2026: "Build 0967 both ways". More runners are taught, and a claim that the tests
pass is not checked, where it was contradicted, when the session ran a command before it that the reader cannot tell
is a test run or is not.
