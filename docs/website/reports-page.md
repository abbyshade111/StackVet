# stackvet.dev: the reports page

What each file of a StackVet report is for, who reads it, and an example of each (backlog 0413). Words first, as the
home page's are (`home-page.md`). **The site is live,** and it changes only when the owner starts the Site workflow.
The home page's section 4 links here.

## What you get

**One folder, fourteen files, each with a reader of its own.**

When StackVet checks your app, it writes a folder named `stackvet-report` inside the app's folder. Start with
`report.html`: it is the whole report on one page, and it ends with this same list.

| File | What it holds | Who it is for |
|---|---|---|
| `report.html` | The whole report on one page: what to fix first, what was not examined, and every requirement that applies | You, in a browser: double-click it |
| `compliance.md` | Every requirement that applies, chapter by chapter, with what is known of each; the threats; what only you can check; and the tests worth writing | Anyone who needs the whole picture against the standards, you or someone you show it to |
| `security.md` | What the checks found, each in full (where, the code, how sure, why it matters, what to do, and how to set it aside), then what was not examined | Whoever fixes the code, you or your AI coding tool |
| `low-findings.md` | Every low-severity finding in full, where the other reports group them by rule | You or your AI coding tool, when you want the detail |
| `before-going-live.md` | What to do or confirm before the app is on the internet, in the order you would do it, with what could not be verified at its end. It credits nothing | You, or whoever puts the app on the internet |
| `fix-now.md` | What needs attention, worst first, each with where it is and what to do: the findings of security.md that are things to fix | You or your AI coding tool, first |
| `your-decisions.md` | The questions only you can answer, the checks only you can make, and what you signed that stops counting soon, from compliance.md | You |
| `not-examined.md` | What this report could not look at, and why, with the outside tools' runs, from compliance.md | You, before you read anything as safe |
| `information.md` | What is not among the things to fix: findings listed apart, such as those in test code, checks that found nothing, your AI coding tool's files, and the text of each requirement, from compliance.md and security.md | You, when you want the rest |
| `stackvet.sarif` | The findings as SARIF, a standard format for findings (named findings.sarif before 14 October 2026) | Code editors and GitHub's code scanning, which show a finding beside its line |
| `report.json` | The report's data as JSON | Programs, among them sv review, sv compare, and sv dashboard |
| `seen.json` | What sv saw of the running app, with every key and sign-in in it cut short | You, to see what a finding rests on |
| `sbom.cdx.json` | The app's bill of materials, every package it uses with its version, as CycloneDX JSON | Tools that read a bill of materials |
| `report.pdf` | The whole report as one file to read, print, or send: compliance.md's order, with each finding in full. US Letter paper unless stackvet.toml's report-paper setting asks for A4; its fonts show Western European letters only, so report.html is the complete version | You, or whoever you hand it to |

## Two reports that look alike, and are not

**`security.md` is what to fix. `compliance.md` is the whole picture.**

On a small app the two open with the same lines: the app's name, when the report was made, and whether StackVet was
used while the app was built. After that they part.

- **`security.md`** is for whoever fixes the code. Each thing to fix is set out in full: the file and line, the code
  itself, how sure StackVet is, why it matters, and what to do. Then it lists what was not examined, so nobody takes
  a short list of findings for a clean bill of health. Give it to your AI coding tool when you ask it to fix what was
  found.
- **`compliance.md`** is for anyone who needs to see the app against the standards: every requirement that applies,
  chapter by chapter, with what is known of each, from *needs attention* to *not verified*. It also has what could go
  wrong with an app like yours, the questions only you can answer, and the tests worth writing. Open it before
  launch, or when someone asks how the app measures up.

Each opens with a line saying what it holds and who it is for.

## An example of each

*A real report, made by StackVet from one of its own example apps.*

The example is **Notes with users** (`examples/notes-with-users`), a small notes app with accounts and an admin page,
written for StackVet's own tests. Its report has two things to fix, one of them low severity, and requirements
in several states: *needs attention*, *checked*, *checked in part*, *not verified*, and *not assessed*.

- [`report.html`](reports/notes-with-users/report.html)
- [`compliance.md`](reports/notes-with-users/compliance.md)
- [`security.md`](reports/notes-with-users/security.md)
- [`low-findings.md`](reports/notes-with-users/low-findings.md)
- [`before-going-live.md`](reports/notes-with-users/before-going-live.md)
- [`fix-now.md`](reports/notes-with-users/fix-now.md)
- [`your-decisions.md`](reports/notes-with-users/your-decisions.md)
- [`not-examined.md`](reports/notes-with-users/not-examined.md)
- [`information.md`](reports/notes-with-users/information.md)
- [`stackvet.sarif`](reports/notes-with-users/stackvet.sarif)
- [`report.json`](reports/notes-with-users/report.json)
- [`seen.json`](reports/notes-with-users/seen.json)
- [`sbom.cdx.json`](reports/notes-with-users/sbom.cdx.json)
- [`report.pdf`](reports/notes-with-users/report.pdf)

- **What it leaves out, and says so:** it was made, as the first one of 14 October 2026 was, without starting the app
  (no `--run`) and without the outside security tools (`--no-tools`). So `seen.json` is nearly empty, nothing was
  asked of the running app, and the report's "What was not examined" says both. A report made with `--run` has more
  in each file; this one shows what each file is, not everything StackVet can find.
- **How it was made,** so it can be made again: from the repository's top folder, with `sv` built from the commit
  the report names on its second line,
  `sv report examples/notes-with-users --no-tools --out docs/website/reports/notes-with-users`. The one shown was made
  on 11 December 2026 by `sv` 0.4.0, as its own second line says (before it: 22 November by 0.3.0, backlog 0698; 21
  November by 0.2.0, backlog 0696; and 14 October by 0.1.0, with 8 of these 14 files). The home page's example lines
  are taken from it, and were read against it again on 25 December 2026 (backlog 0915). The health-tracking app built for a friend is never used as an example.

## Where the standards fit in building an app

**The standards StackVet checks against are not only for the end.**

Building software goes round a cycle of six phases: planning, analysis, design, implementation, testing and
integration, and maintenance, and then back to planning for the next change.

![The software development lifecycle: six phases in a ring, Planning, Analysis, Design, Implementation, Testing &
Integration, and Maintenance, which leads back to Planning.](diagrams/sdlc-cycle.svg)

Each of the three standards in a StackVet report is chiefly for some of those phases, and reaches into others for
part of its work. Secure by Design is decided before any code is written; ASVS is the list of requirements to build
to and check against; AISVS is for apps that use AI, and its Appendix C for apps built with it.

![Where Secure by Design, ASVS, and AISVS touch the lifecycle: each standard against the six phases, each cell
marked Main or In part, with the sections it rests on.](diagrams/frameworks-by-sdlc-phase.svg)

*The owner drew both on 13 October 2026 (`diagrams/source/make_diagrams.py`). Each cell of the second was checked
against the standards' own text as StackVet carries it (`data/frameworks`) on 15 October 2026, and six cells' words
were corrected to say no more than the sections they cite; no cell's tag changed (backlog 0514).*
