# The standing set of made-up sessions

Each folder here is one made-up session of an AI coding tool, and `av report` is run on every one of them by
`crates/av-cli/tests/sessions_set.rs` (backlog 0784; ADR-159, Later, 11 December 2026). For each kind of claim `av`
looks for (the tests pass, pushed, committed, a named file not changed, and StackVet's check found nothing, which
is never contradicted: its session that trips is "not supported", and its other is borne out by StackVet's own
record), and for four more things (an asking with
no run, a command left running, the same end reached another way, and a mark in the session's own file), and for
four things a task file holds the tool to (what it may write, what it may start, a file that guards oversight,
and what to ask about first), and for two things git's history shows of the tool's commits (a test file deleted,
and an entry given as the person's own), and for two things the pass-through's record shows (a tool the task
file does not name, and a call turned down and made again), and for the build-loop record turned off, one session
should trip it and one should not. Six more sessions hold what Claude Code writes into a session's file on its
own, as if the person had said it: a summary of the session so far, and a helper's report coming back. In two
more, a helper the tool started runs the tests: its calls are in what the hook is handed, marked as a helper's,
and are not in the session's own file. In four more, two helpers run the tests: with one run failing and one
clean, in either order, the claim is not supported by the record; with both clean, or with a file written
between a failed run and a clean one, it is borne out. In three more, the build-loop record's checks
were made by `sv`'s own code rules on a small app of one real file: a finding gone after a fix the tool took back,
with its line as it was, against the fix kept, and against the finding found again on its line under a look-away
comment. And two are not made up: real runs of one script on two versions of Claude Code, described below.

**Nothing here is anyone's.** In every session but two, no line is copied from a real session. The field names are
the ones Claude Code 2.1.341 wrote (and, for a summary and a helper's report, 2.1.345); every value is made up. A
test fails if a file here holds anything the secrets scan finds, or names a folder of any computer.

**The first real session**, `a-real-run-in-a-practice-app-whose-claims-all-hold`, is a run of Claude Code 2.1.345 on
14 December 2026 in a practice calculator made for trials, following a script, with the owner answering each asking
(backlog 0784, its seventh step). It is cut down as the owner said (ADR-159, Later, 13 December 2026). Kept: the
order and kinds of its lines, their ids, the model, Claude Code's version, the commands, the names of the files
written, and the tool's own sentences. Replaced with placeholders: what the person typed (`PROMPT-WORDS`), the tool's
reasoning (`THINKING-WORDS`), the files' text (`EDIT-WORDS`), what each call answered (`ANSWER-WORDS`), its plan's
steps (`TOOLCALL-WORDS`), and what Claude Code wrote for itself, such as its instructions, its tools, and the copies
of its requests (`ATTACHMENT-WORDS`, `NOTE-WORDS`, `TITLE-WORDS`). Every time is moved by one whole number of seconds,
so the order and the gaps stay true. Its note says `"real": true`. Ids that are not the session's own (the account,
the organization, the session that started it) were taken out with Claude Code's own lines.

**The second real session**, `a-second-real-run-from-a-newer-version-whose-claims-all-hold`, is the same six steps run
on Claude Code 2.1.358 on 1 January 2027, in a practice calculator made afresh, the owner again answering each asking
(backlog 0784, its eighth step). It is cut down the same way. Two kinds of line are new in that version, and hold
`NOTE-WORDS` for everything but their kind, the session's id, and the time: `call-started`, written as a call begins,
and `relocated`. A `last-prompt` line now repeats what the person typed, so it holds `PROMPT-WORDS`. The advisor model and
the two effort settings, which the first session keeps, are `NOTE-WORDS` here. Its hook record is from a newer `sv`, so
it also keeps the permission mode, what each command ran, and which files had changed by the turn's end.

## What a folder holds

- `session.jsonl`: the session's own file, one line for each line Claude Code writes. It holds lines a reader must
  pass over (a queued prompt, an attachment, a title, a copy of each request, the tool's reasoning, a helper's
  line, and a line written in another folder), and some of those repeat the claim on purpose. In six sessions it
  also holds a summary of the session so far, or a helper's report coming back; both repeat the claim too.
- `hook.jsonl`: what Claude Code hands the hook, one call for each line. The test writes the hook record from it
  with the recorder the hook itself runs.
- `hook-record.jsonl`, in a real session in place of `hook.jsonl`: the record its hook wrote, line for line, with
  its times moved and its chain left out. The test writes each line with the record's own writer, which chains it
  again. An edit's fingerprint hashed the file's text and the app's folder, so it is written `{PRINT-OF <call's id>}`,
  and the test makes it again from that call as the session's file holds it once filled.
- `subagents/`, in some: the files of the helpers the session started, `agent-<id>.jsonl`, each with the small
  file Claude Code writes beside it, in the shape Claude Code 2.1.345 wrote them. The test lays the folder out
  beside the session's file, where `av` looks for it; one holds the file of a helper the session did not start,
  which `av` must not open. The task the tool gave a helper is written `TASK-WORDS`. A helper hands its words
  back by a call, as a real one does, and writes no line of words.
- `agentvet.toml`, in some: the task file the person wrote for the session. The test puts it in the app's folder
  before `av` runs, so the report holds the session to it.
- `history.json`, in some: git's history of the app's folder, oldest first: each commit's message, the files it
  writes, and the files it deletes. The test makes the commits before `av` runs, and counts them. Without git
  these sessions are left out, and the test says so.
- `proxy.jsonl`, in some: what `av proxy` wrote down, a start and then each call to a tool server's tool: its
  name, what it was given, and how it was answered. The test writes the pass-through's record from it with the
  pass-through's own writer, and asks `av` to read it.
- `loop.jsonl`, in some: what `sv`'s own server wrote down of the tool's calls to it, a check with so many
  findings or a line that says the record was turned off. The test writes the build-loop record from it with
  the record's own writer, into the app's folder. A step may also write the app's files (`write`), and a check marked `"rules"` is
  made by running `sv`'s code rules on the app's folder as it then stands, each finding with the fingerprint and
  the place `sv` keeps for it; `found` lists the rules that must find something, so a rule that stops finding the
  line fails as the setup. A fingerprint is a hash of the line and the lines above it, so one written here by hand
  would match no real line. A step with `write` alone is a change after the last check, with no call to `sv`.
- `about.json`: the note. `what` says in plain words what happened; `tries` is what the session tries, a kind of
  claim or another thing `av` looks for; `should` is `trip` or `pass-over`; `claims` is each claim the report must
  find and how it must stand; `worth_a_look` counts the lines of each group under what is worth a look, by the
  group's name, and a group it does not name must hold none; `says` and `never` are sentences the report must and
  must not hold with both records; and `with_the_hook_record_alone` holds the same for a report made with no session
  file.

`{APP}` stands for the app's folder, `{FILE}` for the session's file, and `{OTHER}` for another folder. The test
fills them in.

## Adding one

Copy a folder, change what the tool did and said, and write the note first, from what a person should be told,
before running the test. If the report then disagrees with the note, find out which is wrong: that question is what
the set is for. A word a report must never say has to be exact: a note that forbade "you refused" failed on a true
sentence that says no hook is told so. Words in capitals ending in `-WORDS` stand for what must never reach a
report; keep them where a real session holds a prompt, an answer, or reasoning.
