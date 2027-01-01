#!/usr/bin/env python3
"""Builds stackvet.dev from the repository: the home page, How StackVet works, the reports page, StackVet checks
itself, and the credits, around the framework pages (backlog 0376, ADR-132).

    python3 tools/website.py                 # writes exports/site/ (git ignores exports/)
    python3 tools/website.py --out DIR       # writes DIR instead
    python3 tools/website.py --self-test     # checks the small pieces against samples, and stops

Building it publishes nothing: where the site is hosted, and when it goes live, are the owner's to decide.

Every word is read from where it is kept, never copied here, so the site cannot say more than the repository does:

- the home page and the credits from `docs/website/home-page.md`, the reports page from
  `docs/website/reports-page.md`. In the home page, a section's last list, written after its words, is the notes on
  them (what each line rests on), and is left out; a section that holds only a line in italics is a placeholder, and
  is left out too. Buttons are the "Button:" lines, each linked from BUTTONS below; one not made yet is shown as
  coming, and a button this script does not know stops the build;
- the coverage numbers in the home page's "What it checks" from `docs/COVERAGE.md`'s level tables, and the AI tools
  the setup prompts were tried in from `docs/prompts/setup.md`'s "Tried so far". The home page holds the numbers of the
  day it was written; the site puts the file's in their place, and stops if the words they sit in have changed;
- How StackVet works from `docs/website/how-it-works-page.md`, which links to the technical accounts and no longer
  shows the paper's description of 4 October 2026 after it (backlog 0915, part 2);
- How a build goes, the click-through of one real build, from `docs/website/build-walkthrough-page.md` and its
  screenshots in `docs/website/walkthrough/`: one step to a section, each with a link to the next, so it needs no
  script;
- ConfigVet, StackVet's companion for deployment configuration, labeled preview, from
  `docs/website/configvet-page.md` (backlog 0695, ADR-157);
- AgentVet, StackVet's companion that vets the AI coding tool, labeled preview, from
  `docs/website/agentvet-page.md` (backlog 0725, ADR-159);
- StackVet checks itself from `docs/website/self-assessment/`, StackVet's own report on its own repository;
- the framework pages from `tools/framework_pages.py`, into `standards/`.

The report files the pages link to are copied beside them, and each Markdown one is also shown as a page, by
`tools/docs_page.py`'s Markdown reader, since a browser shows Markdown as plain text. The pages are self-contained: no
script, style sheet, font, or image is fetched from anywhere, and the type falls back to the system's when Atkinson
Hyperlegible is not installed. It writes only into a folder it marks as its own, inside the repository only under
`exports/`, and never through a link.

It also writes `.assetsignore`, the folders' own markers that Cloudflare is not to upload, and `_headers`, the response headers Cloudflare sends with every page (the owner chose Cloudflare on 22
October 2026, ADR-132): a content security policy that lets a page run only the scripts this build wrote into it, by
their hashes, and load nothing from anywhere else, with the headers that stop other sites framing a page, guessing a
file's type, or being told where a reader came from.
"""

import argparse
import base64
import datetime
import hashlib
import html
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
import framework_pages  # noqa: E402  (tools/framework_pages.py)
from _shared import write_text  # noqa: E402  (tools/_shared.py)
from docs_page import render  # noqa: E402  (tools/docs_page.py, its Markdown reader)

MARK = ".stackvet-site"
DEFAULT_OUT = ROOT / "exports" / "site"
GITHUB = "https://github.com/abbyshade111/StackVet"
WEBSITE = ROOT / "docs" / "website"
SELF = WEBSITE / "self-assessment"

# The menu at the top of every page, in order: (file, the name in the list). Five entries and GitHub, so it stays on
# one line of a laptop's screen (backlog 0915, part 2: it had nine, and wrapped onto two).
PAGES = {
    "home": ("index.html", "Home"),
    "how": ("how-it-works.html", "How it works"),
    "standards": ("standards/index.html", "What it checks"),
    "reports": ("reports.html", "The report"),
    "project": ("check-a-project.html", "Check a project"),
    "companions": ("index.html#companion-tools", "Companion tools"),
}

# A page that has no entry of its own, and the entry that is lit while a reader is on it. The two companions' pages
# are reached from the home page's section on them, which the menu's entry opens. StackVet checks itself and the
# credits are reached from the foot of every page.
UNDER = {"configvet": "companions", "agentvet": "companions"}

# Where each button the home page names goes. None is a button for something not made yet: it is shown as coming.
BUTTONS = {
    "Get started": "#get-started",
    "See how a build goes": "how-a-build-goes.html",  # backlog 0373
    "Open the setup prompts": f"{GITHUB}/blob/main/docs/prompts/setup.md",
    "Read the guide": f"{GITHUB}/blob/main/docs/GETTING-STARTED.md",
}

# The home page's sections that are not shown on it: the look is how it is drawn, the credits are a page of their
# own, and the list of what is not yet true is for the owner.
NOT_ON_THE_HOME_PAGE = ("The look", "Credits", "Not yet true")

# The report's words for what is known of a requirement, and the color each is shown in (docs/brand/README.md).
STATUS_CLASS = {"needs attention": "found", "checked": "settle"}

NUMBER_WORDS = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"]

CSS = framework_pages.CSS + """
.hero { display: grid; grid-template-columns: 1.1fr 1fr; gap: 32px; align-items: start; margin: 24px 0 8px; }
.hero h1 { font-size: 40px; margin-top: 16px; }
.buttons { display: flex; flex-wrap: wrap; gap: 12px; margin: 20px 0; }
.button { display: inline-flex; align-items: center; min-height: 44px; padding: 8px 20px; border-radius: 22px;
  background: var(--accent); color: #FFFFFF; text-decoration: none; font-weight: 700; }
.button.secondary { background: var(--panel); color: var(--accent-text); border: 1px solid var(--line); }
.button.coming { background: var(--panel); color: var(--caption); border: 1px dashed var(--line); font-weight: 400; }
.chat { background: var(--panel); border: 1px solid var(--line); border-radius: 14px; padding: 16px; }
.chat .label { margin: 0 0 10px; color: var(--caption); font-size: 15px; }
.turn { margin: 10px 0; padding: 10px 14px; border-radius: 12px; max-width: 92%; }
.turn .who { display: block; font-size: 13px; color: var(--caption); font-family: "JetBrains Mono", ui-monospace,
  Menlo, Consolas, monospace; }
.turn.you { margin-left: auto; background: var(--page); }
.turn.tool { background: var(--panel); border: 1px solid var(--line); }
.turn.asks { background: var(--bubble); color: var(--accent-text); }
section.home { margin: 8px 0; }
section.home h2 { border-top: 0; }
section.band { background: var(--band); color: var(--band-text); margin: 40px -16px 0; padding: 8px 16px 24px;
  border-radius: 14px; }
section.band a { color: var(--attention); }
section.band .button { color: var(--text); background: var(--attention); }
ul.statuses { list-style: none; padding: 0; margin: 16px 0; }
ul.statuses li { display: grid; grid-template-columns: 150px 1fr; gap: 12px; padding: 10px 14px; margin: 6px 0;
  border-radius: 10px; background: var(--panel); color: var(--text); }
section.band ul.statuses li { background: #182A23; color: var(--band-text); }
.badge.plainstatus { color: inherit; }
.table { overflow-x: auto; }
.table table, .md table { border-collapse: collapse; width: 100%; background: var(--panel); margin: 12px 0; }
.table th, .table td { text-align: left; padding: 8px 10px; border-bottom: 1px solid var(--line); vertical-align: top; }
figure { margin: 20px 0; }
section.step { scroll-margin-top: 16px; padding-bottom: 8px; border-bottom: 1px solid var(--line); }
section.step h2 { border-top: 0; }
figure img { max-width: 100%; height: auto; background: var(--panel); border-radius: 10px; }
figcaption { color: var(--caption); font-size: 15px; }
.md { overflow-wrap: anywhere; }
.md pre, section pre { background: var(--panel); border: 1px solid var(--line); border-radius: 8px; padding: 12px; overflow-x: auto; }
.note { background: var(--bubble); border-radius: 10px; padding: 12px 16px; color: var(--text); }
@media (max-width: 760px) { .hero { grid-template-columns: 1fr; } .hero h1 { font-size: 30px; }
  ul.statuses li { grid-template-columns: 1fr; gap: 4px; } }
"""


def e(text):
    return html.escape(str(text), quote=True)


def die(message):
    sys.exit(f"tools/website.py: {message}")


def md(text, here="index.md"):
    """Markdown to HTML, by docs_page.py's reader."""
    return render(text, here)[0]


# ---------------------------------------------------------------- reading what the site says
def sections(text):
    """(title, body) for each `## ` section, in order."""
    parts = re.split(r"^## (.+)$", text, flags=re.M)
    return [(parts[i].strip(), parts[i + 1]) for i in range(1, len(parts), 2)]


def blocks(text):
    return [b.strip("\n") for b in re.split(r"\n\s*\n", text) if b.strip()]


def without_notes(bl):
    """A home page section's blocks without its notes: the list after its words."""
    bl = list(bl)
    while bl and bl[-1].lstrip().startswith("- "):
        bl.pop()
    return bl


def is_placeholder(bl):
    return all(re.fullmatch(r"\*[^*].*[^*]\*", " ".join(b.split()), re.S) for b in bl)


def levels(coverage, heading):
    """A level table of docs/COVERAGE.md: {"L1": (requirements, can settle, can be credited), ...}."""
    found = re.search(rf"^## {re.escape(heading)}\n(.*?)(?=^## |\Z)", coverage, re.M | re.S)
    if not found:
        die(f"docs/COVERAGE.md has no section {heading!r}")
    rows = {m[1]: (int(m[2]), int(m[3]), int(m[4]))
            for m in re.finditer(r"^\| (L[123]) \| (\d+) \| (\d+) \| (\d+) \|", found[1], re.M)}
    if sorted(rows) != ["L1", "L2", "L3"]:
        die(f"docs/COVERAGE.md's {heading!r} does not have the rows L1, L2, and L3")
    return rows


def counts(coverage):
    """What the home page's table and the sentences under it say, from docs/COVERAGE.md."""
    asvs, aisvs = levels(coverage, "ASVS 5.0 by level"), levels(coverage, "AISVS 1.0 by level")
    codeql = re.search(r"Of those, (\d+) only CodeQL reaches", coverage)
    if not codeql:
        die("docs/COVERAGE.md no longer says how many requirements only CodeQL reaches")

    def rows(table, keys):
        return tuple(sum(table[k][i] for k in keys) for i in range(3))

    return {
        "ASVS 5.0, levels 1 and 2": rows(asvs, ["L1", "L2"]),
        "ASVS 5.0, level 3": rows(asvs, ["L3"]),
        "AISVS 1.0, levels 1 and 2": rows(aisvs, ["L1", "L2"]),
        "AISVS 1.0, level 3": rows(aisvs, ["L3"]),
        "asvs more": sum(r[1] - r[2] for r in asvs.values()),
        "aisvs more": sum(r[1] - r[2] for r in aisvs.values()),
        "codeql": int(codeql[1]),
    }


def word(n, capital=False):
    w = NUMBER_WORDS[n] if n < len(NUMBER_WORDS) else str(n)
    return w[0].upper() + w[1:] if capital else w


def once(pattern, repl, text, what, where="docs/website/home-page.md", source="docs/COVERAGE.md"):
    new, n = re.subn(pattern, repl, text, flags=re.M)
    if n != 1:
        die(f"{where}: {what} is no longer written as this script expects ({n} found), so its "
            f"number from {source} has nowhere to go. Bring the two back in line.")
    return new


def configvet_counts(rules_rs, served_rs, joins_rs, cv_adapters, defaults):
    """What the ConfigVet page counts (backlog 0699): the rules `cv check` reports, by their ids, for apps and
    containers in crates/cv-rules/src/rules.rs, for web servers and hosting platforms in proxies.rs and platforms.rs
    (`served_rs`, a list of files' text), and those that read two layers together in joins.rs (backlog 0915, part 2:
    only the first was read, so the page's other two numbers were written by hand); the outside tools' rules mapped
    in data/cv-adapters.json; and the defaults in data/config-defaults.json."""
    def ids(text):
        return len(re.findall(r'^\s*id: "cv\.[a-z0-9-]+"', text, re.M))

    return {
        "rules": ids(rules_rs),
        "served": sum(ids(text) for text in served_rs),
        "joins": ids(joins_rs),
        "mapped": sum(len(a.get("rules", {})) for a in cv_adapters["adapters"]),
        "defaults": len(defaults["defaults"]),
    }


def with_configvet_counts(text, c):
    """The ConfigVet page with the counts read from their sources in place of those written there."""
    where = "docs/website/configvet-page.md"
    text = once(r"has \w+ rules of its own", f"has {word(c['rules'])} rules of its own", text,
                "the count of its own rules", where, "crates/cv-rules/src/rules.rs")
    text = once(r"^\w+ more are for web servers and hosting platforms",
                f"{word(c['served'], True)} more are for web servers and hosting platforms", text,
                "the count of its rules for web servers and hosting platforms", where,
                "crates/cv-rules/src/proxies.rs and platforms.rs")
    text = once(r"^\*\*\w+ rules read two layers together,\*\*",
                f"**{word(c['joins'], True)} rules read two layers together,**", text,
                "the count of its rules that read two layers together", where, "crates/cv-rules/src/joins.rs")
    text = once(r"The table holds \w+ defaults today", f"The table holds {word(c['defaults'])} defaults today", text,
                "the count of defaults", where, "data/config-defaults.json")
    return once(r"Of the \d+ mapped so far", f"Of the {c['mapped']} mapped so far", text,
                "the count of mapped tool rules", where, "data/cv-adapters.json")


MOST_DAYS_OLD = 30


def oldest_fresh(ours):
    """The oldest release, by its first two numbers, whose report is not stale for a workspace at `ours`: `ours` itself
    when it is a release's number, and the release before it when it ends in -dev, which marks a build made between two
    (ADR-198). The same rule is `oldest_fresh` in crates/sv-cli/tests/website_example_report.rs."""
    major, minor, patch = (int(x) for x in ours.removesuffix("-dev").split("."))
    if not ours.endswith("-dev") or patch:
        return major, minor
    return (major, minor - 1) if minor else (max(major - 1, 0), 0)


def stale(where, report, ours, today):
    """Why a report the site shows is stale, if it is (backlog 0702): made more than MOST_DAYS_OLD days before `today`,
    or by an `sv` older in its major or minor number than `ours`, read from its "Produced by" line. Only ever a
    warning: the site still builds, and the weekly run says so where a person will see it."""
    m = re.search(r"Produced by `sv` (\d+)\.(\d+)\.\d+(?:-dev(?:\+[0-9a-f]+)?)? \(commit [0-9a-f]+\) on "
                  r"(\d{4})-(\d{2})-(\d{2})", report)
    if not m:
        return [f"{where} has no \"Produced by\" line, so how old it is cannot be told"]
    said = []
    made_by = (int(m[1]), int(m[2]))
    if made_by < oldest_fresh(ours):
        said.append(f"{where} was made by sv {m[1]}.{m[2]}, older than this workspace's {ours}")
    age = (today - datetime.date(int(m[3]), int(m[4]), int(m[5]))).days
    if age > MOST_DAYS_OLD:
        said.append(f"{where} is {age} days old (made {m[3]}-{m[4]}-{m[5]}), more than {MOST_DAYS_OLD}")
    return said


def fence_exceptions(architecture):
    """How many exceptions docs/ARCHITECTURE.md's "The fence" tables (backlog 0700), and how many of them are off until
    asked for: its numbered rows, and those whose "What turns it on" says **off**."""
    found = re.search(r"^## The fence\b.*?(?=^## )", architecture, re.M | re.S)
    if not found:
        die("docs/ARCHITECTURE.md has no section \"The fence\"")
    rows = re.findall(r"^\| (\d+) \| ([^|]*)\|", found[0], re.M)
    if not rows or [int(r) for r, _ in rows] != list(range(1, len(rows) + 1)):
        die(f"docs/ARCHITECTURE.md's fence table's rows are not numbered 1 to n ({[r for r, _ in rows]})")
    off = sum("**off**" in turns_on for _, turns_on in rows)
    return {"all": len(rows), "off": off, "on": len(rows) - off}


ORDINALS = ["zeroth", "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"]


def with_exceptions(text, n):
    """The home page's paragraph on the exceptions, held to the fence table: how many there are, how many you turn on
    yourself, and, when one is on by default, which it is. The paragraph names each one after the number, so a number
    that changed alone would leave it wrong: the build stops instead, until a person writes the paragraph again."""
    found = re.search(r"There are (\w+) exceptions\. (\w+) you turn on yourself:.*?(?:The (\w+) is on unless|\Z)",
                      " ".join(text.split()))
    if not found:
        die("docs/website/home-page.md no longer says \"There are ... exceptions. ... you turn on yourself:\", so the "
            "number of network exceptions in docs/ARCHITECTURE.md, \"The fence\", cannot be checked against it")
    said = {"all": found[1].lower(), "off": found[2].lower(), "on": (found[3] or "").lower()}
    want = {"all": word(n["all"]), "off": word(n["off"]),
            "on": ORDINALS[n["all"]] if n["on"] == 1 and n["all"] < len(ORDINALS) else ""}
    if said != want:
        die(f"docs/website/home-page.md says there are {said['all']} exceptions, {said['off']} turned on by you"
            + (f", the {said['on']} on by default" if said["on"] else "")
            + f"; docs/ARCHITECTURE.md's fence table has {n['all']}, {n['off']} off until asked for and {n['on']} on. "
            "Write the paragraph again from the table.")
    return text


def missing_from_credits(credits, *adapter_files):
    """Each outside tool `sv` or `cv` runs that the credits' shown words leave out, and each CodeQL language
    (backlog 0703). A tool is named by its `name`; a name like "CodeQL (C and C++)" is the tool CodeQL, whose
    language, "C and C++", must be in the same line of the credits."""
    lines = [" ".join(b.split()) for b in credits]
    missing = []
    for adapters in adapter_files:
        for adapter in adapters["adapters"]:
            name = adapter["name"]
            tool, _, language = name.partition(" (")
            language = language.rstrip(")")
            holding = [line for line in lines if f"**{tool}**" in line]
            if not holding:
                missing.append(tool)
            elif language and not any(language in line for line in holding):
                missing.append(f"{tool}'s {language}")
    return sorted(set(missing))


def with_counts(text, c):
    """The home page's "What it checks", with docs/COVERAGE.md's numbers in place of those written there."""
    for label in ("ASVS 5.0, levels 1 and 2", "ASVS 5.0, level 3", "AISVS 1.0, levels 1 and 2", "AISVS 1.0, level 3"):
        req, _settle, credited = c[label]
        text = once(rf"^(\| {re.escape(label)} \|[^|]*\|) \d+ \| \d+ \|$", rf"\g<1> {req} | {credited} |", text,
                    f"the table's row {label!r}")
    text = once(r"a check for \d+ more of the ASVS requirements and \d+ more of the AISVS ones",
                f"a check for {c['asvs more']} more of the ASVS requirements and {c['aisvs more']} more of the AISVS "
                "ones", text, "the sentence on the requirements a check can only show missing")
    text = once(r"^\w+ of the ASVS ones counted above only CodeQL can check",
                f"{word(c['codeql'], True)} of the ASVS ones counted above only CodeQL can check", text,
                "the sentence on what only CodeQL can check")
    return once(r"those \w+ stay not\s+verified", f"those {word(c['codeql'])} stay not verified", text,
                "the sentence on what stays not verified without CodeQL")


def tried_in(setup):
    """The AI tools docs/prompts/setup.md says its prompts were tried in: "Cursor and VS Code with GitHub Copilot"."""
    m = re.search(r"\*\*Tried so far:\*\* in (.+?), on a ", " ".join(setup.split()))
    if not m:
        die("docs/prompts/setup.md no longer says where the prompts were tried (\"**Tried so far:** in ...\")")
    return re.sub(r"\band in\b", "and", m[1])


def with_tools_tried(text, tools):
    return re.sub(r"\*\[the tools they have really been tried in[^\]]*\]\*", tools, text)


# ---------------------------------------------------------------- the pieces of a page
def buttons(block):
    out = []
    # What is in brackets is a note on a button ("*not yet made*"), not a button.
    for label in re.findall(r"\*([^*]+)\*", re.sub(r"\([^)]*\)", "", block)):
        if label not in BUTTONS:
            die(f"the home page has a button this script does not know: {label!r}. Add it to BUTTONS.")
        href = BUTTONS[label]
        if href is None:
            out.append(f'<span class="button coming" aria-disabled="true">{e(label)}'
                       '<span class="small">&nbsp;(coming)</span></span>')
        else:
            out.append(f'<a class="button{" secondary" if out else ""}" href="{e(href)}">{e(label)}</a>')
    return f'<div class="buttons">{"".join(out)}</div>'


def conversation(block, label):
    turns = []
    for line in block.splitlines():
        line = re.sub(r"^\s*>\s?", "", line)
        m = re.match(r"\*\*(.+?):\*\*\s*(.*)$", line)
        if m:
            turns.append([m[1], m[2]])
        elif turns:
            turns[-1][1] += " " + line.strip()
    out = [f'<div class="chat" aria-label="{e(label)}"><p class="label">{e(label)}</p>']
    for who, said in turns:
        kind = "you" if who == "You" else "asks" if "asks" in who else "tool"
        out.append(f'<div class="turn {kind}"><span class="who">{e(who)}</span>{md(said)[3:-4]}</div>')
    out.append("</div>")
    return "".join(out)


def status_lines(block):
    """The report's example lines, a table with an empty header: each a status beside what it says."""
    items = []
    for row in block.splitlines()[2:]:
        status, said = [c.strip() for c in row.strip().strip("|").split("|", 1)]
        kind = STATUS_CLASS.get(status, "plainstatus")
        items.append(f'<li><span><span class="badge {kind}">{e(status)}</span></span><span>{md(said)[3:-4]}'
                     "</span></li>")
    return f'<ul class="statuses">{"".join(items)}</ul>'


def figure(block, prefix=""):
    m = re.fullmatch(r"!\[(.+?)\]\(([^)\s]+)\)", " ".join(block.split()), re.S)
    alt, src = m[1], m[2]
    return f'<figure><img src="{e(prefix + src)}" alt="{e(alt)}"></figure>'


def block_html(b, here="index.md", prefix=""):
    if re.match(r"Buttons?:", b):
        return buttons(b)
    if b.startswith("!["):
        return figure(b, prefix)
    if b.startswith("| |"):
        return status_lines(b)
    lines = b.splitlines()
    if len(lines) > 1 and re.fullmatch(r"\*\*[^*]+\*\*", lines[0].strip()):
        # A line in bold above its words is a small heading of its own.
        return f"<h3>{e(lines[0].strip()[2:-2])}</h3>" + md("\n".join(lines[1:]), here)
    return md(b, here)


def blocks_html(bl, here="index.md", prefix=""):
    """A run of blocks. A line in italics ending in a colon, above a conversation quoted line by line, is its
    label."""
    out, i = [], 0
    while i < len(bl):
        b = bl[i]
        if i + 1 < len(bl) and bl[i + 1].lstrip().startswith("> **") and b.rstrip().endswith(":*"):
            out.append(conversation(bl[i + 1], " ".join(b.split()).strip("*").rstrip(":")))
            i += 2
            continue
        out.append(block_html(b, here, prefix))
        i += 1
    return "".join(out)


def heading_of(bl):
    """A section's first block, its headline in bold, and the rest."""
    if bl and re.fullmatch(r"\*\*[^*]+\*\*", bl[0].strip()):
        return bl[0].strip()[2:-2], bl[1:]
    return None, bl


def section_id(title):
    return re.sub(r"[^a-z0-9]+", "-", re.sub(r"^\d+\.\s*", "", title).lower()).strip("-")


# ---------------------------------------------------------------- pages
def menu(here, up=""):
    """The menu's links, the same on every page, with the entry for the page `here` lit."""
    lit = UNDER.get(here, here)
    return "".join(f'<a href="{up}{f}"{" class=here" if k == lit else ""}>{e(name)}</a>'
                   for k, (f, name) in PAGES.items() if k != "home") + f'<a href="{GITHUB}">GitHub</a>'


def shell(title, here, body, commit, depth=0, credit=""):
    up = "../" * depth
    return (f"<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n"
            f"<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{e(title)}</title>\n"
            f"<link rel=\"icon\" href=\"{up}favicon.svg\" type=\"image/svg+xml\">\n<style>{CSS}</style>\n</head>\n<body>\n<header class=\"top\"><div class=\"wrap\">"
            f"<a class=\"wordmark\" href=\"{up}index.html\">StackVet</a><nav>{menu(here, up)}</nav></div></header>\n"
            f"<main class=\"wrap\">\n{body}\n</main>\n<footer><div class=\"wrap\">"
            f"<p>StackVet is free and open source, under the MIT license, on <a href=\"{GITHUB}\">GitHub</a>. "
            f"<a href=\"{up}checks-itself.html\">StackVet checks itself</a>: its report on its own code. "
            f"<a href=\"{up}credits.html\">Credits</a>: the standards and tools it builds on. {credit}</p>"
            f"<p>Built from the repository at commit <span class=mono>{e(commit)}</span> by "
            "<span class=mono>tools/website.py</span>.</p></div></footer>\n</body>\n</html>\n")


def home_page(home_md, coverage, setup, commit, exceptions):
    text = with_exceptions(with_tools_tried(with_counts(home_md, counts(coverage)), tried_in(setup)), exceptions)
    out = []
    for title, body in sections(text):
        if title.startswith(NOT_ON_THE_HOME_PAGE):
            continue
        bl = without_notes(blocks(body))
        if not bl or is_placeholder(bl):
            continue
        headline, rest = heading_of(bl)
        ident = section_id(title)
        if ident == "the-opening":
            at = next((i for i, b in enumerate(rest) if b.lstrip().startswith(">")), None)
            if at is None or at == 0:
                die("the home page's opening has no conversation in it")
            words = blocks_html(rest[:at - 1])
            chat = blocks_html(rest[at - 1:at + 1])
            if 'class="chat"' not in chat:
                die("the home page's conversation has no label above it, in italics, ending in a colon")
            after = blocks_html(rest[at + 1:])
            out.append(f'<section class="hero" id="{ident}"><div><h1>{e(headline)}</h1>{words}</div>'
                       f"<div>{chat}</div></section>{after}")
            continue
        inner = blocks_html(rest)
        extra = {
            "the-report": '<div class="buttons"><a class="button" href="reports.html">What each file of a report is '
                          "for, with a real one</a></div>",
            "what-it-checks": '<figure><img src="coverage-by-level.svg" alt="ASVS 5.0 by level: what a check can '
                              'reach"></figure><div class="buttons"><a class="button" href="standards/index.html">'
                              "Every requirement, and what StackVet does about it</a></div>",
            "what-it-does-with-your-code": '<div class="buttons"><a class="button secondary" href="how-it-works.html">'
                                           "How StackVet works, in detail</a></div>",
        }.get(ident, "")
        band = " band" if ident == "the-report" else ""
        out.append(f'<section class="home{band}" id="{ident}"><h2>{e(headline or title)}</h2>{inner}{extra}</section>')
    return shell("StackVet: vibe-code your app with security in mind", "home", "\n".join(out), commit,
                 credit=not_endorsed(home_md))


def credits_section(home_md):
    for title, body in sections(home_md):
        if title.startswith("Credits"):
            return without_notes(blocks(body))
    die("docs/website/home-page.md has no Credits section")


def not_endorsed(home_md):
    return next((e(" ".join(b.split())) for b in credits_section(home_md) if b.startswith("StackVet is not made by")),
                "")


def credits_page(home_md, commit):
    headline, rest = heading_of(credits_section(home_md))
    body = f"<h1>{e(headline)}</h1>" + blocks_html(rest)
    return shell("Credits — StackVet", "credits", f'<div class="md">{body}</div>', commit)


def reports_page(reports_md, commit):
    out = []
    for title, body in sections(reports_md):
        if title.startswith("Not yet"):
            continue
        headline, rest = heading_of(blocks(body))
        level = "h1" if not out else "h2"
        out.append(f'<section id="{section_id(title)}"><{level}>{e(headline or title)}</{level}>'
                   + blocks_html(rest, "reports.md") + "</section>")
    return shell("The report — StackVet", "reports", f'<div class="md">{"".join(out)}</div>', commit)


def how_page(page_md, commit):
    out = []
    for title, body in sections(page_md):
        headline, rest = heading_of(without_notes(blocks(body)))
        level = "h1" if not out else "h2"
        out.append(f'<section id="{section_id(title)}"><{level}>{e(headline or title)}</{level}>'
                   + blocks_html(rest, "how.md") + "</section>")
    return shell("How StackVet works — StackVet", "how", "".join(out), commit)


def project_page(page_md, commit):
    """Checking somebody else's project (backlog 0671): each section's headline, then its words, without its notes."""
    out = []
    for title, body in sections(page_md):
        headline, rest = heading_of(without_notes(blocks(body)))
        level = "h1" if not out else "h2"
        out.append(f'<section id="{section_id(title)}"><{level}>{e(headline or title)}</{level}>'
                   + blocks_html(rest, "project.md") + "</section>")
    return shell("Check a project before you use it — StackVet", "project", "".join(out), commit)


def configvet_page(page_md, commit, counted):
    """ConfigVet, for ops and DevSecOps engineers, labeled preview (backlog 0695): each section's headline, then its
    words, without its notes, in the Markdown style, so its table of outcomes is drawn as the reports page's are. Its
    counts are read from their sources (backlog 0699)."""
    out = []
    for title, body in sections(with_configvet_counts(page_md, counted)):
        headline, rest = heading_of(without_notes(blocks(body)))
        level = "h1" if not out else "h2"
        out.append(f'<section id="{section_id(title)}"><{level}>{e(headline or title)}</{level}>'
                   + blocks_html(rest, "configvet.md") + "</section>")
    return shell("ConfigVet (preview): a review of how an app is deployed — StackVet", "configvet",
                 f'<div class="md">{"".join(out)}</div>', commit)


def agentvet_page(page_md, commit):
    """AgentVet, labeled preview (backlog 0725): each section's headline, then its words, without its notes, in the
    Markdown style, as ConfigVet's page is, so its table of records is drawn as a table."""
    out = []
    for title, body in sections(page_md):
        headline, rest = heading_of(without_notes(blocks(body)))
        level = "h1" if not out else "h2"
        out.append(f'<section id="{section_id(title)}"><{level}>{e(headline or title)}</{level}>'
                   + blocks_html(rest, "agentvet.md") + "</section>")
    return shell("AgentVet (preview): what the record shows your AI coding tool did — StackVet", "agentvet",
                 f'<div class="md">{"".join(out)}</div>', commit)


def build_page(page_md, commit):
    """One step to a section: its heading, its caption, its screen, and a link on to the next."""
    steps = []
    for title, body in sections(page_md):
        headline, rest = heading_of(without_notes(blocks(body)))
        steps.append((section_id(title), headline or title, rest))
    if len(steps) < 2:
        die("docs/website/build-walkthrough-page.md has no steps")
    out = []
    for n, (ident, headline, rest) in enumerate(steps):
        level = "h1" if n == 0 else "h2"
        number = "" if n == 0 else f'<p class="small">Step {n} of {len(steps) - 1}</p>'
        if n + 1 < len(steps):
            on = f'<a class="button" href="#{steps[n + 1][0]}">{"Start" if n == 0 else "Next"}: {e(steps[n + 1][1])}</a>'
        else:
            on = '<a class="button secondary" href="index.html">Back to the home page</a>'
        out.append(f'<section class="step" id="{ident}">{number}<{level}>{e(headline)}</{level}>'
                   f'{blocks_html(rest, "build.md")}<div class="buttons">{on}</div></section>')
    return shell("How a build goes — StackVet", "", "".join(out), commit)


# The files of StackVet's report on itself the site publishes: the bill of materials alone. The finding-by-finding
# files are read for the page's counts and kept in the repository, not published (the owner's choice of 23 October
# 2026, backlog 0633).
SELF_PUBLISHED = ("sbom.cdx.json",)


def self_files():
    names = sorted(p.name for p in SELF.iterdir() if p.is_file() and p.name in SELF_PUBLISHED)
    if not (SELF / "summary.md").is_file():
        die("docs/website/self-assessment/ has no summary.md")
    return names


def counted(n, what):
    """`n` of `what`, with its verb: "1 thing to fix was", "2 things to fix were"."""
    head, _, rest = what.partition(" ")
    return f"{n} {head} {rest} was".replace("  ", " ") if int(n) == 1 else f"{n} {head}s {rest} were".replace("  ", " ")


def itself_page(commit):
    summary = (SELF / "summary.md").read_text(encoding="utf-8")
    produced = re.search(r"^Produced by .*$", summary, re.M)
    known = re.search(r"^Of the requirements that apply to this app:\n\n((?:- .*\n)+)", summary, re.M)
    held = re.search(r"^Held to ASVS level \d\..*$", summary, re.M)
    to_fix = re.search(r"^Things to fix: (\d+)$", summary, re.M)
    not_examined = re.search(r"^Things not examined: (\d+)$", summary, re.M)
    if not (produced and known and held and to_fix and not_examined):
        die("docs/website/self-assessment/summary.md no longer reads as this script expects")
    # The README's paragraphs for the site: what it shows, and how the report was made. The rest is for the repository's
    # readers (where the report's other files went, and the paper's own report, which the site does not link).
    paragraphs = (SELF / "README.md").read_text(encoding="utf-8").split("\n\n")
    readme = "\n\n".join(p for p in paragraphs
                         if p.startswith(("**What stackvet.dev shows of it.**", "**How it was made,**")))
    if readme.count("**") < 4:
        die("docs/website/self-assessment/README.md no longer has the paragraphs the page shows")
    files = "".join(f'<li><a href="self-assessment/{e(n)}">{e(n)}</a>, the bill of materials</li>'
                    for n in self_files())
    # With nothing to fix, a count of requirements where something found a problem reads as a contradiction until the
    # README's paragraph explains it, so say why beside it (backlog 0696).
    found_note = ('<p class="small">The problems counted here were found in test code, in the example apps, and in '
                  "matches only worth a look; none of them is a thing to fix.</p>") if int(to_fix[1]) == 0 else ""
    body = ("<h1>StackVet checks itself</h1>"
            '<p class="lede">StackVet\'s own report on its own code, held to the highest level there is, ASVS and '
            "AISVS level 3. A summary of it.</p>"
            f'<div class="panel"><p>{md(produced[0])[3:-4]}</p><p>Of the requirements that apply:</p>'
            f'{md(known[1])}{found_note}<p class="small">{md(held[0])[3:-4]}</p>'
            f'<p>{e(counted(to_fix[1], "thing to fix"))} found, and '
            f'{e(counted(not_examined[1], "thing"))} not examined.</p></div>'
            f'<h2>Published here</h2><ul>{files}</ul>'
            f'<div class="md">{md(readme, "self.md")}</div>'
            f'<h2>The code it checked</h2><p>The code is on <a href="{GITHUB}">GitHub</a>.</p>')
    return shell("StackVet checks itself — StackVet", "itself", body, commit)


def markdown_page(src, title, commit, depth):
    """A report file written in Markdown, shown as a page, with a link to the file itself."""
    body = (f'<p class="small"><a href="{e(src.name)}">{e(src.name)}</a>, as a page.</p>'
            f'<div class="md">{md(src.read_text(encoding="utf-8"), src.name)}</div>')
    return shell(f"{src.name}: {title} — StackVet", "", body, commit, depth)


# ---------------------------------------------------------------- writing
def safe_out(out):
    out = Path(out).expanduser()
    if out.is_symlink():
        die(f"{out} is a link; nothing is written through it.")
    old = out / framework_pages.MARK
    if out.exists() and not (out / MARK).is_file() and not old.is_file() and any(out.iterdir()):
        die(f"{out} is already there and was not made by this tool, so it is left as it is. Choose --out.")
    resolved = out.resolve()
    if resolved.is_relative_to(ROOT) and not resolved.is_relative_to(ROOT / "exports"):
        die(f"{out} is inside the repository outside exports/; the site is never committed. Choose --out.")
    if old.is_file():
        # The framework pages alone, as tools/framework_pages.py wrote them here before the site had a home page:
        # its own files make way for the site's, which holds them in standards/.
        for f in [framework_pages.MARK, "index.html"] + [p[0] for p in framework_pages.PAGES.values()]:
            (out / f).unlink(missing_ok=True)
    return out


def inline_scripts(page):
    """The text of each script in a page, however its tags are written (`<SCRIPT>`, `</script >`), so none is left
    out of the policy."""
    return re.findall(r"<script\b[^>]*>(.*?)</script\b[^>]*>", page, re.S | re.I)


# What Cloudflare serves a file with unless told otherwise: cached, but checked again on every visit, so a deploy shows
# at once. Pages add `no-transform` to it (backlog 0740).
CACHE = "public, max-age=0, must-revalidate"


def headers(out):
    """`_headers` for Cloudflare: every inline script the build wrote is allowed by its hash, and nothing else runs.
    Inline styles are allowed, since the pages and the example report set them in `style` attributes too.

    `Cache-Control` keeps what Cloudflare served the site with until now (`public, max-age=0, must-revalidate`, so a
    deploy shows at once) and adds `no-transform` (backlog 0740): without it, Cloudflare added a bot-detection script
    of its own to every page, which the policy above blocks, so it did nothing but fail in each visitor's browser, and
    the pages served were not the pages built. Its documentation says the script is not added to a response that
    carries `no-transform`. But `no-transform` also stopped Cloudflare compressing (measured after the deploy of 22
    November 2026), and the script goes only into pages, so every other kind of file the build wrote gets a rule of its
    own that drops `no-transform` again: `! Cache-Control` first, since a header set twice is joined, not replaced
    (Cloudflare's documentation for `_headers`). A rule is written for each kind found, so a new one is never missed."""
    scripts = set()
    for page in sorted(out.rglob("*.html")):
        scripts.update(inline_scripts(page.read_text(encoding="utf-8")))
    hashes = " ".join(sorted("'sha256-" + base64.b64encode(hashlib.sha256(s.encode("utf-8")).digest()).decode()
                             + "'" for s in scripts)) or "'none'"
    policy = (f"default-src 'none'; script-src {hashes}; style-src 'unsafe-inline'; img-src 'self'; "
              "base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
    others = sorted({f.suffix for f in out.rglob("*.*")
                     if f.is_file() and not f.name.startswith(".") and f.suffix not in (".html", "")})
    compressed = "".join(f"\n/*{suffix}\n  ! Cache-Control\n  Cache-Control: {CACHE}\n" for suffix in others)
    return ("/*\n"
            f"  Content-Security-Policy: {policy}\n"
            "  X-Content-Type-Options: nosniff\n"
            "  Referrer-Policy: no-referrer\n"
            "  Permissions-Policy: camera=(), microphone=(), geolocation=()\n"
            "  Cross-Origin-Opener-Policy: same-origin\n"
            "  Strict-Transport-Security: max-age=63072000; includeSubDomains; preload\n"
            f"  Cache-Control: {CACHE}, no-transform\n" + compressed)


def copy(src, dst):
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(src, dst)


def build(out):
    out = safe_out(out)
    commit = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "--short", "HEAD"], capture_output=True,
                            text=True, encoding="utf-8").stdout.strip() or "unknown"
    read = lambda rel: (ROOT / rel).read_text(encoding="utf-8")  # noqa: E731
    home_md = read("docs/website/home-page.md")
    left_out = missing_from_credits(credits_section(home_md), json.loads(read("data/adapters.json")),
                                    json.loads(read("data/cv-adapters.json")))
    if left_out:
        die("the credits in docs/website/home-page.md do not name " + ", ".join(left_out) + ", which sv or cv runs "
            "(data/adapters.json, data/cv-adapters.json). Add each, with its license read from its source.")
    counted = configvet_counts(read("crates/cv-rules/src/rules.rs"),
                               [read("crates/cv-rules/src/proxies.rs"), read("crates/cv-rules/src/platforms.rs")],
                               read("crates/cv-rules/src/joins.rs"), json.loads(read("data/cv-adapters.json")),
                               json.loads(read("data/config-defaults.json")))
    pages = {
        "index.html": home_page(home_md, read("docs/COVERAGE.md"), read("docs/prompts/setup.md"), commit,
                                fence_exceptions(read("docs/ARCHITECTURE.md"))),
        "credits.html": credits_page(home_md, commit),
        "reports.html": reports_page(read("docs/website/reports-page.md"), commit),
        "how-a-build-goes.html": build_page(read("docs/website/build-walkthrough-page.md"), commit),
        "how-it-works.html": how_page(read("docs/website/how-it-works-page.md"),
                                      commit),
        "checks-itself.html": itself_page(commit),
        "check-a-project.html": project_page(read("docs/website/check-a-project-page.md"), commit),
        "configvet.html": configvet_page(read("docs/website/configvet-page.md"), commit, counted),
        "agentvet.html": agentvet_page(read("docs/website/agentvet-page.md"), commit),
    }
    out.mkdir(parents=True, exist_ok=True)
    write_text(out / MARK, "Made by tools/website.py. Run it again to bring the site up to date.\n")
    for name, text in pages.items():
        write_text(out / name, text)
    copy(ROOT / "docs/coverage-by-level.svg", out / "coverage-by-level.svg")
    for shot in sorted((WEBSITE / "walkthrough").glob("*.png")):
        copy(shot, out / "walkthrough" / shot.name)
    for svg in sorted((WEBSITE / "diagrams").glob("*.svg")):
        copy(svg, out / "diagrams" / svg.name)
    copy(ROOT / "docs/brand/favicon.svg", out / "favicon.svg")
    reports = WEBSITE / "reports"
    for src in sorted(p for p in reports.rglob("*") if p.is_file()):
        rel = src.relative_to(reports)
        copy(src, out / "reports" / rel)
        if src.suffix == ".md":
            write_text(out / "reports" / rel.with_suffix(".html"),
                       markdown_page(src, "an example report", commit, len(rel.parts)))
    for name in self_files():
        copy(SELF / name, out / "self-assessment" / name)
    framework_pages.build(out / "standards", home="../index.html", menu=menu("standards", "../"))
    write_text(out / "_headers", headers(out))
    # What Cloudflare is not to upload when the site is deployed (deploy/stackvet.dev/wrangler.jsonc): the markers
    # that say these folders are this tool's own, which are for this repository, not for a reader.
    write_text(out / ".assetsignore", f"{MARK}\nstandards/{framework_pages.MARK}\n")
    print(f"wrote {out}: " + ", ".join(pages) + ", the report files, and standards/")
    ours = re.search(r'^version = "([^"]+)"', read("Cargo.toml"), re.M)[1]
    today = datetime.datetime.now(datetime.timezone.utc).date()
    for where, report in (("the example report (docs/website/reports/notes-with-users)",
                           read("docs/website/reports/notes-with-users/security.md")),
                          ("the self-assessment (docs/website/self-assessment)",
                           read("docs/website/self-assessment/summary.md"))):
        for why in stale(where, report, ours, today):
            print(f"tools/website.py: warning: {why}. Make it again; the page's notes say how.", file=sys.stderr)


def self_test():
    assert sections("intro\n## A\n\none\n## B\ntwo\n") == [("A", "\n\none\n"), ("B", "\ntwo\n")]
    assert without_notes(["**Head**", "Words.", "- a note\n  that runs on", "- another"]) == ["**Head**", "Words."]
    assert without_notes(["Words.", "- **Windows:** a list in the words", "Button: *Read the guide*."]) == [
        "Words.", "- **Windows:** a list in the words", "Button: *Read the guide*."], "a list before words stays"
    assert is_placeholder(["*Left blank until the paper is\nfinished.*"]) and not is_placeholder(["*Lead:* words"])
    assert section_id("7. Get started") == "get-started" and section_id("2. Who it's for") == "who-it-s-for"
    sample = ("| ASVS 5.0, levels 1 and 2 | Web | 253 | 112 |\n| ASVS 5.0, level 3 | The same | 92 | 10 |\n"
              "| AISVS 1.0, levels 1 and 2 | AI | 146 | 26 |\n| AISVS 1.0, level 3 | The same | 45 | 1 |\n\n"
              "a check for 40 more of the ASVS requirements and 18 more of the AISVS ones\n\n"
              "Five of the ASVS ones counted above only CodeQL can check, and without it, those five stay not\n"
              "verified.")
    c = {"ASVS 5.0, levels 1 and 2": (253, 171, 122), "ASVS 5.0, level 3": (92, 22, 10),
         "AISVS 1.0, levels 1 and 2": (146, 44, 26), "AISVS 1.0, level 3": (45, 2, 1),
         "asvs more": 61, "aisvs more": 19, "codeql": 4}
    got = with_counts(sample, c)
    assert "| 253 | 122 |" in got and "61 more of the ASVS" in got and "19 more of the AISVS" in got
    assert got.count("Four of the ASVS") == 1 and "those four stay not verified" in got
    try:
        with_counts(sample.replace("40 more", "forty more"), c)
        raise AssertionError("changed words must stop the build")
    except SystemExit:
        pass
    assert tried_in("**Tried so far:** in Cursor and in VS Code with GitHub Copilot, on a Mac, on 14") == \
        "Cursor and VS Code with GitHub Copilot"
    assert 'href="#get-started"' in buttons("Buttons: *Get started*, *See how a build goes* (not yet made).")
    BUTTONS["A page not made yet"] = None
    assert "coming" in buttons("Button: *A page not made yet*."), "a button for what is not made is shown as coming"
    del BUTTONS["A page not made yet"]
    chat = conversation("> **You:** I want\n> an app.\n> **Your AI tool asks:** Who sees it?", "An example")
    assert 'class="turn you"' in chat and "I want an app." in chat and 'class="turn asks"' in chat
    assert 'class="badge found"' in status_lines("| | |\n|---|---|\n| needs attention | Too quick. |")
    assert "<h3>New?</h3><p>Start here.</p>" == block_html("**New?**\nStart here.")
    assert counted("1", "thing to fix") == "1 thing to fix was" and counted("151", "thing to fix") == "151 things to fix were"
    assert counted("1", "thing") == "1 thing was" and counted("29", "thing") == "29 things were"
    assert inline_scripts("<script>a()</script><SCRIPT type=module>b()</SCRIPT ><p>") == ["a()", "b()"]
    # The menu is the same links on every page, with one lit, and a page with no entry lights the one it is under.
    assert menu("how").count("<a ") == len(PAGES) and menu("how").count("class=here") == 1
    assert 'href="index.html#companion-tools" class=here' in menu("agentvet") and "class=here" not in menu("credits")
    assert 'href="../reports.html"' in menu("standards", "../") and all(k in PAGES for k in UNDER.values())
    # The ConfigVet page's counts come from their sources, and changed words stop the build (backlog 0699).
    rules_rs = '    id: "cv.a",\n    id: "cv.b-c",\n// id: "cv.not-at-line-start" is a comment\n'
    cv = {"adapters": [{"name": "T", "rules": {"x": 1, "y": 2}}, {"name": "U", "rules": {"z": 3}}]}
    cc = configvet_counts(rules_rs, ['    id: "cv.d",\n', rules_rs], '    id: "cv.e",\n', cv,
                          {"defaults": [1, 2, 3, 4, 5, 6, 7]})
    assert cc == {"rules": 2, "served": 3, "joins": 1, "mapped": 3, "defaults": 7}, cc
    page = ("has four rules of its own.\nNine more are for web servers and hosting platforms: a.\n"
            "**Two rules read two layers together,** because.\n"
            "The table holds six defaults today.\nOf the 23 mapped so far, only")
    built = with_configvet_counts(page, cc)
    assert "has two rules of its own" in built and "holds seven defaults" in built and "Of the 3 mapped" in built
    assert "Three more are for web servers" in built and "**One rules read two layers together,**" in built, built
    for old, new in (("has four rules of its own", "has four rules we wrote"),
                     ("Nine more are for web servers", "Nine others are for web servers"),
                     ("**Two rules read two layers together,**", "**Two rules join two layers,**"),
                     ("The table holds six defaults", "The table has six defaults"),
                     ("Of the 23 mapped", "Of the twenty-three mapped")):
        try:
            with_configvet_counts(page.replace(old, new), cc)
            raise AssertionError(f"changed words must stop the build: {new!r}")
        except SystemExit:
            pass
    # The home page's number of exceptions is the fence table's (backlog 0700).
    fence = ("## The fence\n\n| | a |\n|---|---|\n| 1 | x: **off** |\n| 2 | y: **off** |\n| 3 | z: **on** unless |\n\n"
             "## Next\n| 9 | not it |\n")
    n = fence_exceptions(fence)
    assert n == {"all": 3, "off": 2, "on": 1}, n
    right = "There are three exceptions. Two you turn on yourself: a; and b. The third is on unless you say."
    assert with_exceptions(right, n) == right, "a paragraph that matches the table is left as it is"
    for wrong in (right.replace("three", "four"), right.replace("Two you", "Three you"),
                  right.replace("The third", "The fourth"), "There are three exceptions, and that is all."):
        try:
            with_exceptions(wrong, n)
            raise AssertionError(f"a paragraph that does not match the table must stop the build: {wrong!r}")
        except SystemExit:
            pass
    for bad in (fence.replace("| 2 | y: **off** |", "| 5 | y: **off** |"), "## Elsewhere\n| 1 | x |\n"):
        try:
            fence_exceptions(bad)
            raise AssertionError("a fence table that cannot be counted must stop the build")
        except SystemExit:
            pass
    # Every tool sv or cv runs is in the credits, CodeQL with each language (backlog 0703).
    credits = ["- **Semgrep**, rules.", "- **CodeQL**, for Python and C and C++.", "- **hadolint**, GPL."]
    tools = {"adapters": [{"name": "Semgrep"}, {"name": "CodeQL (Python)"}, {"name": "CodeQL (C and C++)"}]}
    assert missing_from_credits(credits, tools, {"adapters": [{"name": "hadolint"}]}) == []
    assert missing_from_credits(credits, tools, {"adapters": [{"name": "Trivy"}]}) == ["Trivy"]
    assert missing_from_credits(credits, {"adapters": [{"name": "CodeQL (Ruby)"}]}) == ["CodeQL's Ruby"]
    assert missing_from_credits(["- hadolint, named but not bold"], {"adapters": [{"name": "hadolint"}]}) == ["hadolint"]
    # A report shown on the site is said to be stale when old or made by an older sv, never refused (backlog 0702).
    line = "Produced by `sv` 0.3.0 (commit 7cb7878b2ec7) on 2026-11-22 03:24:15 UTC, run 90bae36f9345."
    day = datetime.date(2026, 11, 22)
    assert stale("r", line, "0.3.0", day) == [] and stale("r", line, "0.3.0", day + datetime.timedelta(30)) == []
    assert stale("r", line, "0.3.0", day + datetime.timedelta(31)) == ["r is 31 days old (made 2026-11-22), more than 30"]
    assert stale("r", line, "0.4.0", day) == ["r was made by sv 0.3, older than this workspace's 0.4.0"]
    assert stale("r", line, "0.3.9", day) == [], "a patch release does not make a report stale"
    assert stale("r", line, "1.0.0", day + datetime.timedelta(40))[0].startswith("r was made by sv 0.3")
    # Between releases the last one's report is still fresh, and a report by a build made then can be read (ADR-198).
    assert stale("r", line, "0.4.0-dev", day) == [] and stale("r", line, "0.3.1-dev", day) == []
    assert stale("r", line, "0.5.0-dev", day) == ["r was made by sv 0.3, older than this workspace's 0.5.0-dev"]
    between = line.replace("0.3.0 ", "0.5.0-dev+7cb7878 ")
    assert stale("r", between, "0.5.0-dev", day) == [] and stale("r", between, "0.5.0", day) == []
    assert stale("r", between, "0.6.0", day) == ["r was made by sv 0.5, older than this workspace's 0.6.0"]
    assert stale("r", "no such line", "0.3.0", day) == ['r has no "Produced by" line, so how old it is cannot be told']
    print("website self-test: ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", default=str(DEFAULT_OUT), help="the folder to write (default: exports/site/)")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    build(args.out)


if __name__ == "__main__":
    os.chdir(ROOT)
    main()
