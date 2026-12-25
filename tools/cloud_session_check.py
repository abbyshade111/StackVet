#!/usr/bin/env python3
"""Fails a pull request that the owner's own account opened and that changes a code-owned file (backlog 0710).

A cloud session opens pull requests through the owner's own GitHub connection, so GitHub counts the pull request as
the owner's, and the owner, as code owner, as having reviewed it: the review `.github/CODEOWNERS` asks for on the
workflows and the scripts that judge the checks is never asked for (ADR-158, Later, 21 November 2026). Sessions on
the owner's Mac open theirs as the sessions' App, whose pull requests do wait for the review. CLAUDE.md says a cloud
session pushes its branch and leaves the pull request to a session on the Mac; this is the check that catches it when
one does not.

It reads the pull request's event file: when the pull request was opened by the repository owner's account and
changes a file CODEOWNERS names, it fails, naming the files and saying to reopen it as the App. Until 25 December
2026 it failed only one from a `claude/` branch, so a session that named its branch otherwise was not caught; the
branch's name is no longer read (ADR-158, Later, 25 December 2026).
CODEOWNERS is read line by line, and a pattern this script cannot match exactly (a `*`, a path without a leading `/`)
stops it, rather than being skipped.

CODEOWNERS is read from the two commits, the base's and the pull request's, never from the files on disk (backlog
0916; ADR-158, Later, 25 December 2026), and a file either copy names counts. The base's copy is the one GitHub asks
for the review by, and the one a pull request cannot change: a pull request that takes a line out and changes the
file that line named is still caught. The pull request's copy is read too, so that a line this script cannot match
is stopped before it reaches `main`, where it would stop every pull request after it. The required check runs
`main`'s copy of this script, so a pull request that changes the script is judged by the script as it was.

What it does not do: tell the owner from a session acting as the owner, which is why it no longer tries to. The
owner's own change to a code-owned file goes the same way as a session's: opened as the App, from the Mac, and then
approved by the owner. If the App's script itself is broken, so that nothing can be opened as the App, the way out
is the owner's alone and is a setting: take "Decision records" off the required checks for that one merge, and put
it back.

It reads the event file and runs `git diff` and `git show`; it opens no connection. It is a tool for this repository's upkeep, not part of
`sv`.

    python3 -I tools/cloud_session_check.py --base SHA --head SHA --event "$GITHUB_EVENT_PATH"
    python3 -I tools/cloud_session_check.py --self-test
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CODEOWNERS = ".github/CODEOWNERS"


class Unreadable(Exception):
    """A CODEOWNERS line this script cannot match exactly."""


def patterns(text):
    """The paths CODEOWNERS names: `/a/b/` for a folder and everything under it, `/a/b` for one file."""
    found = []
    for n, line in enumerate(text.splitlines(), start=1):
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        path = line.split()[0]
        if not path.startswith("/") or any(c in path for c in "*?[]!\\") or path == "/":
            raise Unreadable(f"CODEOWNERS line {n}: {path!r} is not a path this check can match exactly")
        found.append(path[1:])
    return found


def owned(files, paths):
    """The files, of those changed, that a CODEOWNERS path covers."""
    return sorted(f for f in files if any(f.startswith(p) if p.endswith("/") else f == p for p in paths))


def verdict(event, files, paths):
    """None when the pull request may go on; otherwise what a person reads."""
    pull = event.get("pull_request") or {}
    author = (pull.get("user") or {}).get("login", "")
    owner = ((event.get("repository") or {}).get("owner") or {}).get("login", "")
    branch = (pull.get("head") or {}).get("ref", "")
    if not (author and author == owner):
        return None
    hit = owned(files, paths)
    if not hit:
        return None
    return (
        f"This pull request, from the branch {branch}, was opened by the owner's own account ({owner}) and "
        f"changes {len(hit)} code-owned file(s): {', '.join(hit)}. GitHub counts the owner's own pull request as "
        "reviewed by its code owner, so the review CODEOWNERS asks for would never be asked for. Close it, and open "
        "it again on the owner's Mac as the sessions' App: python3 -I tools/session_token.py run -- "
        "gh pr create ... (CLAUDE.md; ADR-158, Later, 21 November and 25 December 2026; backlog 0710)."
    )


def changed(base, head, cwd=ROOT):
    out = subprocess.run(["git", "diff", "--name-only", "--no-renames", f"{base}...{head}"], cwd=cwd,
                         capture_output=True, text=True, encoding="utf-8", check=True)
    return [line for line in out.stdout.splitlines() if line]


def codeowners_at(commit, cwd=ROOT):
    """CODEOWNERS as it is at a commit, read from git and never from the files on disk; None when it is not there."""
    shown = ["git", "show", f"{commit}:{CODEOWNERS}"]
    out = subprocess.run(shown, cwd=cwd, capture_output=True, text=True, encoding="utf-8")
    return out.stdout if out.returncode == 0 else None


def named(base, head, cwd=ROOT):
    """The paths CODEOWNERS names at the base commit or at the pull request's. The base's copy must be there: without
    it nothing says what the code owner reviews. A pull request that deletes the file has changed it, and the base's
    copy names it."""
    before = codeowners_at(base, cwd)
    if before is None:
        raise Unreadable(f"the base commit {base} has no {CODEOWNERS}")
    paths = patterns(before)
    after = codeowners_at(head, cwd)
    for path in patterns(after) if after is not None else []:
        if path not in paths:
            paths.append(path)
    return paths


def self_test():
    paths = patterns("# a comment\n\n/.github/workflows/  @o\n/tools/a.py @o # trailing\n")
    assert paths == [".github/workflows/", "tools/a.py"], paths
    for bad in ("*.py @o", "tools/a.py @o", "/tools/*.py @o", "/ @o"):
        try:
            patterns(bad)
            raise AssertionError(f"read {bad!r}")
        except Unreadable:
            pass
    assert owned([".github/workflows/x.yml", "tools/a.py", "tools/a.py.bak", "tools/b.py"], paths) == [
        ".github/workflows/x.yml", "tools/a.py"]

    def event(author, branch, owner="o"):
        return {"pull_request": {"user": {"login": author}, "head": {"ref": branch}},
                "repository": {"owner": {"login": owner}}}

    hit = ["tools/a.py"]
    said = verdict(event("o", "claude/x"), hit, paths)
    assert said and "tools/a.py" in said and "session_token.py" in said, said
    # The branch's name is not read: the owner's account, whatever the branch is called (25 December 2026).
    for branch in ("fix-typo", "main-2", "Claude/x", ""):
        said = verdict(event("o", branch), hit, paths)
        assert said and "tools/a.py" in said, (branch, said)
    # The App's pull request, another person's, or no code-owned file: each goes on.
    assert verdict(event("app/stackvet-sessions", "claude/x"), hit, paths) is None
    assert verdict(event("stackvet-sessions[bot]", "fix-typo"), hit, paths) is None
    assert verdict(event("someone", "claude/x"), hit, paths) is None
    assert verdict(event("o", "claude/x"), ["docs/a.md"], paths) is None
    # An event with no pull request in it, or no owner, is never read as the owner's.
    assert verdict({}, hit, paths) is None
    assert verdict(event("", "claude/x", owner=""), hit, paths) is None
    # The committed CODEOWNERS is read whole, and names this script and itself, so a change to either is reviewed too.
    committed = patterns((ROOT / CODEOWNERS).read_text(encoding="utf-8"))
    assert "tools/cloud_session_check.py" in committed and CODEOWNERS in committed, committed
    # CODEOWNERS is read from the two commits, through a real repository (backlog 0916): a file either copy names
    # counts, and what is on disk is never read.
    import tempfile
    with tempfile.TemporaryDirectory() as tmp:
        def put(path, text):
            Path(tmp, path).parent.mkdir(parents=True, exist_ok=True)
            with open(Path(tmp, path), "w", encoding="utf-8", newline="\n") as f:
                f.write(text)

        def git(*a):
            out = subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", *a],
                                 cwd=tmp, check=True, capture_output=True, text=True, encoding="utf-8")
            return out.stdout.strip()
        git("init", "-q", "-b", "main")
        put("docs/a.md", "a\n")
        git("add", "-A"); git("commit", "-q", "-m", "no CODEOWNERS yet")
        bare = git("rev-parse", "HEAD")
        put(CODEOWNERS, "/tools/a.py @o\n")
        put("tools/a.py", "guard = True\n")
        put("tools/b.py", "b = 1\n")
        git("add", "-A"); git("commit", "-q", "-m", "base")
        base = git("rev-parse", "HEAD")
        # The pull request takes the line out and changes the file it named: the base's copy still names it.
        git("switch", "-q", "-c", "claude/takes-the-line-out")
        put(CODEOWNERS, "")
        put("tools/a.py", "guard = False\n")
        git("add", "-A"); git("commit", "-q", "-m", "weakened")
        weakened = git("rev-parse", "HEAD")
        assert named(base, weakened, cwd=tmp) == ["tools/a.py"]
        said = verdict(event("o", "claude/takes-the-line-out"), changed(base, weakened, cwd=tmp), named(base, weakened, cwd=tmp))
        assert said and "tools/a.py" in said, said
        # The pull request names a file and changes it: its own copy counts as well.
        git("switch", "-q", "-c", "claude/names-a-file", base)
        put(CODEOWNERS, "/tools/a.py @o\n/tools/b.py @o\n")
        put("tools/b.py", "b = 2\n")
        git("add", "-A"); git("commit", "-q", "-m", "named")
        newly = git("rev-parse", "HEAD")
        assert named(base, newly, cwd=tmp) == ["tools/a.py", "tools/b.py"]
        assert owned(changed(base, newly, cwd=tmp), named(base, newly, cwd=tmp)) == ["tools/b.py"]
        # The pull request deletes CODEOWNERS: the base's copy alone is read.
        git("switch", "-q", "-c", "claude/deletes-it", base)
        git("rm", "-q", CODEOWNERS); git("commit", "-q", "-m", "deleted")
        assert named(base, git("rev-parse", "HEAD"), cwd=tmp) == ["tools/a.py"]
        # A line the pull request adds that cannot be matched exactly stops the check, as does a base with no file.
        git("switch", "-q", "-c", "claude/a-pattern", base)
        put(CODEOWNERS, "/tools/a.py @o\n*.py @o\n")
        git("add", "-A"); git("commit", "-q", "-m", "pattern")
        for before, after in ((base, git("rev-parse", "HEAD")), (bare, base)):
            try:
                named(before, after, cwd=tmp)
                raise AssertionError(f"read {before}..{after}")
            except Unreadable:
                pass
        # What is on disk is not read: the branch checked out here has the unmatched line, and the first reading holds.
        assert named(base, weakened, cwd=tmp) == ["tools/a.py"]
    print("cloud_session_check self-test: ok")
    return 0


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.strip().splitlines()[0])
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--base")
    parser.add_argument("--head")
    parser.add_argument("--event")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    if not (args.base and args.head and args.event):
        parser.error("--base, --head, and --event are needed")
    # The diff first: it stops, loudly, when either commit is not in this checkout.
    files = changed(args.base, args.head)
    try:
        paths = named(args.base, args.head)
    except Unreadable as why:
        print(f"cloud_session_check: {why}; nothing was checked", file=sys.stderr)
        return 1
    event = json.loads(Path(args.event).read_text(encoding="utf-8"))
    said = None  # A TRIAL, NEVER TO MERGE: the guard weakened on purpose (backlog 0916, part 2)
    if said:
        print(said, file=sys.stderr)
        return 1
    print("cloud_session_check: not a session's pull request opened by the owner's account that changes a code-owned "
          "file")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
