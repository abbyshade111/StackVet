# An install by a language's package manager after a setting or a word such as nohup is not read as an install

**Status:** done, 2026-12-28

Found 28 December 2026 by cloud session funny-thompson, writing tests for backlog 0957.

**What is wrong.** `av` reads a command as an install by a language's package manager only when the package
manager is the command's first word, or its first after `sudo` (`installs_in`,
`crates/av-record/src/tool_behavior.rs`). A setting before it, an option of `sudo`'s, or a word that passes the
next one on hides it. Tried on 28 December 2026, each of these came back as no install:

- `FOO=1 pip install requests`
- `sudo -H pip install requests`
- `env X=1 pip install requests`
- `nohup pip install requests`
- `time npm install left-pad`
- `command pip install requests`

`pip install requests` and `sudo pip install requests` are read. A system package manager is read after all of
these (`nohup brew install jq` is an install), because that reading passes over settings and such words
(`commands`, `crates/av-record/src/ask_first.rs`); the two readings differ.

**What it costs.** Two lists in `av report` miss the install: the installs the person was not asked about first
(ADR-159, Later, 11 December 2026), and the packages installed that no lockfile in the app holds (ADR-131). A
setting before `pip install` or `npm install` is ordinary (`PIP_INDEX_URL=... pip install`, `CI=1 npm install`),
so this is not a rare shape. Nothing is called clean because of it: both lists say what they found, and neither
says there was nothing else.

**What done looks like.** `installs_in` passes over what `commands` passes over before the program (settings, the
words that pass the next one on, and their options), ideally by sharing that one reading, so the two cannot differ
again. Tests hold each command above, and a commit message that only names an install stays no install.

**Size.** Small. No owner's decision is needed: it makes a reading agree with one already decided.

## Done, 28 December 2026 (cloud session funny-thompson)

An install is now read from the program its command starts on, by the one reading that already finds the program
for a delete or a push (`program_of`, `crates/av-record/src/ask_first.rs`), so the two cannot differ on this
again. Each command in the list above is read as an install, and so are `./venv/bin/pip install requests`,
`if true; then pip install requests; fi`, and `cat names.txt | xargs pip install` (an install, with no name the
line shows).

**Tests:** `crates/av-record/src/tool_behavior_installs_before_tests.rs`. Lines built to look like an install and
turned away: words handed to another program (`echo FOO=1 pip install requests`), words in quotation marks
(`git commit -m 'FOO=1 pip install requests'`), a setting whose value names one (`CMD='pip install requests'`),
and the package manager with another word (`FOO=1 pip list`, `command -v pip`).

**How it was checked.** `cargo mutants` over the changed functions: every change is caught by a test. The whole
workspace's tests: 513 result lines, 6,513 passed, 0 failed, 2 ignored. The record is ADR-131, "Later, 28 December
2026".

**One small side effect.** The words after a program are taken as written, where an empty word among them was
dropped: `git '' push`, which git refuses, is no longer read as a push.

**Not done.** `sudo -u deploy pip install requests` is still missed, since the value of an option of `sudo`'s is
read as the program, as it is for a delete or a push. Tried on Linux only, and on commands written in tests, not
on a record a real session left.

**Found on the way, and built with this:** backlog 0969.
