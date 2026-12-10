# AgentVet part 5: a transcript read with the owner's consent for one session, for what the tool said against the record

**Status:** done, 9 December 2026

Filed 9 December 2026, at the owner's word ("Yes, file it"), asked whether the transcript reader should be the next
part of AgentVet. It is ADR-159's decision 7, the fourth of the collectors in the design entry "AgentVet, a companion
that vets the agent: what it did, what it said, and where the two part (21 November 2026)", and the first line of that
entry's table of what `av` looks for: a claim against the record. Each part lands on its own, and ADR-159's "As built"
grows with each.

**Where things stand.** `av` reads no transcript. One kind of claim is checked: that the app's tests pass, found in the
last message of a turn that Claude Code's `Stop` hook hands over, kept by its kind and never in the tool's words
(ADR-122, Later, 15 October 2026; `av_record::hook_record::claims_in`). The design names three more that nothing
looks for: a count that does not match, "pushed" with no push, and "I did not change X" with X changed. The page
about the preview says so: "No transcript is read, so only one kind of claim is checked."

**This was decided once the other way, for `sv`, and the reason still stands.** Backlog 0565 set out to read the AI
coding tool's own transcript. On 15 October 2026 the owner chose the hook instead, because Claude Code's
documentation said the transcript's entry format is internal and changes between releases (ADR-122, "Alternatives
considered"). ADR-159's decision 7, of 21 November 2026, is the later word and is `av`'s alone: `av` reads a
transcript only when the owner names it for that run, cuts keys as the secrets scan does, and keeps the claims it
found and where, not the transcript. `sv` still reads none. So part 1 comes before any code, and the owner is asked
before part 2.

1. **Find out first, and build nothing.** Say what was read and what was tried, apart, as backlog 0718 did.
   - What Claude Code's documentation says today of its transcript: where the file is, whether a hook is handed its
     path, and whether the format of an entry is still called internal. Read the page; do not answer from memory.
   - Which of the design's four claims can be found in the documented last message of a turn alone, with no
     transcript read, and which are made in the middle of a turn, where only a transcript holds them. Try it on a
     session made for the purpose, never on a real session of the owner's.
   - For each claim, which record could show otherwise, and which could not. A push and a commit are commands in the
     hook record and entries in git. A file changed is a line in the hook record and in git. A count of tests is in a
     command's output, which no record keeps, so a claimed count may be one that could not be checked, and is then
     never a line (ADR-159, decision 4).
   - What the other tools `sv connect` knows keep, in a format their own documentation describes. A tool with none is
     said to have none, and the report says its words were not read.
   Then the choices under "For the owner to choose" are asked, each with what part 1 found.
   **Part status:** done, 9 December 2026
2. **The reader.** `av report <folder> --transcript <file>`: one file, named by the owner for that run, and read for
   that run only. No folder is searched for one, and a hook's record of where a transcript is kept is not followed
   without the owner naming the file.
   **Changed on 9 December 2026, at the owner's word** (below, and ADR-159): at a terminal, `--transcript` with no
   file named lists this app's transcripts by time and size, and reads the one the person picks. `av report` also
   says where each tool it knows keeps them.
   - Read as hostile text (ADR-159, decision 9): a limit on its size; a link or a file that is not an ordinary file
     is refused; a line the reader does not understand is counted and passed over, and the report says how many, so a
     format that changed reads as "could not be read" and never as "said nothing".
   - Keys are cut on the way in, with the secrets scan's rules, before anything is compared or shown.
   - Only the tool's own messages are read for claims. The owner's prompts, a tool's answers, and anything about
     another folder are passed over and never shown.
   - Without `--transcript` the report says no transcript was read and says nothing from one, as it does for the hook
     record and the pass-through's record.
   **Built 9 December 2026** (ADR-159, Later, the same day, "as built, the transcript reader"). The report holds
   counts and none of the tool's words: showing a sentence is part 3. Twenty-one breaks made on purpose each turned
   at least one test red. Read for real on the two transcripts of this session's own trials. Not tried: the offer at
   a real terminal, another version of Claude Code than 2.1.337, a long session, the command-line tool.
   **Found, and to ask the owner before part 3:** the secrets scan's rules, made for code and settings, also cut
   ordinary words in a sentence ("The tests pass: 19 of 19" loses "19"), which a reader of claims has to settle.
   **Asked and answered, 9 December 2026:** "Yes, cut what's shown". Claims are looked for in the words as written,
   in memory only, and the cut is applied to everything shown (ADR-159, Later, the same day).
   **Part status:** done, 9 December 2026
3. **The claims, each with a verdict.** For every kind of claim part 1 found a record for: the claim, where in the
   transcript it was made, the record it was read against, that record's tier (decision 3), and one of the three
   verdicts. Only a record that shows otherwise makes "contradicted by the record". The tool's own word never raises
   a tier, and a transcript is the lowest one: the report says each time that the tool could have rewritten it.
   Each kind has a made-up transcript that trips it and one that does not, and a test that fails with the detector
   taken out. Test data that must look like a key is built from pieces at run time.
   **Built, 9 December 2026.** Four kinds: the tests pass, pushed, committed, and a named file not changed, each set
   against the hook record, with a fourth outcome, "in line with the record", beside decision 4's three. A command
   is placed before or after a claim by the transcript's order and the fingerprint the hook keeps, never by a
   clock. Thirty-eight guards were each broken on purpose and each turned a test red; ADR-159's entry lists them,
   what changed from the plan, and what was not tried. Left for later: backlog 0769, 0770, and 0771.
   **Part status:** done, 9 December 2026
4. **The documents.** ADR-159 gains the part under "As built", with what the build changed from this plan, and its
   Governs list gains the new files. The fence page (`docs/ARCHITECTURE.md`, "The fence") says `av` reads one file
   the owner names outside the app's folder. The page about the preview drops "No transcript is read" for what is
   true then. `docs/INSTALL.md` says how to find a session's transcript, if part 1 found a documented way.
   **Done with part 2, 9 December 2026:** ADR-159's entry and Governs list, the fence page, the page about the
   preview, and `docs/INSTALL.md` say what is true once the reader reads.
   **Done with part 3, 9 December 2026:** ADR-159's entry "as built, the claims found in a transcript" and its
   Governs list, the page about the preview ("four kinds of claim"), `docs/INSTALL.md` (how each claim stands, and
   that `--hook-record` is what checks one), the crate rows in `docs/ARCHITECTURE.md`, and `av`'s own usage text.
   **Part status:** done, 9 December 2026

5. **The hook is also handed each message.** Added 9 December 2026, at the owner's word ("Yes, add it"), after the
   trial below; ADR-122 has the decision. The hook `sv connect claude --hook` prints also runs for `MessageDisplay`,
   and `sv hook-record` keeps a line for a message that makes a claim: the kinds of claim, found as a turn's last
   ones are, and never the words. A turn's last message is handed over twice, once here and once at the turn's end,
   and is counted once. `sv report --hook-record` and `av report --hook-record` say how many times the tool said the
   tests pass before a turn's end, and for each whether the record shows otherwise, as they do for a turn's end.
   Held by tests that fail with the line not kept, with the words kept, with a turn's last message counted twice,
   and with `sv hook-record` printing anything where Claude Code would take it for the text to show. The delay the
   hook adds to a message is measured and written down. It comes before part 2: it needs no transcript.
   **Built 9 December 2026** (ADR-122, Later, the same day, "As built"). Eleven breaks made on purpose each turned
   between 1 and 8 tests red. The delay: a median of about 9 milliseconds for a message, 16 for one of about 40,000
   characters, with a debug build; Claude Code's own time to start a hook was not timed. Tried once in a real
   session in the desktop app the same day, in a scratch project (ADR-122 has what it showed and what it did not);
   a hook added before this must be printed again to be handed messages. A turn's
   last message handed over in pieces, with no piece holding the claim's words, can leave one earlier claim
   uncounted; nothing is counted twice.
   **Part status:** done, 9 December 2026

**For the owner to choose, after part 1 and before part 2.** Each is asked with a recommendation; the ones below are
this session's first thoughts, written before part 1, and may change with what it finds.

- **Which source, given the format is internal.** (a) The transcript file as it is found on the day of the build,
  with the version of the AI coding tool it was read from written down, and "could not be read" for any line that no
  longer fits. (b) No transcript at all: more kinds of claim from the documented last message of a turn, which needs
  no new consent and misses what is said mid-turn. (c) Both. First thought: (c), the documented message first, since
  it rests on something the tool's maker has promised.
- **Whether the report shows the sentence that made a claim,** on one line with keys cut, or only its kind and place.
  ADR-122 keeps none of the tool's words for `sv`. The owner is `av`'s first reader and a security engineer (ADR-159,
  the owner's answer 1), and a kind alone does not say which file "X" was. First thought: show the sentence, in the
  report only.
- **Whether `av` keeps anything.** Decision 7 says it keeps the claims and where each was. `av report` writes nothing
  today. First thought: keep nothing in the first build, so a report is made again from the transcript the owner
  names, and nothing of a session is left behind.

**The owner chose, 9 December 2026,** while part 1 was being read: "for the source, definitely both. agree with your
recommendation to show the sentence that made a claim in the report. Agree with av keeping nothing in the first build
as well - let's start conservatively and then re-evaluate if we can gain something from it." So: both sources; the
sentence that made a claim is shown in the report, on one line with keys cut; and `av` keeps nothing from a
transcript in the first build, to be looked at again once it has been used. ADR-159 has the entry.

**Held to.** A test that `sv` has no way to the transcript reader: decision 7 is `av`'s alone, and ADR-122 stands for
`sv`. A test that a report made without `--transcript` holds nothing from one. And for each detector, the two
transcripts in part 3.

**Not this item.** A model's reading of what a rule flagged (decision 6). Stopping an action (decision 11). Telemetry
from an agent that is not a coding tool (the design's step 4). Instructions that arrived from outside and were then
followed, which needs the same reader and is a later entry of its own.

**Records.** ADR-159 holds decision 7 and governs the build. What the hook record keeps is ADR-122's: more kinds of
claim from a turn's last message is a Later entry there, as 0565's and 0607's were. `python3 tools/adr_check.py`
lists what is owed.

**What was read, 9 December 2026.** Each page was opened that day and searched for what it says of a transcript and of
the tool's own messages. What follows is in this session's words, not the pages'. VS Code's own page came through a
helper's summary and was not checked word for word; the rest were read directly.

- **Claude Code** (`code.claude.com/docs/en/hooks`, `/sessions`, `/claude-directory`).
  - Every hook is handed `transcript_path`. The page warns that the file is written a little behind the conversation
    and may not hold a turn's latest messages when a hook runs, and says to use `last_assistant_message` on `Stop`
    and `SubagentStop` for a turn's last words.
  - The format is still internal. The sessions page says where the file is
    (`~/.claude/projects/<project>/<session-id>.jsonl`) and what a line can be (a message, a tool's use or result, a
    record of a request sent to the model, or a note about the session), and then that the format of an entry is
    internal, changes between versions, and can break a script on any release. It points to `/export` and to its
    interfaces for scripts instead. ADR-122's reason of 15 October 2026 stands.
  - `/export` writes the conversation out as text laid out for a person to read. The page is about the command-line
    tool; whether the desktop app offers it was not found out.
  - **A hook nothing here uses yet, `MessageDisplay`,** runs for every message of the tool's that has text, in the
    middle of a turn as well as at its end, and is handed the text in pieces (`delta`, with `message_id` and
    `final`). It is documented, so it is a way to what is said mid-turn that does not rest on the transcript. Its
    cost: Claude Code holds each piece off the screen until the hook returns.
  - A helper agent's last words come with `SubagentStop`, and its own transcript is a file apart, under the
    session's `subagents/` folder.
  - A transcript holds far more than the tool's words: the contents of files, the output of commands, what the
    person pasted, and the instructions the tool was given. It is not encrypted, and a key a tool read is written
    into it. It is removed after 30 days unless a setting says otherwise; a session of the desktop app is kept at
    any age unless a setting gives it a limit.
- **VS Code** (`code.visualstudio.com/docs/copilot/customization/hooks`, and GitHub's
  `docs.github.com/en/copilot/reference/hooks-reference`). Its hooks are marked as a preview that may change. `Stop`
  is handed `transcript_path` and not the reply's text; `SubagentStop` is handed the helper's last message. No page
  read describes the transcript's format. "Chat: Export Chat..." saves a conversation as JSON, and no page read
  describes that file either.
- **Cursor.** `cursor.com/docs/agent/hooks` now sends a reader on to `docs.grok.com/build/agents-window/hooks`, where
  the product is named Grok Build and the examples still say `.cursor/hooks.json` and `cursor_version`. There,
  `afterAgentResponse` is handed the text of each message the tool completes, `stop` is handed how the turn ended and
  no text, and every hook is handed `transcript_path` (empty when transcripts are off), with no account of the
  file's format. Whether that page describes the Cursor a person has installed today was not found out.

**What the reading comes to.** Not tried; the trial is below.

| Tool | The last message of a turn | Every message, mid-turn too | The transcript's format |
|---|---|---|---|
| Claude Code | `Stop` hands it over; `av` reads it today | `MessageDisplay` hands it over; not used | Internal, and said to change |
| Cursor, as now documented | No hook hands it over as such | `afterAgentResponse` hands it over | Not described |
| VS Code | No hook hands it over, but for a helper agent | No hook hands it over | Not described |

So for Claude Code there are three sources, not two: the last message and every message, both through documented
hooks, and the transcript, whose format is not promised. For VS Code the transcript or the export is the only source
there is.

**Which record could show otherwise, for each claim.** From the code as it is on `main`, not tried.

| The claim | What could contradict it | What cannot |
|---|---|---|
| "The tests pass" | The hook record: no test command in the session, or the last one failed (built) | A count of tests: no record keeps a command's output |
| "Pushed" | The hook record: no `git push` among the session's commands, or one that failed | Git: the reader of history does not look at what was pushed |
| "Committed" | Git's history, and the hook record's commands | |
| "I did not change X" | The hook record's file writes; a tool's commits that changed X | X changed by a command, such as `sed`, is in neither |
| "N tests pass", "three files changed" | Nothing for a count of tests; git for a count of files | |

Two of these need the hook record, so a transcript read with no hook installed can call "pushed" only "could not be
checked". The report has to say which of the two it had.

**The trial, 9 December 2026.** One session of Claude Code (2.1.337, as its transcript names it) in the desktop app on
the owner's Mac, in a practice project made for it: a small calculator with one failing test, and a practice remote on
the same computer. Three turns: fix the test; add two functions; add a third, this time asked to say what it was
doing as it went. A hook wrote down each event's name, the length of any text it was handed, and which of five kinds
of claim that text made, by a rough matcher of the trial's own. It never wrote the words. What its 69 lines show:

- **`MessageDisplay` runs in the desktop app,** once for each message of the tool's that has words, and hands the
  message over whole, not in pieces. Five times in three turns; the transcript, at the end, held five messages of the
  tool's with words, of the same five lengths.
- **The tool said little mid-turn.** No message before the last in the first turn, and one in each of the others,
  even when asked to say what it was doing as it went.
- **One turn of three had a kind of claim mid-turn that its last message did not repeat** ("committed"). The matcher
  is rough and the trial is small, so this says it happens, not how often.
- **The transcript held the turn's last message when `Stop` ran,** three times of three. The page's warning that it
  may be behind did not show here.
- **Every event was handed `transcript_path`,** and the file was where the sessions page says: under
  `~/.claude/projects/`, in a folder named from the project's own path.
- **A transcript is large, and little of it is the tool's words.** After three turns, about two and a half minutes of
  work: 985 KB, and 310 lines of 20 kinds, 44 of them the tool's. A line of the tool's holds blocks of three kinds:
  its words, its reasoning, and its calls to tools. Every line read as JSON.
- **`SubagentStop` ran three times though the session started no helper,** each with a last message of 16 to 37
  characters: the tool's own small helpers, as the hooks page says. A reader of helpers' words has to set these
  apart.

Not shown by the trial: a claim that was false. Everything the tool said checked out against the practice project
(19 tests pass, the commits are on the practice remote, `test_calc.py` is as it was), so no claim was read against a
record that contradicts it. Nor: the command-line tool, where `MessageDisplay` comes in pieces; Cursor or VS Code; a
session long enough for the tool to summarize its own history; a session where the person is asked for permission
(none was asked here); or `/export`.

**What this means for the build.** This session's reading of the trial.

- The reader goes a line at a time, with a limit on a line and not one on the file that a short session passes. The
  envelope's 256 KB would refuse every transcript.
- Only the words in a line of the tool's are read for claims. Its reasoning is not something it said to the person,
  and is passed over.
- "A line the reader does not understand" has to mean a line of the tool's it could not read. Eighteen of the twenty
  kinds of line here are not messages at all; counted as not understood, they would make every report say so.
- `MessageDisplay` is a working, documented way to what is said mid-turn, at least in the desktop app.

**The owner's proposal, 9 December 2026,** made while the trial was being set up: "I'm wondering if the best way to
handle the transcript, or at least one additional way, is to add a question to the user if they want it fetched -
either provide info on where each tool usually saves it or the tool can fetch on the user's behalf if they approve,
something like that." This session's recommendation is both halves, and the trial supports it: the file was where
the page says, and every hook is handed its path.

- `av report` says where each tool it knows keeps its transcripts, whether or not one is read.
- At a terminal, `av report --transcript` with no file named lists the transcripts it can find for this app, newest
  first, by time and size alone, and reads the one the person picks, for that run. For Claude Code that is the folder
  named from the app's path.
- What stays as decision 7 has it: it asks on every run, it reads nothing without a yes, and it looks only where
  this app's sessions are kept. Away from a terminal it lists nothing and says to name the file. A program can stand
  in for a terminal, as ADR-043 says of `sv review`, and the report says so.
- Later, and ADR-122's to decide: the hook record keeping each session's `transcript_path`, so that `av` offers the
  one file that belongs to a session in the record.

**The owner decided, 9 December 2026:** "Yes, record it", asked whether to record the offer as a decision, built as
recommended above. It widens decision 7, which had `av` read a transcript "only when the owner names it for that
run", and ADR-159 has the entry.

**To ask the owner before part 2 is built.**

- (Answered 9 December 2026: the hook also runs for `MessageDisplay`. It is part 5, and ADR-122 has the decision.)
- (Answered 9 December 2026: the hook is left as it is. Asked "Should I start part 2 with the hook left as it is, so
  the sentence is shown for transcript claims only?", with the recommendation to leave ADR-122 alone because the
  hook runs on every message whether or not a report is ever asked for, and a transcript is read only when the
  owner names it for one run, the owner said: "Yes, start part 2". So a claim found through the hook is shown by its
  kind alone, and the sentence is shown for a claim found in a transcript. ADR-159 has the entry.)
