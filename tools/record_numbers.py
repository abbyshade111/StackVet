#!/usr/bin/env python3
"""The numbers two pull requests can both take, seen before either merges (backlog 0265; ADR-061, Later).

Three kinds of file are numbered, and each number belongs to one file: decision records (docs/adr/ADR-NNN.md),
backlog items (docs/backlog/NNNN-*.md, done/ and hold/ included), and design entries (docs/design/NNNN-*.md). Each session takes
the next number from what it can see, so two open pull requests could take the same one, and only the second to merge
found out, when `main` was merged in and the two files met. Two files with different names and one number do not even
conflict in git: on 12 October 2026 two design entries numbered 0376 merged side by side.

`check` fails a pull request that
  - holds two files with one number, one of them not on the base branch (a collision brought in by a merge; the
    36 numbers taken twice on `main` before 12 October 2026 stay as they are, since their files are cited by path),
  - adds a number the base branch already holds, or
  - adds a number that another open pull request, opened before it, adds too (with --github, in CI),
naming the file or the pull request that holds it. The one opened first keeps the number. A pull request whose head
commit this one already contains, adding the same file (or the same item moved under done/ or hold/), is not another
item: it is this one's own claim, still open (backlog 0714). A head commit not in this checkout is never taken as
contained, so the check passes nothing it could not see.

`next` prints the next number free on this branch and every branch pushed to origin, after `git fetch`. Neither
sees a number a session holds without having pushed it: a claim pushed early is what makes a number visible.

Usage:
    python3 tools/record_numbers.py next adr|backlog|design
    python3 tools/record_numbers.py check --base origin/main [--head HEAD]
    python3 tools/record_numbers.py check --base "$BASE_SHA" --head "$HEAD_SHA" --event "$GITHUB_EVENT_PATH" --github
    python3 tools/record_numbers.py --self-test
"""

import argparse
import json
import os
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

KINDS = {
    "adr": re.compile(r"^docs/adr/ADR-(\d{3})\.md$"),
    "backlog": re.compile(r"^docs/backlog/(?:done/|hold/)?(\d{4})-[^/]+\.md$"),
    "design": re.compile(r"^docs/design/(\d{4})-[^/]+\.md$"),
}
FOLDERS = ["docs/adr", "docs/backlog", "docs/design"]


def name(kind, number):
    return f"ADR-{number:03d}" if kind == "adr" else f"{kind} {number:04d}"


def numbered(paths):
    """Each numbered file among `paths`, as {(kind, number): [paths]}."""
    found = {}
    for path in paths:
        for kind, pattern in KINDS.items():
            m = pattern.match(path)
            if m:
                found.setdefault((kind, int(m.group(1))), []).append(path)
    return found


def git(*args, cwd=None):
    r = subprocess.run(["git", *args], cwd=cwd or ROOT, capture_output=True, text=True, encoding="utf-8")
    if r.returncode != 0:
        raise SystemExit(f"git {' '.join(args)}: {r.stderr.strip()}")
    return r.stdout


def files_at(ref, cwd=None):
    return [p for p in git("ls-tree", "-r", "--name-only", ref, "--", *FOLDERS, cwd=cwd).splitlines() if p]


def new_numbers(base, head, cwd=None):
    """The numbers `head` adds: those it holds that the commit it branched from did not. An item only moved (to
    done/, say) keeps its number and is not new, so another pull request moving it never stops this one."""
    start = git("merge-base", base, head, cwd=cwd).strip()
    return set(numbered(files_at(head, cwd))) - set(numbered(files_at(start, cwd)))


def same_item(paths, theirs):
    """Whether two lists of files with one number are the same item: one file's name, wherever under its folder (an
    item moved to done/ or hold/ keeps its name)."""
    leaf = lambda path: path.rsplit("/", 1)[-1]  # noqa: E731
    return bool(paths) and bool(theirs) and {leaf(p) for p in paths} == {leaf(p) for p in theirs}


def contains(commit, head, cwd=None):
    """Whether `head`'s history holds `commit`. A commit this checkout does not have is not held."""
    if not commit or not re.fullmatch(r"[0-9a-f]{40}", commit):
        return False
    r = subprocess.run(["git", "merge-base", "--is-ancestor", commit, head], cwd=cwd or ROOT, capture_output=True)
    return r.returncode == 0


def problems(head, base, new, others, me):
    """What stops this pull request, in words. `head` and `base` are {(kind, n): [paths]} for the branch and for the
    base branch's tip; `new` the (kind, n) this pull request adds (those not where it branched from); `others` the
    other open pull requests, each {"number", "created_at", "paths"}, and "contained" when this branch holds that pull
    request's head commit; `me` this one's {"number", "created_at"}."""
    said = []
    for (kind, number), paths in sorted(head.items()):
        # Numbers taken twice before this check existed stay as they are: their files are cited by path. Only a
        # pair this branch brings in, one file of which the base branch does not have, is said.
        if len(paths) > 1 and any(p not in base.get((kind, number), []) for p in paths):
            said.append(f"{name(kind, number)} is taken by {len(paths)} files here: {', '.join(paths)}. "
                        "Renumber all but one.")
    for key in sorted(new):
        kind, number = key
        on_base = [p for p in base.get(key, []) if p not in head.get(key, [])]
        if on_base:
            said.append(f"{name(kind, number)} is new here, and the base branch already has it: {on_base[0]}. "
                        "Renumber this one.")
            continue
        for other in sorted(others, key=lambda o: (o["created_at"], o["number"])):
            if other["number"] == me["number"]:
                continue
            first = (other["created_at"], other["number"]) < (me["created_at"], me["number"])
            theirs = numbered(other["paths"]).get(key)
            if first and theirs and other.get("contained") and same_item(head.get(key, []), theirs):
                continue  # This branch holds that pull request's commit and the same file: its own claim.
            if first and theirs:
                said.append(f"{name(kind, number)} is also added by pull request #{other['number']}, opened first, "
                            f"so it keeps the number. Renumber this one before it merges "
                            f"(`python3 tools/record_numbers.py next {kind}`).")
                break
    return said


def from_here(pull, repository):
    """Whether an open pull request's branch is in `repository` itself, and not in somebody's copy of it."""
    return ((pull.get("head") or {}).get("repo") or {}).get("full_name") == repository


def pages(url, token):
    """Every page of a list GitHub gives a hundred at a time."""
    out, page = [], 1
    while True:
        req = urllib.request.Request(f"{url}{'&' if '?' in url else '?'}per_page=100&page={page}", headers={
            "Accept": "application/vnd.github+json", "Authorization": f"Bearer {token}",
            "X-GitHub-Api-Version": "2022-11-28"})
        with urllib.request.urlopen(req, timeout=30) as r:
            got = json.load(r)
        out += got
        if len(got) < 100:
            return out
        page += 1


def open_pulls(repository, token, get=pages):
    """Every open pull request from a branch of `repository`, with the files each adds or renames into place, from
    GitHub. One from somebody's copy of the repository holds no number: anyone can open one, and a number it took
    would stand in the way of every session until it was closed (the deep review of 23 December 2026). It finds
    the number taken when it is brought up to date with the base branch."""
    api = f"https://api.github.com/repos/{repository}"
    pulls = []
    for pr in get(f"{api}/pulls?state=open", token):
        if not from_here(pr, repository):
            continue
        files = get(f"{api}/pulls/{pr['number']}/files", token)
        pulls.append({"number": pr["number"], "created_at": pr["created_at"], "head_sha": pr["head"]["sha"],
                      "paths": [f["filename"] for f in files if f.get("status") in ("added", "renamed", "copied")]})
    return pulls


def check(base, head, event=None, github=False):
    head_files = numbered(files_at(head))
    base_files = numbered(files_at(base))
    new = new_numbers(base, head)
    me, others = {"number": 0, "created_at": "9999"}, []
    if event:
        pr = json.loads(Path(event).read_text(encoding="utf-8")).get("pull_request") or {}
        me = {"number": pr.get("number", 0), "created_at": pr.get("created_at", "9999")}
    if github:
        others = open_pulls(os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_TOKEN"])
        for other in others:
            other["contained"] = contains(other.get("head_sha"), head)
    said = problems(head_files, base_files, new, others, me)
    if said:
        print("Two files cannot share a number:\n\n  " + "\n  ".join(said))
        return 1
    print(f"Record numbers: {len(new)} new here, none taken twice"
          + (f" ({len(others)} open pull requests read)." if github else "."))
    return 0


def next_free(kind):
    """One past the highest number of `kind` on this branch and on every branch pushed to origin, and the branch
    that holds that highest number."""
    refs = ["HEAD"] + [r for r in git("for-each-ref", "--format=%(refname)", "refs/remotes/origin").splitlines()
                       if not r.endswith("/HEAD")]
    best, where = 0, "HEAD"
    for ref in refs:
        for k, number in numbered(files_at(ref)):
            if k == kind and number > best:
                best, where = number, ref
    return best + 1, where


def self_test():
    paths = ["docs/adr/ADR-099.md", "docs/adr/README.md", "docs/backlog/0265-a.md", "docs/backlog/done/0249-b.md",
             "docs/backlog/hold/0375-c.md", "docs/design/0376-x.md", "docs/design/0376-y.md", "docs/adr/ADR-99.md", "docs/backlog/0265-a.txt"]
    got = numbered(paths)
    assert set(got) == {("adr", 99), ("backlog", 265), ("backlog", 249), ("backlog", 375), ("design", 376)}, got
    assert got[("design", 376)] == ["docs/design/0376-x.md", "docs/design/0376-y.md"]
    me = {"number": 20, "created_at": "2026-10-12T10:00:00Z"}
    head = numbered(["docs/adr/ADR-104.md", "docs/design/0377-mine.md"])
    # Nothing taken: nothing said.
    assert problems(head, {}, set(head), [], me) == []
    # Two files with one number, brought in by a merge: said, though neither is new.
    two = numbered(["docs/design/0376-mine.md", "docs/design/0376-theirs.md"])
    said = problems(two, numbered(["docs/design/0376-theirs.md"]), set(), [], me)
    assert len(said) == 1 and "taken by 2 files" in said[0], said
    # Both already on the base branch, from before this check: left as they are.
    assert problems(two, two, set(), [], me) == []
    # The base branch took it since this one branched.
    said = problems(head, numbered(["docs/adr/ADR-104.md", "docs/adr/ADR-104x.md", "docs/design/0377-theirs.md"]),
                    set(head), [], me)
    assert len(said) == 1 and "design 0377" in said[0] and "0377-theirs.md" in said[0], said
    # Another open pull request, opened first, adds it: it keeps the number, and this one is told to renumber.
    earlier = {"number": 19, "created_at": "2026-10-12T09:00:00Z", "paths": ["docs/adr/ADR-104.md"]}
    said = problems(head, {}, set(head), [earlier], me)
    assert len(said) == 1 and "#19" in said[0] and "ADR-104" in said[0], said
    # Opened later: this one keeps it, and the later one is told when its own check runs.
    later = dict(earlier, number=21, created_at="2026-10-12T11:00:00Z")
    assert problems(head, {}, set(head), [later], me) == []
    said = problems(head, {}, set(head), [dict(me, paths=["docs/adr/ADR-104.md"])],
                    {"number": 21, "created_at": later["created_at"]})
    assert len(said) == 1 and "#20" in said[0], said
    # A pull request from somebody's copy of the repository is not read, so it holds no number; one whose copy is
    # gone (GitHub gives no repository for it) is not read either.
    def listed(url, _token):
        if url.endswith("/pulls?state=open"):
            return [{"number": 30, "created_at": "2026-10-12T08:00:00Z", "head": {"sha": "a", "repo": {"full_name": "o/r"}}},
                    {"number": 31, "created_at": "2026-10-12T07:00:00Z", "head": {"sha": "b", "repo": {"full_name": "x/r"}}},
                    {"number": 32, "created_at": "2026-10-12T06:00:00Z", "head": {"sha": "c", "repo": None}}]
        assert url.endswith("/pulls/30/files"), f"read the files of a pull request from another repository: {url}"
        return [{"filename": "docs/adr/ADR-104.md", "status": "added"}, {"filename": "README.md", "status": "modified"}]
    assert open_pulls("o/r", "t", get=listed) == [{"number": 30, "created_at": "2026-10-12T08:00:00Z", "head_sha": "a",
                                                    "paths": ["docs/adr/ADR-104.md"]}]
    # A number this pull request did not add (an item it only moved to done/) is never its to give up.
    moved = numbered(["docs/backlog/done/0249-b.md"])
    other = {"number": 19, "created_at": "2026-10-12T09:00:00Z", "paths": ["docs/backlog/done/0249-b.md"]}
    assert problems(moved, moved, set(), [other], me) == []
    # Backlog 0714: a build that holds its claim's commit and the same item, moved to done/, is not told to renumber;
    # one that shares the number but not the commit is, as is one that holds the commit but a different file.
    claim = {"number": 19, "created_at": "2026-10-12T09:00:00Z", "paths": ["docs/backlog/0714-x.md"]}
    build = numbered(["docs/backlog/done/0714-x.md"])
    assert problems(build, {}, set(build), [dict(claim, contained=True)], me) == []
    said = problems(build, {}, set(build), [dict(claim, contained=False)], me)
    assert len(said) == 1 and "#19" in said[0], said
    said = problems(build, {}, set(build), [claim], me)
    assert len(said) == 1 and "#19" in said[0], said
    other_item = numbered(["docs/backlog/0714-y.md"])
    said = problems(other_item, {}, set(other_item), [dict(claim, contained=True)], me)
    assert len(said) == 1 and "#19" in said[0], said
    # Its own entry in the list is not another pull request.
    assert problems(head, {}, set(head), [dict(earlier, number=20)], me) == []
    # What a branch adds, read from git: an item moved to done/ is not new, one written is.
    import tempfile
    with tempfile.TemporaryDirectory() as tmp:
        def write(path, text):
            with open(Path(tmp) / path, "w", encoding="utf-8", newline="\n") as f:
                f.write(text)

        def g(*args):
            return git("-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", *args, cwd=tmp)
        g("init", "-q", "-b", "main")
        (Path(tmp) / "docs/backlog/done").mkdir(parents=True)
        write("docs/backlog/0001-a.md", "# a\n")
        g("add", "-A"); g("commit", "-q", "-m", "base")
        g("switch", "-q", "-c", "work")
        g("mv", "docs/backlog/0001-a.md", "docs/backlog/done/0001-a.md")
        write("docs/backlog/0002-b.md", "# b\n")
        g("add", "-A"); g("commit", "-q", "-m", "work")
        got = new_numbers("main", "work", cwd=tmp)
        assert got == {("backlog", 2)}, got
        # A commit the branch was built on is held; one beside it, or one this checkout never had, is not.
        claim_sha = g("rev-parse", "HEAD").strip()
        g("switch", "-q", "-c", "build")
        write("docs/backlog/0003-c.md", "# c\n")
        g("add", "-A"); g("commit", "-q", "-m", "build")
        g("switch", "-q", "main")
        write("docs/backlog/0004-d.md", "# d\n")
        g("add", "-A"); g("commit", "-q", "-m", "beside")
        beside = g("rev-parse", "HEAD").strip()
        assert contains(claim_sha, "build", cwd=tmp)
        assert not contains(beside, "build", cwd=tmp)
        assert not contains("0" * 40, "build", cwd=tmp)
        assert not contains("not a commit", "build", cwd=tmp) and not contains(None, "build", cwd=tmp)
    print("record_numbers self-test: ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("command", nargs="?", choices=["check", "next"])
    parser.add_argument("kind", nargs="?", choices=sorted(KINDS))
    parser.add_argument("--base")
    parser.add_argument("--head", default="HEAD")
    parser.add_argument("--event", help="the GitHub event file, for this pull request's number and when it opened")
    parser.add_argument("--github", action="store_true",
                        help="also read the other open pull requests (GITHUB_REPOSITORY and GITHUB_TOKEN)")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if args.command == "next":
        if not args.kind:
            parser.error("next needs a kind: adr, backlog, or design")
        number, where = next_free(args.kind)
        print(name(args.kind, number))
        if where != "HEAD":
            print(f"(the highest, {name(args.kind, number - 1)}, is on {where.removeprefix('refs/remotes/')})",
                  file=sys.stderr)
        return 0
    if args.command == "check":
        if not args.base:
            parser.error("check needs --base")
        return check(args.base, args.head, args.event, args.github)
    parser.error("say check or next")


if __name__ == "__main__":
    sys.exit(main())
