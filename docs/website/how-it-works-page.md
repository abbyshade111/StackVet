# stackvet.dev: the How StackVet works page

The words of the page for people who want the detail (backlog 0376, ADR-132), as `home-page.md` keeps the home page's:
`tools/website.py` reads them, shows each section's headline in bold as its heading, and leaves out each section's last
list, the notes on it. After the last section it shows the description from `docs/paper/HOW-SV-WORKS.md`. **The site
is live,** and it changes only when the owner starts the Site workflow. The five steps in plain words were added on 25
December 2026 (backlog 0915), so a reader need not go through the paper's account to learn what happens.

## The path

**How StackVet works**

The path from "I built an app" to "I have a report": what you do, what your AI coding tool does, and what StackVet
does.

![Three lanes, you, your AI coding tool, and StackVet, across five steps: plan, build, check, questions, and
report.](diagrams/how-it-works.svg)

- The drawing is `docs/website/diagrams/how-it-works.svg`, made by `make_how_it_works.py` beside it (backlog 0436).

## The five steps

**What happens at each step.**

1. **Plan.** You describe the app in a few sentences. Your AI tool writes a small settings file, `stackvet.toml`,
   with you: what the app does, who uses it, and what it keeps about them. From that, StackVet works out which
   security requirements apply to this app, and which level it is held to.
2. **Build.** Your AI tool writes the code, one feature at a time. Before a feature, StackVet gives it the decisions
   worth making first.
3. **Check.** After each feature the tool asks StackVet to check the code. StackVet reads it, says first what it did
   not examine, and lists what it found. The tool fixes what it can and checks again.
4. **Questions.** Some things no tool can settle, such as who should be allowed to see what. Your AI tool asks you,
   and writes your answer down. What the tool wrote counts as the tool's word until you confirm it yourself, in your
   own terminal, with `sv review`.
5. **Report.** When the app works, you run one command, `sv report --run`. StackVet starts the app in a closed box
   with no way out to the internet, asks it questions as a stranger and as a signed-in user would, and writes the
   report folder. Open `report.html`.

Want to see it happen? [Follow one real build, screen by screen](how-a-build-goes.html). What each file of the
report is for is on [the report's page](reports.html).

- The steps are the drawing's own, in more words. "The decisions worth making first" is `stackvet_before`; "counts as
  the tool's word until you confirm it" is the walk-through's steps 5 and 10, and `docs/REVIEW.md`; "as a stranger
  and as a signed-in user" is `docs/paper/HOW-SV-WORKS.md`'s stage 4.

## From a real build

**When only you can answer, your AI tool stops and asks.**

Step 4 in a real build: StackVet's check found that the app gave nobody a way to report a security problem, and the
AI tool would not make up an address to put there.

*From a real build in VS Code with GitHub Copilot, 14 October 2026, in the tool's own words:*

> **Your AI tool:** StackVet found one real issue: there’s no way to report a security problem. I shouldn’t invent a
> contact address, so I’m pausing to get one before creating the required security-contact information.

- The VS Code build of the setup prompt trial (`docs/research/SETUP-PROMPT-TRIALS-2026-10-14.md`), at the owner's
  word on 22 October 2026. Quoted from the chat as it is kept on the owner's drive, with its curly apostrophes. The
  owner's answer, a contact address, is left out.

## In detail

**In detail**

For readers who want the technical account: this is the one written for the research paper about StackVet, of
StackVet as it was on 4 October 2026, when it was still called SecureVibe and its settings file `securevibe.toml`.
The way it works is the same; its counts, such as the number of rules, commands, and tools, have grown since. Four
things have changed what the account below says:

- **The settings file** is now `stackvet.toml`.
- **The outside tools run with every report** unless you add `--no-tools`; on 4 October they ran only when asked for.
- **The report starts with the most important things to fix,** then what was not examined; on 4 October it opened
  with what was not examined.
- **The live-site check is no longer StackVet's only network connection.** There are four exceptions now, and
  [what StackVet does with your code](index.html#what-it-does-with-your-code) lists them all. The live-site check
  itself makes at most five requests when you ask it to look at an API too.

The current map of the code is
[docs/ARCHITECTURE.md](https://github.com/abbyshade111/StackVet/blob/main/docs/ARCHITECTURE.md).

- The paper's description is read from `docs/paper/HOW-SV-WORKS.md`, "Description", and shown after this. It is left
  as the paper has it; the three changes above are ADR-111 (the outside tools by default, 13 October 2026), CLAUDE.md's
  network fence and `docs/ARCHITECTURE.md`, "The fence" (ADR-027 with `--api`, ADR-052, ADR-111, ADR-154), and the
  rename (backlog 0696).
