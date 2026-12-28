# An install by a language's package manager after a setting or a word such as nohup is not read as an install

**Status:** claimed by cloud session funny-thompson, 2026-12-28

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
