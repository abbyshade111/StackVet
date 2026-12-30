#!/usr/bin/env python3
"""Brings `main` into the current branch, and settles the one kind of conflict every session resolved by hand.

Until 8 October 2026 every claim and every done note was an addition to docs/BACKLOG.md, and any two open pull
requests added at the same place, so a branch an hour old conflicted with `main` there; each such conflict was
resolved the same way, by hand, at the cost of a CI round: both sides kept, `main`'s first. ADR-060 and ADR-061 then
made each design entry and each backlog item a file, and what is left for this script is any Markdown file where
both sides still add at the same place (a line in docs/adr/README.md's index, for one). It does that, and nothing
else:

- It merges `origin/main` into the current branch (fetching first), with Git asked to show the merge base in each
  conflict (`diff3`), and leaves the merge for you to commit, so the commit carries your message and trailers.
- A conflict in a Markdown file whose every block has an empty base, which is to say both sides added text at the
  same place and neither changed what was there, is settled by keeping `main`'s text and then the branch's, with a
  blank line between them when the branch's text starts a list item or a heading. The file is staged.
- An empty base does not say that each side added a whole entry. Where the branch made the last entry longer and
  `main` added an entry after it, the block holds only the end of the longer one, and `main`'s text first would put
  that end under the new entry's heading (backlog 1064). So text that goes on with a section begun above the block
  stays in it, and the new sections come after, `main`'s first (`arranged`). Only headings written with `#` count.
- Where the text does not say which entry a line belongs to, the file is left for a person (`unsettled`).
- Any other conflict, in any file, is left exactly as Git left it and named with the reason, and the script fails, so
  a person resolves it; the settled files stay staged.

It refuses to start on `main`, or with uncommitted changes, since a merge on top of either is hard to undo.

    python3 tools/merge_main.py                 # then: git commit
    python3 tools/merge_main.py --from REF      # another branch than origin/main (the self-test uses a local one)
    python3 tools/merge_main.py --no-fetch
    python3 tools/merge_main.py --self-test
"""

import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path
import os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _shared import write_text  # noqa: E402  (tools/_shared.py)


BLOCK = re.compile(
    r"^<<<<<<< [^\n]*\n(?P<ours>.*?)^\|\|\|\|\|\|\| [^\n]*\n(?P<base>.*?)^=======\n(?P<theirs>.*?)^>>>>>>> [^\n]*\n",
    re.S | re.M,
)
HEADING = re.compile(r"^ {0,3}(#{1,6})(?:\s|$)")
FENCE = re.compile(r"^\s*(?:(?:[-*+]|\d+[.)])\s+)?(?:`{3,}[^`]*|~{3,}.*)$")
ITEM = re.compile(r"^(\s*)(?:[-*+]|\d+[.)])\s")
TEXT = 7  # the level of a line that is no heading: below all six of Markdown's
MARKER = re.compile(r"^(<<<<<<< |\|\|\|\|\|\|\| |=======$|>>>>>>> )", re.M)


def git(repo, *args, check=True):
    out = subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True, encoding="utf-8")
    if check and out.returncode != 0:
        raise SystemExit(f"git {' '.join(args)} failed:\n{out.stdout}{out.stderr}")
    return out


def joined(theirs, ours):
    """`main`'s text, then the branch's, with a blank line between when the branch's starts an item or a heading
    and `main`'s does not end in one."""
    if not theirs.strip():
        return ours
    if not ours.strip():
        return theirs
    starts_block = ours.lstrip("\n")[:1] in "-#" or ours.lstrip("\n").startswith("* ")
    gap = "\n" if starts_block and not theirs.endswith("\n\n") else ""
    return theirs + gap + ours


def levels(text, fenced=False):
    """Each line of `text` with its heading level, `TEXT` for any other line, and whether the text ends inside a code
    block, where a `#` starts no heading. `fenced` says whether it begins inside one."""
    lines = []
    for line in text.splitlines(keepends=True):
        fence = FENCE.match(line.rstrip("\n"))
        heading = None if fenced or fence else HEADING.match(line)
        lines.append((line, len(heading.group(1)) if heading else TEXT))
        fenced = fenced != bool(fence)
    return lines, fenced


def parts(text, fenced=False):
    """`text` cut before each heading that is higher than all the lines above it, as (level, text): first what goes on
    with the section `text` was added to, then what starts a new one. Blank lines at the top go with what follows."""
    found = [(TEXT, "")]
    for line, level in levels(text, fenced)[0]:
        highest, so_far = found[-1]
        if level < highest and so_far.strip():
            found.append((level, line))
        else:
            found[-1] = (min(level, highest), so_far + line)
    return found


def arranged(theirs, ours, fenced=False):
    """Both sides' text with every line under the heading its own side had it under. `main`'s goes whole before the
    branch's, unless a heading of `main`'s would take in the start of the branch's text; then the parts go deepest
    first, `main`'s first of two alike, so none comes after a heading that would take it in."""
    main_parts, branch_parts = parts(theirs, fenced), parts(ours, fenced)
    if not ours.strip() or branch_parts[0][0] <= main_parts[-1][0]:
        return joined(theirs, ours)
    both = [(level, "main", part) for level, part in main_parts]
    both += [(level, "branch", part) for level, part in branch_parts]
    text, last = "", None
    for _, side, part in sorted(both, key=lambda p: -p[0]):
        if text.endswith("\n\n"):
            part = part.lstrip("\n")
        text = text + part if side == last or part.startswith("\n") else joined(text, part)
        last = side
    return text


def cuts_an_item(theirs, ours):
    """Whether the branch's text starts by going on with a list item, and would go on with one of `main`'s instead."""
    first = next((line for line in ours.splitlines() if line.strip()), "")
    indent = len(first) - len(first.lstrip())
    items = [len(m.group(1)) for m in map(ITEM.match, theirs.splitlines()) if m]
    if indent:
        return any(i < indent for i in items)
    return bool(items) and not ITEM.match(first) and not ours.startswith("\n") and not theirs.endswith("\n\n")


def unsettled(text):
    """Why a person must settle this file, or None when `settle` can."""
    blocks = list(BLOCK.finditer(text))
    if not blocks:
        return "it has no conflict this script can read"
    if any(m.group("base").strip() for m in blocks):
        return "both sides changed the same lines"
    fenced, at = False, 0
    for m in blocks:
        fenced = levels(text[at:m.start()], fenced)[1]
        at = m.end()
        theirs, ours = m.group("theirs"), m.group("ours")
        if levels(theirs)[1] or levels(ours)[1]:
            return "one side's text holds only half of a code block"
        if fenced or not theirs.strip() or not ours.strip():
            continue
        main_parts, branch_parts = parts(theirs), parts(ours)
        (main_first, main_text), (branch_first, branch_text) = main_parts[0], branch_parts[0]
        if main_first == TEXT and branch_first == TEXT and cuts_an_item(main_text, branch_text):
            return "the branch's text goes on with a list item, and main's starts another"
        after = next(((line, level) for line, level in levels(text[at:])[0] if line.strip()), None)
        if after is None:
            continue
        line, level = after
        highest = [main_parts[-1][0], branch_parts[-1][0]]
        if line.startswith("<<<<<<< ") and min(highest) < TEXT:
            return "two conflicts with nothing between them, and a new heading in the first"
        if max(highest) < level:
            return "both sides put a new heading above the same text"
    return None


def settle(text):
    """The text with every both-added block settled, or None when a person must (`unsettled` says why)."""
    if unsettled(text):
        return None
    out, fenced, at = "", False, 0
    for m in BLOCK.finditer(text):
        fenced = levels(text[at:m.start()], fenced)[1]
        out += text[at:m.start()] + arranged(m.group("theirs"), m.group("ours"), fenced)
        at = m.end()
    settled = out + text[at:]
    return None if MARKER.search(settled) else settled


def merge_main(repo, ref="origin/main", fetch=True):
    """Merges `ref` into the current branch of `repo`. Returns (settled, left): the Markdown files settled and
    staged, and the conflicted files left for a person. Raises SystemExit on a refusal."""
    repo = Path(repo)
    branch = git(repo, "rev-parse", "--abbrev-ref", "HEAD").stdout.strip()
    if branch in ("main", "HEAD"):
        raise SystemExit(f"on {branch}: check out the branch to bring main into first")
    if git(repo, "status", "--porcelain").stdout.strip():
        raise SystemExit("uncommitted changes: commit or stash them first, so the merge can be undone cleanly")
    if fetch:
        remote, _, name = ref.partition("/")
        git(repo, "fetch", remote, name)
    merged = git(repo, "-c", "merge.conflictStyle=diff3", "merge", "--no-commit", "--no-ff", ref, check=False)
    if merged.returncode == 0:
        if "Already up to date" in merged.stdout:
            print(f"{branch} already holds {ref}: nothing to merge")
            return [], []
        print(f"{ref} merged into {branch} with no conflict: staged, not committed")
        return [], []
    conflicted = [p for p in git(repo, "diff", "--name-only", "--diff-filter=U").stdout.split("\n") if p]
    settled, left, why = [], [], {}
    for name in conflicted:
        path = repo / name
        found = path.read_text(encoding="utf-8") if name.endswith(".md") and path.is_file() else None
        text = None if found is None else settle(found)
        if text is None:
            if found is None:
                why[name] = "not a Markdown file, or one side deleted it"
            else:
                why[name] = unsettled(found) or "a conflict mark is left in it"
            left.append(name)
            continue
        write_text(path, text)
        git(repo, "add", name)
        settled.append(name)
    for name in settled:
        print(f"settled {name}: both sides kept, {ref}'s new entries first (staged)")
    for name in left:
        print(f"left for you {name}: {why[name]}")
    return settled, left


def self_test():
    """A repository with a base, a branch, and a `main` that moved: a both-added backlog conflict is settled with
    `main`'s text first; a conflict where both sides changed the same line is left, as is one in a Rust file."""
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        git(repo, "init", "-q", "-b", "main")
        git(repo, "config", "user.email", "test@example.invalid")
        git(repo, "config", "user.name", "merge_main self-test")
        docs = repo / "docs"
        docs.mkdir()
        backlog = docs / "BACKLOG.md"
        write_text(backlog, "## Next\n\n- **Item A.** Open.\n\n- **Item B.** Open.\n\n## Done\n")
        write_text((repo / "notes.md"), "one\ntwo\nthree\n")
        write_text((repo / "lib.rs"), "fn a() {}\n")
        git(repo, "add", "-A")
        git(repo, "commit", "-q", "-m", "base")

        git(repo, "checkout", "-q", "-b", "work")
        write_text(backlog, backlog.read_text(encoding="utf-8").replace("## Done", "- **Item D, the branch's claim.** Open.\n\n## Done"))
        git(repo, "commit", "-q", "-am", "the branch claims D")
        git(repo, "checkout", "-q", "main")
        write_text(backlog, backlog.read_text(encoding="utf-8").replace("## Done", "- **Item C, another session's claim.** Open.\n\n## Done"))
        git(repo, "commit", "-q", "-am", "main claims C")
        git(repo, "checkout", "-q", "work")

        settled, left = merge_main(repo, ref="main", fetch=False)
        assert settled == ["docs/BACKLOG.md"] and left == [], (settled, left)
        text = backlog.read_text(encoding="utf-8")
        assert "<<<<<<<" not in text, text
        assert text.index("Item C") < text.index("Item D"), text
        assert "Item A" in text and "Item B" in text and text.count("## Done") == 1, text
        assert "Open.\n\n- **Item D" in text, text
        staged = git(repo, "diff", "--cached", "--name-only").stdout.split()
        assert "docs/BACKLOG.md" in staged, staged
        git(repo, "commit", "-q", "--no-edit")

        # Both sides changed the same line of a Markdown file, and both added to a Rust file: left for a person.
        write_text((repo / "notes.md"), "one\nTWO on the branch\nthree\n")
        write_text((repo / "lib.rs"), "fn a() {}\nfn branch() {}\n")
        git(repo, "commit", "-q", "-am", "the branch edits")
        git(repo, "checkout", "-q", "main")
        write_text((repo / "notes.md"), "one\nTWO on main\nthree\n")
        write_text((repo / "lib.rs"), "fn a() {}\nfn main_side() {}\n")
        git(repo, "commit", "-q", "-am", "main edits")
        git(repo, "checkout", "-q", "work")
        settled, left = merge_main(repo, ref="main", fetch=False)
        assert settled == [] and sorted(left) == ["lib.rs", "notes.md"], (settled, left)
        assert "<<<<<<<" in (repo / "notes.md").read_text(encoding="utf-8")
        assert "<<<<<<<" in (repo / "lib.rs").read_text(encoding="utf-8")
        git(repo, "merge", "--abort")

        # Refusals: uncommitted changes, and being on main.
        write_text((repo / "notes.md"), "dirty\n")
        try:
            merge_main(repo, ref="main", fetch=False)
            raise AssertionError("merged over uncommitted changes")
        except SystemExit as e:
            assert "uncommitted" in str(e), e
        git(repo, "checkout", "-q", "--", "notes.md")
        git(repo, "checkout", "-q", "main")
        try:
            merge_main(repo, ref="work", fetch=False)
            raise AssertionError("merged on main")
        except SystemExit as e:
            assert "on main" in str(e), e

    self_test_longer_entry()

    # The joining rule on its own.
    assert joined("- a\n", "- b\n") == "- a\n\n- b\n"
    assert joined("- a\n\n", "- b\n") == "- a\n\n- b\n"
    assert joined("  text\n", "  more\n") == "  text\n  more\n"
    assert settle("no conflict here\n") is None
    assert settle("<<<<<<< HEAD\nx\n||||||| base\nold\n=======\ny\n>>>>>>> main\n") is None
    self_test_arranging()
    print("merge_main self-test: ok")


def sections(text):
    """Each heading of `text` with the lines under it, blank ones left out: what the self-test compares."""
    found, name = {}, ""
    for line in text.splitlines():
        if line.startswith("#"):
            name = line
            assert name not in found, f"two headings {name!r}"
            found[name] = []
        elif line.strip():
            found.setdefault(name, []).append(line)
    return found


def self_test_longer_entry():
    """Backlog 1064, rebuilt from `main` at 52920d183 merged into fed120520: the branch made the last entry of a record
    longer, and `main` added an entry after it. Every heading must keep the text it had on the side that wrote it."""
    older = "## Later: a finding set aside (1032)\n\n**Decided.**\n\n1. One name for each finding.\n"
    start = "# A record\n\n## Decision\n\nWhat was decided.\n\n" + older
    tail = "\n**What the build settled.**\n\n- Two settings each have a name.\n\nHeld by `set_aside.rs`.\n"
    newer = "\n## Later: a container not assessed (1058)\n\n**Decided.**\n\n1. Ask first.\n\nHeld by `env_file.rs`.\n"
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        git(repo, "init", "-q", "-b", "main")
        git(repo, "config", "user.email", "test@example.invalid")
        git(repo, "config", "user.name", "merge_main self-test")
        record = repo / "ADR-157.md"
        write_text(record, start)
        git(repo, "add", "-A")
        git(repo, "commit", "-q", "-m", "base")
        git(repo, "checkout", "-q", "-b", "work")
        write_text(record, start + tail)
        git(repo, "commit", "-q", "-am", "the branch makes the last entry longer")
        git(repo, "checkout", "-q", "main")
        write_text(record, start + newer)
        git(repo, "commit", "-q", "-am", "main adds an entry")
        # The setup holds: Git reports a conflict here, and its base is empty.
        git(repo, "checkout", "-q", "work")
        git(repo, "-c", "merge.conflictStyle=diff3", "merge", "--no-commit", "main", check=False)
        blocks = list(BLOCK.finditer(record.read_text(encoding="utf-8")))
        assert len(blocks) == 1 and not blocks[0].group("base").strip(), record.read_text(encoding="utf-8")
        git(repo, "merge", "--abort")

        settled, left = merge_main(repo, ref="main", fetch=False)
        assert settled == ["ADR-157.md"] and left == [], (settled, left)
        text = record.read_text(encoding="utf-8")
        assert sections(text) == {**sections(start + tail), **sections(newer)}, text
        assert text == start + tail + newer, text


def self_test_arranging():
    """Which side's text goes where, and what is left for a person, block by block (backlog 1064)."""

    def block(theirs, ours):
        return f"<<<<<<< HEAD\n{ours}||||||| base\n=======\n{theirs}>>>>>>> main\n"

    # Whole entries on both sides, or text alone on both: `main`'s whole, then the branch's, as ever.
    for theirs, ours in [("## M\nm\n", "## B\nb\n"), ("m\n", "b\n"), ("m\n## M\n", "## B\n"), ("- m\n", "- b\n"),
                         ("\n## M\n", "\n## B\n"), ("## M\n### m\n", "## B\n### b\n"), ("## M\n", "")]:
        assert settle("# T\n" + block(theirs, ours)) == "# T\n" + joined(theirs, ours), (theirs, ours)
    # Both made the last entry longer and then added one; and a branch's subsection is not taken into `main`'s section.
    assert settle("## A\n" + block("m\n\n## M\n", "b\n\n## B\n")) == "## A\nm\n\nb\n\n## M\n\n## B\n"
    assert settle("## A\n" + block("## M\nm\n", "### b\nb\n")) == "## A\n### b\nb\n\n## M\nm\n"
    assert settle("## A\n" + block("### m\n## M\n", "b\n### b\n## B\n")) == "## A\nb\n\n### m\n\n### b\n\n## M\n\n## B\n"
    assert settle("## A\n" + block("\n## M\n", "b\n\n")) == "## A\nb\n\n## M\n"
    # What follows the block: a heading as high as the new ones is no trouble; text under both new headings is.
    assert settle("## A\n" + block("## M\n", "b\n") + "## Z\n") == "## A\nb\n\n## M\n## Z\n"
    assert settle("## A\n" + block("## M\n", "## B\n") + "## Z\n") == "## A\n## M\n\n## B\n## Z\n"
    assert settle("## A\n" + block("## M\n", "b\n") + "text\n") == "## A\nb\n\n## M\ntext\n"
    assert "same text" in unsettled("## A\n" + block("## M\n", "## B\n") + "\ntext\n")
    assert "same text" in unsettled("## A\n" + block("## M\n", "## B\n") + "### z\n")
    assert "two conflicts" in unsettled("## A\n" + block("## M\n", "b\n") + "\n" + block("m\n", "b\n"))
    assert settle("## A\n" + block("m\n", "b\n") + "\n" + block("m\n", "b\n")) == "## A\nm\nb\n\nm\nb\n"
    # A `#` in a code block is no heading, whether the block begins in the text added or above it.
    assert settle("## A\n" + block("```\n# m\n```\n", "b\n")) == "## A\n```\n# m\n```\nb\n"
    assert settle("```\n" + block("# m\n", "b\n") + "```\n") == "```\n# m\nb\n```\n"
    assert settle("```\n" + block("# m\n", "# b\n") + "text\n```\n") == "```\n# m\n\n# b\ntext\n```\n"
    assert "code block" in unsettled("## A\n" + block("```\n", "b\n") + "```\n")
    # A list item the branch made longer, where `main` added an item: a person puts the two in order.
    assert "list item" in unsettled("- a\n" + block("- m\n", "  more of a\n"))
    assert "list item" in unsettled("- a\n" + block("- m\n", "more of a\n"))
    assert settle("- a\n" + block("  - m\n", "  - b\n")) == "- a\n  - m\n  - b\n"
    assert settle("- a\n" + block("- m\n", "\nA paragraph.\n")) == "- a\n- m\n\nA paragraph.\n"
    assert unsettled("<<<<<<< HEAD\nx\n||||||| base\nold\n=======\ny\n>>>>>>> main\n") == "both sides changed the same lines"


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--from", dest="ref", default="origin/main", help="the branch to bring in (origin/main)")
    parser.add_argument("--no-fetch", action="store_true", help="do not fetch first")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)
    if args.self_test:
        self_test()
        return 0
    repo = git(Path.cwd(), "rev-parse", "--show-toplevel").stdout.strip()
    settled, left = merge_main(repo, ref=args.ref, fetch=not args.no_fetch)
    if left:
        print(f"{len(left)} file(s) left: resolve by hand, `git add` each, then `git commit`", file=sys.stderr)
        return 1
    if git(repo, "rev-parse", "-q", "--verify", "MERGE_HEAD", check=False).returncode == 0:
        print("now: git commit  (the merge message is ready; add your trailers)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
