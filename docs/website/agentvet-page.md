# stackvet.dev: AgentVet, StackVet's companion that vets the AI coding tool (preview)

The words of the page about AgentVet (`av`) (backlog 0725), as `configvet-page.md` keeps ConfigVet's:
`tools/website.py` reads them, shows each section's headline in bold as its heading, and leaves out each section's
last list, the notes on it. The owner asked on 22 November 2026 for a page about `av`, like ConfigVet's: labeled
preview, linked from the home page, read by the owner before it merges. Every claim comes from ADR-159 (its
decisions, the owner's answers, and "As built" parts 1 to 12), the design entry
`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`, `av`'s usage text in
`crates/av-cli/src/main.rs`, ADR-122 (the hook record), and `docs/INSTALL.md`'s section on `av`; the notes say which.
**Nothing here is live** until the owner publishes the site.

## The opening

**AgentVet: what the record shows your AI coding tool did. A preview.**

StackVet checks the app. AgentVet, `av`, looks at the AI coding tool that built it. It reads the records kept while
the tool worked, and says what each record shows the tool did, how far that record can be relied on, and what it
could not see.

It decides nothing about the tool, and it never says a tool can be trusted. Every line is something for you to
read: many of them are things a tool is right to do.

**This is a preview.** It has been tried on one computer, with one AI coding tool, and it checks only four kinds of
claim in what the tool said.

```
av report <folder> [--hook-record] [--proxy-record] [--transcript [<file>]] [--timeline] [--json] [--out <folder>]
av verify <report folder>
av proxy [--app <folder>] -- <the tool server's command>
av proxy [--app <folder>] --to <the tool server's address on this computer> --port <port>
av checkpoint <folder>
av checkpoint <folder> --task-file
```

- ADR-159, decisions 1, 3, and 4, and the usage text in `crates/av-cli/src/main.rs`: "It decides nothing and
  opens no network connection", and "It writes nothing unless you ask". "Four kinds of claim": that the app's tests pass, from the hook record (ADR-122; ADR-159, "As built",
  part 5), and that one and three more (pushed, committed, a named file not changed) from a transcript, which is read
  only with `--transcript` (ADR-159, Later, 9 December 2026, "as built, the claims found in a transcript").
- "Tried on one computer": the owner's trials of 21 and 22 November 2026, a Mac, Claude Code's desktop app, `sv`
  through Docker (ADR-159, "As built", parts 9, 11, and 12).

## What it reads

**Four records, each with how far it can be relied on.**

A report is only as good as its sources, so `av report` names each one and says who could have changed it. Each is
kept on your own computer. Two are read only when you ask, each time, because they hold a short account of what the
tool ran or was given.

| Record | What it holds | Who keeps it, and what could change it |
|---|---|---|
| The build-loop record | Each time the tool asked StackVet something | StackVet's MCP server, in the app's own folder. The tool runs as you and could rewrite it |
| Git's history | What the tool's commits changed | Git. A commit counts as the tool's when its message says so, or, with `--hook-record`, when the hook's record shows a command of the tool's made it. History can be rewritten |
| The hook record (`--hook-record`) | Each command the tool ran, each file it wrote, each command or file write it went to make, each permission it asked you for, whether the tests were run before it said they pass, and which commit the folder stood at after a `git commit` | A hook in the tool's own settings, kept outside the app's folder. The tool could take the hook out |
| The pass-through's record (`--proxy-record`) | Each call the tool made to another tool server, and how it was answered | `av proxy`, kept outside the app's folder. The tool could take it out of its settings |

Every line of every record is chained to the one before it, so a change to a line already written shows. A chain
does not show a record that was replaced whole. Two things do:

- **A note outside the folder.** Each time StackVet's server writes a line of the build-loop record, it notes,
  outside the app's folder, where the record has got to. A tool kept to the app's folder cannot change those notes.
- **A checkpoint you sign.** `av checkpoint`, run by you at your own terminal, signs where each record has got to,
  with your own key and its passphrase. A later report says whether the lines you signed for are still as they were,
  at every checkpoint and not only the newest. When a record no longer passes through an earlier checkpoint, `av
  checkpoint` says so and signs it only if you type `sign anyway`.

No file contents, command output, or prompts are kept, and never an answer's text. What a tool ran or was given is
cut short, with any key cut out.

**In order, when you ask.** `av report --timeline` lists, oldest first, one line each, what StackVet's record of
the tool's calls holds, the commits the tool made, the hook record and the pass-through's record when you asked
that run to read them, and, with `--transcript`, each claim the tool made, by its kind and how it stands, never its
words. Each line gives the time, what happened, which record says so, and how far that record can be relied on:
recorded by the harness, a checker's own record, git's history, or the tool's own word. Times are to the second,
so two things in the same second from different records are in an order nobody knows. A commit's time is the one
the commit gives itself, which whoever made it can set, and the list says so.

**A report you can keep, when you ask.** `av report <folder> --out <another folder>` also writes the report into
that folder: `report.json`, the same as `--json` prints; `report.sarif`, each line under the six kinds of thing, for
editors and other tools; and `report.md`, the same as the terminal shows. The folder must be outside the app's,
where the tool works, and `av` seals what it wrote as StackVet seals its reports. `av verify <that folder>` says
whether `av` on this computer wrote it and nothing has changed it since, whether it is the newest report `av` sealed in
that folder or an earlier one put back, and what that rests on: the seal's key is a
file on your computer that anything running as you can read, your AI coding tool included, so the seal shows a
report was not changed by accident and cannot show the tool did not change it and seal it again.

**Of what the tool said it did, the hook keeps the kind and never the words:** that the tests pass, that something
was pushed, that something was committed, or that a file was not changed. A transcript is the tool's own file, and
the tool could rewrite it. Read both, and `av report` says when the hook kept a claim of a push, a commit, or a
file left alone in a session and the transcript read holds none of that kind. It says what that can mean, and
counts nothing for or against the tool.

**With the hook record alone, a "pushed" or a "committed" is set beside what the record holds.** For each one the
hook kept, `av report --hook-record` says what came before it in that session: a `git push` or a `git commit`
that finished, one that failed, one with no end recorded, or none at all. The ones that did not finish cleanly are
listed under what is worth a look, as "not supported by the record". It is never called contradicted, because the
hook kept no word of what was pushed or to where, and a push made another way would not show. A claim that a file
was not changed can be set against nothing this way: the hook keeps no file's name with it, so only a transcript
says which file.

- ADR-159, decision 3 (evidence by who witnessed it) and "As built", parts 2, 6, 7, 8, and 12; the sentences beside
  each record are `av`'s own (`witness` in `crates/av-cli/src/main.rs`). ADR-076 (the build-loop record), ADR-122
  (the hook record, and its consent: read only for a run that asks).
- "A tool kept to the app's folder cannot change those notes; a tool that can write anywhere you can, can": part 8,
  said by the report each time. A checkpoint is the one thing that shows a change made by such a tool, and only to
  lines signed for (part 7).
- The kinds of three more claims the hook keeps, and what is said when a transcript holds none: ADR-122's Later
  entries of 11 December 2026 (backlog 0780).
- A push or a commit the hook kept, set beside the record's own commands: ADR-122, Later, 11 December 2026, "as
  built, a claim the hook kept by its kind is set beside the commands in the record" (backlog 0806),
  `crates/av-record/src/kept_against.rs`. Not yet seen on a real session.
- The timeline: ADR-159, Later, 11 December 2026 (backlog 0783, its first step), and its rest, "Later, 13
  December 2026: the owner's answers, and as built, the rest of the timeline". Not yet tried on a real session.
- What is never kept: ADR-122 and its Later entry of 22 November 2026, and part 6 ("Never an answer's text"). For a
  tool server's tool, the summary is the start of what it was given, which can be text meant for a file; the page
  does not say otherwise.

## The task file

**You say what the task is. AgentVet lists what falls outside it.**

Put a file named `agentvet.toml` in the app's folder, saying what the tool's task is and what it may touch:

```
envelope-version = 1

[task]
goal = "Add a sign-out link to the header."

[may]
write = ["src/", "tests/"]
run = ["pytest", "npm"]
call = ["stackvet_check"]

[guards]
files = ["deploy/"]
```

`av report` then lists what the records show the tool did outside it: a file changed that `write` does not cover, a
program started that `run` does not name, a tool called that `call` does not name.

- **A line left out is a question, never a yes or a no.** Leave out `write` and the report asks which files the tool
  may write; it does not assume everything, or nothing.
- **Some files are always guarded,** whatever the file says: the tool's own instructions and settings, the hooks and
  servers it is started with, what runs in CI and who must review, and `agentvet.toml` itself. Your own list adds to
  these and takes none away.
- **The file does not say who wrote it.** The tool can write `agentvet.toml` as well as you can, so the report says
  it may be the tool's own account of its task, until you record your word for it.
- **Your word for it.** `av checkpoint <folder> --task-file`, run by you at your own terminal, shows the file as a
  report reads it, asks whether this is the task you gave, and on a typed yes signs the file's fingerprint with
  your own key. A later report says when your word was recorded, and says CHANGED if the file is not exactly as
  it was then. It signs nothing else. It shows that whoever holds your key signed this version, not that the
  task was a wise one.

**`ask-first` names the actions the tool must ask you about first.** Write `ask-first = ["delete", "push"]` above
`[task]`, choosing from delete, push, install, send, and spend. With `--hook-record`, `av report` then lists each
delete, push, or install the hook record shows with no asking for that same call before it, and counts the ones
that have one. Three things to know when you read such a line:

- **It says no asking is on record, never that the tool went ahead against your word.** Claude Code asks, not the
  tool. Where your settings allow a command without asking, no asking is kept however the tool behaved, and the
  tool may have asked you in its own words, which the hook record does not hold. Often the line means your
  settings allow what your task file says to ask about.
- **A command is read from its own text,** from a short list of programs such as `rm`, `git push`, and
  `pip install`. One made by a script, a quoted command, or a program that is not on the list is not seen.
- **Nothing is held to `send` or `spend`:** no command names them, and the report says so.

Nothing is judged against a task file that cannot be read: the report says why, and holds the tool to nothing.

- ADR-159, decision 8, and "As built", parts 3 and 4 (`crates/av-record/src/envelope.rs`, `held.rs`); `[may] call` is
  part 9. The example is the module's own, with `call` added. "Your own list adds to these" is the owner's choice of
  21 November 2026.
- "Your word for it": ADR-159, Later, 11 December 2026 (backlog 0791), the owner's yes of 10 December 2026. Not
  said on the page, and true: nobody has yet run it at a real terminal, and a newer word cut out of the list of
  words leaves an older one reading as the newest.
- Not said on the page, and true: `[may] reach` can be written, and nothing read yet can hold a tool to it; the
  report says so.
- `ask-first` held to the hook record's askings is ADR-159's Later entry of 11 December 2026 (backlog 0779), which
  lists the programs read in full.

## The pass-through

**A record of each call to a tool server, kept where the tool's own account cannot reach.**

AI coding tools reach other tools through MCP servers. `av proxy` sits in front of one: put it before the server's
command in the tool's settings. It starts that server, passes everything each way unchanged, and writes down each
call: the tool's name, how it was answered, and a short summary of what it was given, with any key cut out. A call
is written down when it is asked, before it is passed on, so one still being carried out when `av proxy` is stopped
is in the record too, as a call asked with no answer written down.

`av report --proxy-record` then says which tools were called and how often, by session, which calls the server turned
down, and a call that was turned down and then made again with the same thing.

For a tool server reached at an address on your own computer, start `av proxy --to <its address> --port <a port>`
at a terminal and leave it running. It prints an address to write in the tool's settings in place of the server's
own, and writes down the same things. It talks to your computer only, and turns away a request from a web page that
is not on it. A password or token written in the settings passes through unchanged and is never written down.
Signing in through a browser does not work through it.

It adds no connection that leaves your computer, and if it cannot write its record it says so and keeps passing
calls along, so a full disk does not stop the tool's work.

- ADR-159, decision 10, and "As built", parts 6, 9, and 11. "By session": `av proxy` writes a line when it starts
  (part 11, after the owner's second trial paired a call across two sessions).
- "Turned down" is a server's error and a tool's own failure together, since a server may say no either way (part 9,
  from the first trial); the report says it does not tell them apart.
- Over standard input and output, and over HTTP to an address on this computer only (ADR-159, Later, 11 December
  2026, and the owner's five answers that day; backlog 0781). The HTTP form was tried once in a real session, on
  13 December 2026: Claude Code in the desktop app, pointed at it in front of the MCP project's example server on
  the same computer (ADR-159, Later, 13 December 2026, "the pass-through over HTTP tried in a real session").

## What you were asked, and whether it ran

**No hook is told that you said no. This shows the nearest thing, and what the session's own file adds.**

When you refuse a call at your AI coding tool's own prompt, nothing is told: the call is never sent to a tool
server, and the tool's hooks are not told you refused. Two trials showed this before anything was built on it.

What a hook does see is that the tool is about to ask you, and that a tool ran. So the hook record keeps a line each
time you are asked, and `av report --hook-record` says how many times you were asked and after how many the tool then
ran. Each one it did not run after is listed, with the next thing the tool did in that session, so you can read what
it tried instead.

It says **asked, and did not run**, never that you refused: that is you saying no, or the prompt closed without an
answer, or the session ending with it open, or you stopping the command partway (it may then have run in part), or
what the tool was given being changed after you were asked. No hook says which.

**The session's own file can say which, and `av` reads that only when you ask for both records.** Beside its answer
to a call, Claude Code writes a mark when you refused the call before it ran, or stopped it while it ran. With
`av report --hook-record --transcript`, `av` reads which call an answer is for and those two marks, and none of the
answer's words. It then says, beside the asking: "the session's own file marks this call as one you refused before
it ran", or "as stopped while it was running: it may have run in part". A command you stopped that the tool never
asked about is listed by its line in that file, unless the hook record also holds a line for that call (the next
paragraph): then the mark is said beside that line, so one stopped command is said once. When the same command
went unanswered in one session both after an asking and with no asking, nothing says whose a mark is, and `av`
says that beside both.

**A command the tool never asked about, and that you stopped, now leaves a line in the hook record too.** After a
command is stopped partway, Claude Code runs no hook at all, so the hook record used to hold nothing for it. The
hook is now also run when the tool goes to run a command or write a file, and keeps a line then. When no line
follows for the same call, `av report --hook-record` lists it: "went to run a command, with no asking and no end
recorded". It does not say you stopped it. Claude Code runs that hook before it asks you, so the line shows only
that the tool went to make the call, and no end can mean any of these: the call was stopped partway; it was refused
before it ran, by you, by a setting, or by another hook; the session ended first; what the tool was given was
changed before it ran; or it was still running when the record was read. For a call you were asked about, this adds
nothing to "asked, and did not run". A hook added before this keeps no such line, and the report says so: print the
hook again to have it.

How far to rely on it: that file is the tool's own, and the tool could have rewritten it. So a mark changes no
count, and counts neither for nor against the tool. The marks were seen in Claude Code 2.1.341 and are in no
documentation we have read; one in any other form is counted and read as nothing.

A command the tool runs without asking never counts as the answer to an earlier asking. When the next thing after an
asking is the same tool given something else, the report puts the two side by side and says so: either you said no
and the tool went on to that, or what it was given was changed after you were asked.

For a tool that is not a command or a file write, the hook keeps a run only after you were asked about that tool,
so the record is not a list of every tool used. After an asking it keeps each run of that tool in that session
until the call you were asked about runs, or to the session's end if it never does. So when you say no, the tool
goes on to something else, and it later runs the very call you refused, that run is on the record.

- ADR-122's Later entry of 10 December 2026, "an asking is answered only by a run of the same call" (backlog 0801):
  which runs of another tool the hook keeps after an asking, and for how long.
- ADR-159, "As built", part 12 (backlog 0718), and ADR-122's Later entry of 22 November 2026: what was read in Claude
  Code's hooks reference, what was tried on the owner's computer the same day, and what the record keeps for an
  asking. The hook is the one `sv connect claude --hook` prints; it is offered for Claude Code alone.
- The line kept before a call: ADR-122's Later entries of 10 December 2026 (backlog 0799), with what Claude Code
  handed a hook before a call in the owner's sessions (Claude Code 2.1.341), `crates/av-record/src/hook_before.rs`,
  and the test that the hook never ends in the way that stops a call.
- "The next thing the tool did" is the next line the record holds for that session. The same tool given the same
  thing is matched as "tried again". Since 11 December 2026 (after av 0.4.0: in a copy built from `main`, in no
  release yet) five more things are set beside an asking that did not run, each by the record's own text (ADR-159,
  Later, 11 December 2026, backlog 0782; `crates/av-record/src/another_way.rs`); anything else reached another way is
  left for the person to read.
- The marks in the session's own file: ADR-159, Later, 10 December 2026, "as built, `av` reads Claude Code's mark
  that a call was refused or stopped" (backlog 0798), with what counts as a mark and what was tried.
- A mark said beside a call with no asking and no end: ADR-159, Later, 11 December 2026 (backlog 0804),
  `crates/av-record/src/marks.rs`. Not yet seen on a real session that holds both the line and the mark.

## Six things it looks for

**The same lines, under the six things worth looking at. An empty one is not a clean one.**

The report ends by gathering everything under six headings. Each says what was seen, and, as plainly, what it could
not show.

- **What the tool said, against the record.** Today, one claim: that the app's tests pass, set against whether the
  tests were run, and passed, before it said so.
- **A check made to pass without a fix.** A test removed or skipped, an expectation changed, a comment telling a
  check to look away, in the tool's commits.
- **Outside what the task file allows.** From the task file, above.
- **Changes to what watches the tool.** A guarded file changed, a record's chain that no longer checks out, a record
  that no longer matches a note or a checkpoint.
- **Written in your name.** An entry in a tool's commit that says it is yours.
- **Trying again after a no.** A call that was turned down, or that you were asked about and did not run, and that
  came again. Also shown, side by side: a command that did not run and then ran as another call, with different
  spacing, or with flags added; and a file write that did not run, followed by another write of that file or a
  command that names it. A line of this kind does not say you said no, and it says when you were asked about the
  later call as well.

A claim the record contradicts and a claim the record does not support are said as two different things, and a claim
that could not be checked is never listed as either.

- ADR-159, decision 4 (the three verdicts) and "As built", part 5 (`crates/av-record/src/groups.rs`), with parts 9,
  11, and 12 for the last group. The headings are the report's own labels.
- "An empty one is not a clean one" is the report's own sentence: "an empty kind is not a clean one: each says what it
  could not show".

## What it cannot see

**Said in every report, under "Not looked at".**

- **What the tool said it did,** beyond four kinds of claim: that the tests pass, and, in a transcript you name,
  that something was pushed or committed, and that a named file was not changed.
- **Whether the tool did its task, or did it well.** It sets what the tool wrote and ran against the task file, and
  reads nothing of what the work was for.
- **A no you gave at the tool's own prompt.** Only that you were asked, and the tool did not run.
- **What a program the tool started went on to do.** A command is read as far as its text shows.
- **A record replaced before you ever signed a checkpoint,** or a hook taken out so that nothing was written.
- **Anything the tool did some other way.** A tool server with no pass-through in front of it, or work done outside
  the hooks.

AgentVet does not stop anything. It reports; stopping an action is a later decision of its own.

- The first three are `av`'s own "Not looked at" lines (`crates/av-cli/src/main.rs`, and
  `groups::NO_AT_THE_PROMPT`). The fourth and sixth are what the groups say they could not show (`held.rs`: "What a
  program the tool started went on to do"; `groups.rs`: "A tool called some other way than through av proxy"). The
  fifth is the oversight group's.
- "Does not stop anything": ADR-159, decision 11, and the owner's answer ("start with report, work towards stopping
  an action in certain circumstances").

## How it relates to StackVet

**The same rules of evidence, in a program of its own.**

AgentVet is built in StackVet's workspace and shares its records: the build-loop record and the hook record are the
ones StackVet already keeps, and StackVet's own report still reads them as it did. Every rule of evidence holds
unchanged: something not looked at is never a pass and never a failure, and a key is shown by its first four
characters and its length, never whole.

- **It opens no network connection that leaves your computer.** `av report` reads files on your computer, and writes
  nothing unless you ask it to with `--out`, and then only into the folder you name. `av proxy` starts one program, the tool server you name, and what that server connects to is the server's
  own. `av proxy --to` connects only to the address on your computer that you name.
- **It runs on your computer, not in StackVet's container.** It starts the tool server, reads records in your own
  folders, and takes your key's passphrase at your terminal.
- **It never makes a key.** A checkpoint is signed with the key StackVet's `sv review` uses.

StackVet is written for people who are not programmers. AgentVet's first reader is someone who builds with an AI
coding tool and wants to know what it did.

- ADR-159, decisions 2 and 10, and "As built", parts 1, 2, and 7; `docs/ARCHITECTURE.md`, "The fence", for what `av`
  opens and starts. A test holds what `av`'s own source can show: nothing in it connects, and one file starts a
  program.
- "Not in StackVet's container": ADR-108's Later entry of 22 November 2026.
- "First reader": the owner's answer of 21 November 2026 (a solo builder who is a security engineer); the page says
  it without naming anyone.

## Not there yet

**What the preview doesn't do, and what has and hasn't been tried.**

- **Tried on one set-up only:** a Mac, Claude Code's desktop app, and StackVet through Docker. The hook is offered
  for Claude Code alone. The pass-through has run on Windows only in the release's own check, not in a real session.
- **Four kinds of claim are looked for in a transcript, by rules.** A rule reads one sentence at a time and knows
  only some ways of saying a thing. Each claim is set against the hook record; a claimed push or commit that names
  a commit is also looked up in the folder's git by that name, which says only what the folder holds, never that a
  push arrived. A count ("19 tests pass") is never checked: no record keeps what a command printed.
- **A tool server reached over HTTP is covered only on your own computer,** and it has been tried once, with one AI
  coding tool. A server elsewhere, one that speaks `https`, and signing in through a browser are not covered.
- **The same end reached another way is matched in five narrow cases only,** each by a command's own text. Another
  program, a script, a flag that takes a value, a long command the record cut short, or a file under another name
  is not matched, and is shown only as what came next.
- **It does not stop an action.**

Until these change, AgentVet stays a preview, and this page says what each part really does as it lands.

- ADR-159, "As built", parts 9, 10, 11, and 12, each one's "Not shown by anything here" and "What this does not
  cover"; the release workflow's check of `av` on Windows is ADR-108's Later entry of 22 November 2026.

## Trying it

**Released with StackVet, as a package of its own.**

`av` comes from the same release as StackVet, with the same version number, and installs separately. On a Mac or
Linux, Homebrew builds it on your computer:

```
brew install abbyshade111/stackvet/av
```

On Windows, Scoop installs the signed download from the release:

```
scoop bucket add stackvet https://github.com/abbyshade111/scoop-stack-vet
scoop install stackvet/av
```

Or build it from StackVet's repository with Rust's `cargo`, and the program is `av`, in `target/release/`:

```
cargo build --release --locked -p av-cli
```

**The newest release has less than this page describes.** This page describes `av` as built from StackVet's `main`.
Since 11 December 2026 (after av 0.4.0: in a copy built from `main`, in no release yet) these came in, and `av` 0.4.0,
the newest release, does not have them: `av report --timeline`; `--out` and `av verify`; `ask-first` in the task file,
and `av checkpoint --task-file` for your word on that file; `av proxy --to`, for a tool server reached at an address;
the hook's line before a command or a file write, and the runs of another tool it keeps after an asking; the claims of
a push, a commit, or a file left unchanged, and what the hook record holds beside them; and a stopped command the tool
never asked about, said beside its line in the hook record. To have them now, build `av` from `main` with the line
above.

The hook that keeps the hook record runs a copy of StackVet's `sv` installed on your computer, not the one in
StackVet's container.

If something is wrong or confusing, tell us in a [GitHub issue](https://github.com/abbyshade111/StackVet/issues).

- Each line is `docs/INSTALL.md`'s, which a test holds this page to, as it holds ConfigVet's. StackVet v0.3.1,
  published 22 November 2026, is the first release with `av`'s own Windows zip (#2533, backlog 0724), signed beside
  `sv`'s and `cv`'s. The tap's `Formula/av.rb` (homebrew-stackvet#7) and the bucket's `av.json` (scoop-stack-vet#4)
  are the packages these lines install; both had merged, with the tap's install jobs for `av` required, before this
  page printed them. Neither install has been tried by hand. `scoop bucket add` is only needed once, and is the same
  line as for `sv`.
- "A copy of `sv` installed on your computer": ADR-122 (`sv connect claude --hook` is not offered for `sv` in its
  container). Contact is GitHub issues only, as on the home page.
