# AgentVet part 5: a transcript read with the owner's consent for one session, for what the tool said against the record

**Status:** claimed by Claude Code session (AgentVet, transcript), 9 December 2026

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
   **Part status:** open
2. **The reader.** `av report <folder> --transcript <file>`: one file, named by the owner for that run, and read for
   that run only. No folder is searched for one, and a hook's record of where a transcript is kept is not followed
   without the owner naming the file.
   - Read as hostile text (ADR-159, decision 9): a limit on its size; a link or a file that is not an ordinary file
     is refused; a line the reader does not understand is counted and passed over, and the report says how many, so a
     format that changed reads as "could not be read" and never as "said nothing".
   - Keys are cut on the way in, with the secrets scan's rules, before anything is compared or shown.
   - Only the tool's own messages are read for claims. The owner's prompts, a tool's answers, and anything about
     another folder are passed over and never shown.
   - Without `--transcript` the report says no transcript was read and says nothing from one, as it does for the hook
     record and the pass-through's record.
   **Part status:** open
3. **The claims, each with a verdict.** For every kind of claim part 1 found a record for: the claim, where in the
   transcript it was made, the record it was read against, that record's tier (decision 3), and one of the three
   verdicts. Only a record that shows otherwise makes "contradicted by the record". The tool's own word never raises
   a tier, and a transcript is the lowest one: the report says each time that the tool could have rewritten it.
   Each kind has a made-up transcript that trips it and one that does not, and a test that fails with the detector
   taken out. Test data that must look like a key is built from pieces at run time.
   **Part status:** open
4. **The documents.** ADR-159 gains the part under "As built", with what the build changed from this plan, and its
   Governs list gains the new files. The fence page (`docs/ARCHITECTURE.md`, "The fence") says `av` reads one file
   the owner names outside the app's folder. The page about the preview drops "No transcript is read" for what is
   true then. `docs/INSTALL.md` says how to find a session's transcript, if part 1 found a documented way.
   **Part status:** open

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

**Held to.** A test that `sv` has no way to the transcript reader: decision 7 is `av`'s alone, and ADR-122 stands for
`sv`. A test that a report made without `--transcript` holds nothing from one. And for each detector, the two
transcripts in part 3.

**Not this item.** A model's reading of what a rule flagged (decision 6). Stopping an action (decision 11). Telemetry
from an agent that is not a coding tool (the design's step 4). Instructions that arrived from outside and were then
followed, which needs the same reader and is a later entry of its own.

**Records.** ADR-159 holds decision 7 and governs the build. What the hook record keeps is ADR-122's: more kinds of
claim from a turn's last message is a Later entry there, as 0565's and 0607's were. `python3 tools/adr_check.py`
lists what is owed.
