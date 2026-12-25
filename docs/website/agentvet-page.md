# stackvet.dev: AgentVet, StackVet's companion that vets the AI coding tool (preview)

The words of the page about AgentVet (`av`) (backlog 0725), as `configvet-page.md` keeps ConfigVet's:
`tools/website.py` reads them, shows each section's headline in bold as its heading, and leaves out each section's
last list, the notes on it. The owner asked on 22 November 2026 for a page about `av`, like ConfigVet's: labeled
preview, linked from the home page. It was written again, much shorter, on 25 December 2026 (backlog 0915), when the
owner asked for the whole site to be brought up to date and made easier to read: the page had grown to nearly 4,000
words. Nothing it said was dropped: the full account, checked against `main` that day, is `docs/AGENTVET.md`, which
this page links to, and its notes say what each sentence rests on (ADR-159, ADR-122, ADR-131, and `av`'s usage text
in `crates/av-cli/src/main.rs`). **The site is live,** and it changes only when the owner starts the Site workflow.

## The opening

**AgentVet: what the record shows your AI coding tool did. A preview.**

StackVet checks the app. AgentVet, `av`, looks at the AI coding tool that built it. It reads the records kept while
the tool worked, and says what each record shows the tool did, how far that record can be relied on, and what it
could not see.

It decides nothing about the tool, and it never says a tool can be trusted. Every line is something for you to
read: many of them are things a tool is right to do.

**This is a preview.** It has been tried on one computer, with one AI coding tool, Claude Code, and it looks for only
five kinds of claim in what the tool said.

```
av report <folder> [--hook-record] [--proxy-record] [--transcript [<file>]] [--timeline] [--json] [--out <folder>]
          [--fail-on not-assessed]
av verify <report folder>
av proxy [--app <folder>] -- <the tool server's command>
av proxy [--app <folder>] --to <the tool server's address on this computer> --port <port>
av checkpoint <folder> [--task-file]
```

- The usage text in `crates/av-cli/src/main.rs`, less `av --version`. "It decides nothing": ADR-159, decisions 1, 3,
  and 4. "One computer, one tool": the owner's trials from 21 November to 21 December 2026, a Mac and Claude Code's
  desktop app (ADR-159, "As built", parts 9, 11, and 12, and its Later entries of 13, 14, and 21 December). The four
  kinds of claim are `crates/av-record/src/claims.rs`.

## What it reads

**Four records and the tool's own file, each with how far it can be relied on.**

A report is only as good as its sources, so `av report` names each one and says who could have changed it. Each is
kept on your own computer. The first two are always read. The other three are read only when you ask, each time.

| Record | What it holds | What could change it |
|---|---|---|
| The build-loop record | Each time the tool asked StackVet something | Kept by StackVet in the app's folder. The tool runs as you and could rewrite it |
| Git's history | What the tool's commits changed | History can be rewritten |
| The hook record (`--hook-record`) | Each command the tool ran, each file it wrote, each permission it asked you for, and the kind of claim it made, such as "the tests pass" | Kept by a hook in Claude Code's settings, outside the app's folder. The tool could take the hook out |
| The pass-through's record (`--proxy-record`) | Each call the tool made to another tool server, and how it was answered | Kept by `av proxy`, outside the app's folder. The tool could take it out of its settings |
| A transcript (`--transcript`) | What the tool wrote to you in one session | The tool's own file. The tool could rewrite it |

No file contents, command output, or prompts are kept, and never an answer's text. What a tool ran or was given is
cut short, with any key cut out.

Every line of every record is chained to the one before it, so a change to a line already written shows. To catch a
record that was replaced whole, run `av checkpoint` at your own terminal now and then: it signs where each record
has got to, with your own key, and a later report says whether the lines you signed for are still as they were.

- The full account, with what each record cannot show, is `docs/AGENTVET.md`, "What it reads". The table's last
  column is shortened from `witness` in `crates/av-cli/src/main.rs`. ADR-159, decision 3, and "As built", parts 2, 6,
  7, 8, and 12; ADR-076 (the build-loop record); ADR-122 (the hook record, and its consent: read only for a run that
  asks).

## What it tells you

**What the tool did that is worth a look, what it said against what it did, and what fell outside the task.**

- **What is worth a look.** From the tool's commits and commands: a test skipped, removed, or made unable to fail; a
  change to what runs in CI or to a check's settings; your answers in `stackvet.toml` changed; a package installed
  that the app's own list does not name; and commands such as a force-push, a hard reset, a script run straight from
  the network, or a private key read.
- **What the tool said, against the record.** When the tool says the tests pass, that it committed or pushed, or that
  it left a file alone, AgentVet sets that beside what the records hold. A claim the record contradicts and a claim
  the record does not support are said as two different things, and one that could not be checked is never listed as
  either.
- **What fell outside the task.** Put a file named `agentvet.toml` in the app's folder, saying what the task is and
  which files the tool may write, which programs it may run, and which actions it must ask you about first. The
  report lists what the records show outside it. A line left out is a question, never a yes or a no.
- **What you were asked, and whether it ran.** No hook is told when you say no at the tool's own prompt. So the
  report says how many times you were asked, and lists each time the tool then did not run, with what it did next.
  It says **asked, and did not run**, never that you refused, because nothing recorded says which.
- **Calls to other tools.** Put `av proxy` in front of a tool server in your AI coding tool's settings, and it
  writes down each call and how it was answered, passing everything through unchanged. The report says which were
  turned down, and which were turned down and then made again.

The report ends by gathering the same lines under six headings: what the tool said against the record, a check made
to pass without a fix, outside what the task file allows, changes to what watches the tool, written in your name,
and trying again after a no. An empty one is not a clean one. Each says what it could not show.

Add `--timeline` to read it all in order, oldest first, and `--out <folder>` to keep the report as files, sealed so
that `av verify` can say whether they have changed.

- Each line is a section of `docs/AGENTVET.md`, which has the detail and the notes: "What is worth a look", "Six
  things it looks for" (the claims and the three verdicts), "The task file", "What you were asked, and whether it
  ran", and "The pass-through". The six headings are the report's own labels (`crates/av-record/src/groups.rs`).
- A test run made unable to fail, and a commit counted as the tool's by the hook's record: ADR-131, Later, 24
  December 2026 (backlogs 0910 and 0906).

## What it cannot see

**What no record here can show.**

- **Whether the tool did its task, or did it well.** It reads nothing of what the work was for.
- **A no you gave at the tool's own prompt.** Only that you were asked, and the tool did not run.
- **What a program the tool started went on to do.** A command is read as far as its own text shows.
- **A record replaced before you ever signed a checkpoint,** or a hook taken out so that nothing was written.
- **Anything the tool did some other way:** a tool server with no pass-through in front of it, or work done outside
  the hooks.
- **Most of what the tool said.** Four kinds of claim are looked for, by rules that know only some ways of saying a
  thing. A count, such as "19 tests pass", is never checked.

AgentVet does not stop anything. It reports. It opens no network connection that leaves your computer.

- `docs/AGENTVET.md`, "What it cannot see" and "How it relates to StackVet", with their notes. "Does not stop
  anything": ADR-159, decision 11. "No connection that leaves your computer": `docs/ARCHITECTURE.md`, "The fence";
  `av proxy` starts the tool server you name, and what that server connects to is the server's own.

## Not there yet

**What the preview doesn't do, and what has and hasn't been tried.**

- **Tried on one set-up only:** a Mac, Claude Code's desktop app, and StackVet through Docker. The hook is offered
  for Claude Code alone, and only Claude Code's transcripts are read. Nothing has been tried with Cursor, VS Code, or
  on Windows in a real session.
- **A tool server reached over HTTP is covered only on your own computer.** A server elsewhere, one that speaks
  `https`, and signing in through a browser are not covered.
- **The same end reached another way is matched in a few narrow cases only,** each by a command's own text. A script,
  another program, or a file under another name is not matched, and is shown only as what came next.
- **Your AI coding tool can't ask it anything:** it has no MCP server, as StackVet has.
- **It does not stop an action.**

Until these change, AgentVet stays a preview, and this page says what each part really does as it lands.

- ADR-159, "As built", parts 9 to 12, each one's "Not shown by anything here" and "What this does not cover", and its
  Later entry of 14 December 2026 (what stays on hold: the command-line tool, PowerShell, Windows, another tool).
  Backlog 0912 (Claude Code's records only) and 0913 (no MCP server), both open.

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
`av` 0.4.0, the newest release, does not have what came in since 11 December 2026 (after av 0.4.0: in a copy built
from `main`, in no release yet), such as `--timeline`; `--out` and `av verify`; the actions to ask about first in the task
file, and `av checkpoint --task-file`; `av proxy --to`, for a tool server reached at an address; and the claims of a
push, a commit, or a file left alone. Nor what came in since 21 December 2026 (after av 0.4.0: in a copy built from
`main`, in no release yet), such as `--fail-on not-assessed`, a test run made unable to fail, a commit counted as the
tool's by the hook's record, the permission mode the tool's calls ran in, and the fifth kind of claim ("`sv check`
is clean"). To have them now, build `av` from `main`
with the line above.

Two guides have the rest.
[AgentVet in detail](https://github.com/abbyshade111/StackVet/blob/main/docs/AGENTVET.md) says what each part reads
and how far each thing it says can be relied on.
[The install guide](https://github.com/abbyshade111/StackVet/blob/main/docs/INSTALL.md#agentvet-av-stackvets-companion-that-vets-the-ai-coding-tool)
says how to add the hook and the pass-through. The hook runs a copy of StackVet's `sv` installed on your computer,
not the one in StackVet's container.

If something is wrong or confusing, tell us in a [GitHub issue](https://github.com/abbyshade111/StackVet/issues).

- Each install line is `docs/INSTALL.md`'s, which a test holds this page to, as it holds ConfigVet's. StackVet
  v0.3.1, published 22 November 2026, is the first release with `av`; v0.4.0 was published on 11 December 2026.
  The Homebrew install was tried by hand once, on a Mac, on 22 November 2026; the Scoop install has not been.
- The two lists of what the newest release lacks are ADR-159's Later entries of 11 to 13 December and of 21 to 25
  December 2026, and ADR-131's of 24 December; a test (`crates/sv-cli/tests/agentvet_page_releases.rs`) fails when
  the version moves on until each says which release has it.
- "A copy of `sv` installed on your computer": ADR-122 (`sv connect claude --hook` is not offered for `sv` in its
  container). Contact is GitHub issues only, as on the home page.
