#!/usr/bin/env python3
"""Says, for each commit that reached `main`, whether the real "Decision records" check judged it (backlog 0927).

The ruleset on `main` requires a check named "Decision records", and to GitHub that is only a name. The real one is
`.github/workflows/decision-records.yml`, started by `pull_request_target`, which runs `main`'s copy of the scripts.
GitHub starts it only while a policy in the repository's settings allows that trigger. While it does not, a pull
request that adds a workflow with a job of the same name passes the required check without the real one ever running:
tried on 25 December 2026, and GitHub counted it (backlog 0918; ADR-158, Later, 25 December 2026).

Nothing in the repository can stop that, so this looks afterwards. For each commit on `main` it finds the pull
request's commit that was merged, reads every check named "Decision records" on it, and asks GitHub which workflow
file and which trigger each came from. The commit was judged when the newest of the real workflow's checks passed.
Anything else is said, and fails the run: no real check, a real check that did not pass, or a commit that is not a
pull request's merge commit at all. What cannot be read is never a pass.

`.github/workflows/merge-judged.yml` runs it on every push to `main`, so a failure shows as a red mark on `main`'s
newest commit within a minute or two. It cannot undo the merge.

What it does not do. It runs from the commit that was pushed, so a pull request that gets through can change or
remove this script, or the workflow that runs it, in the same merge; the watch is then simply gone, and nothing here
says so. And it finds a stand-in only after it is in `main`.

It opens connections to api.github.com only, read-only. It is a tool for this repository's upkeep, not part of `sv`,
whose fence (docs/ARCHITECTURE.md) is unchanged. A token, when one is given in GITHUB_TOKEN, is sent to GitHub and
never printed.

    python3 -I tools/merge_judged.py --before SHA --after SHA   # as the workflow runs it: what a push brought
    python3 -I tools/merge_judged.py --last 20                  # the newest twenty commits on `main`
    python3 -I tools/merge_judged.py --head SHA                 # one pull request's commit, as if it were merged
    python3 -I tools/merge_judged.py --self-test
"""

import argparse
import json
import os
import re
import sys
import urllib.error
import urllib.parse
import urllib.request

API = "https://api.github.com/"
REPO = "abbyshade111/StackVet"
CHECK = "Decision records"
WORKFLOW = ".github/workflows/decision-records.yml"
EVENT = "pull_request_target"
# The most commits one run walks back. A push to `main` brings one merge commit; this only bounds a mistake.
MOST = 100
RUN_ID = re.compile(r"/actions/runs/(\d+)(?:/|$)")


class Unreadable(Exception):
    """GitHub could not be read, or did not say what was asked: never a pass."""


def fetch(path):
    request = urllib.request.Request(API + path, headers={"Accept": "application/vnd.github+json"})
    token = os.environ.get("GITHUB_TOKEN")
    if token:
        request.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(request, timeout=30) as answer:
            return json.load(answer)
    except (urllib.error.URLError, OSError, ValueError) as error:
        raise Unreadable(f"{path}: {error.__class__.__name__}: {error}") from error


def run_of(check):
    """The number of the workflow run a check came from, or None when it came from somewhere else."""
    if ((check.get("app") or {}).get("slug")) != "github-actions":
        return None
    found = RUN_ID.search(check.get("details_url") or "")
    return found.group(1) if found else None


def is_real(run, head):
    """Whether a workflow run is the real check's, for this commit: the file, the trigger, and the commit all match."""
    path = (run.get("path") or "").split("@")[0]
    return path == WORKFLOW and run.get("event") == EVENT and run.get("head_sha") == head


def verdict(head, checks, runs):
    """None when the real check's newest run passed on `head`; otherwise a line a person reads.

    `checks` are the checks on the commit; `runs` maps a run's number to the run, for those that could be looked up.
    """
    named = [c for c in checks if c.get("name") == CHECK]
    real, others = [], []
    for check in named:
        run = runs.get(run_of(check))
        if run is not None and is_real(run, head):
            real.append(check)
        elif run is not None:
            others.append(f"`{(run.get('path') or '?').split('@')[0]}` started by `{run.get('event')}`")
        else:
            others.append("something that is not a workflow run")
    also = f" A check of that name did come from {', '.join(sorted(set(others)))}." if others else ""
    if not real:
        return (
            f'no "{CHECK}" check from `{WORKFLOW}` started by `{EVENT}` is on the merged commit {head[:8]}, so the '
            f"real check never judged it.{also}"
        )
    newest = max(real, key=lambda c: c.get("started_at") or c.get("completed_at") or "")
    if newest.get("conclusion") != "success":
        return (
            f'the newest real "{CHECK}" check on the merged commit {head[:8]} ended as '
            f"{newest.get('conclusion') or newest.get('status')}, not as a pass.{also}"
        )
    return None


def judge_head(head, fetch=fetch):
    """The verdict for one pull request's commit, reading its checks and their runs from GitHub."""
    name = urllib.parse.quote(CHECK)
    answer = fetch(f"repos/{REPO}/commits/{head}/check-runs?check_name={name}&filter=all&per_page=100")
    checks = answer.get("check_runs")
    if checks is None or answer.get("total_count", 0) > len(checks):
        raise Unreadable(f"the checks on {head[:8]} were not all listed")
    runs = {}
    for number in {run_of(c) for c in checks} - {None}:
        runs[number] = fetch(f"repos/{REPO}/actions/runs/{number}")
    return verdict(head, checks, runs)


def judge_commit(sha, parents, fetch=fetch):
    """The verdict for one commit on `main`: a pull request's merge commit has two parents, the second the merged one."""
    if len(parents) != 2:
        return f"it has {len(parents)} parent(s), so it is not a pull request's merge commit: no check judged it"
    return judge_head(parents[1], fetch)


def walk(after, before, most, fetch=fetch):
    """The commits on `main`'s own line from `after` back to, and not including, `before`: (sha, parents) each."""
    out, sha = [], after
    while sha and sha != before and len(out) < most:
        commit = fetch(f"repos/{REPO}/commits/{sha}")
        parents = [p["sha"] for p in commit.get("parents") or []]
        out.append((commit["sha"], parents))
        sha = parents[0] if parents else None
    if before and sha != before:
        raise Unreadable(f"{before[:8]} was not reached within {most} commits back from {after[:8]}")
    return out


def report(lines, bad):
    text = "\n".join(["# Which check judged what reached `main`", ""] + lines) + "\n"
    print(text, end="")
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as out:
            out.write(text)
    return 1 if bad else 0


def run(args, fetch=fetch):
    lines, bad = [], False
    try:
        if args.head:
            said = judge_head(args.head, fetch)
            lines.append(f"- {args.head[:8]}: {said or 'the real check passed on it'}")
            return report(lines, said is not None)
        if args.before:
            commits = walk(args.after, args.before, MOST, fetch)
        else:
            commits = walk(args.after or "main", None, args.last, fetch)
        if not commits:
            lines.append("No commit to read.")
        for sha, parents in commits:
            said = judge_commit(sha, parents, fetch)
            bad = bad or said is not None
            lines.append(f"- {sha[:8]}: {said or 'judged by the real check, which passed'}")
    except Unreadable as error:
        lines.append(f"- Could not be read, so nothing is said to have passed: {error}")
        bad = True
    if bad:
        lines += ["", f"See `tools/merge_judged.py` and ADR-158 (Later, 25 December 2026). In Settings, Actions, "
                  f"Policies, `{EVENT}` has to be allowed for `{WORKFLOW}`."]
    return report(lines, bad)


def self_test():
    head = "a" * 40

    def check(run, conclusion="success", started="2026-12-25T13:00:00Z", slug="github-actions", name=CHECK):
        return {"name": name, "conclusion": conclusion, "started_at": started, "app": {"slug": slug},
                "details_url": f"https://github.com/{REPO}/actions/runs/{run}/job/9"}

    real = {"path": WORKFLOW, "event": EVENT, "head_sha": head}
    stand_in = {"path": ".github/workflows/trial-second-check.yml", "event": "pull_request", "head_sha": head}
    runs = {"1": real, "2": stand_in, "3": real}

    # The real check passed: judged, with or without another check of the same name beside it.
    assert verdict(head, [check(1)], runs) is None
    assert verdict(head, [check(1), check(2)], runs) is None
    # Only a stand-in: not judged, and the stand-in's file and trigger are named.
    said = verdict(head, [check(2)], runs)
    assert said and "never judged it" in said and "trial-second-check.yml" in said and "`pull_request`" in said, said
    # No check of that name at all, or only one of another name: not judged.
    assert "never judged it" in verdict(head, [], runs)
    assert "never judged it" in verdict(head, [check(1, name="test")], runs)
    # The real check failed or was canceled, with a stand-in passing: not judged.
    for ended in ("failure", "cancelled", None):
        said = verdict(head, [check(1, conclusion=ended), check(2)], runs)
        assert said and "not as a pass" in said, (ended, said)
    # Of two real runs the newer counts, whatever order they are listed in.
    old_pass, new_fail = check(1, started="2026-12-25T13:00:00Z"), check(3, "failure", "2026-12-25T14:00:00Z")
    old_fail, new_pass = check(1, "failure", "2026-12-25T13:00:00Z"), check(3, started="2026-12-25T14:00:00Z")
    for listed in ([old_pass, new_fail], [new_fail, old_pass]):
        assert "not as a pass" in verdict(head, listed, runs)
    for listed in ([old_fail, new_pass], [new_pass, old_fail]):
        assert verdict(head, listed, runs) is None
    # The right file started by the old trigger, the right trigger from another file, a run for another commit, a
    # check from another app, and a run that could not be looked up are none of them the real check.
    for wrong in (dict(real, event="pull_request"), dict(real, path=".github/workflows/other.yml"),
                  dict(real, head_sha="b" * 40)):
        assert "never judged it" in verdict(head, [check(1)], {"1": wrong}), wrong
    assert "never judged it" in verdict(head, [check(1, slug="another-app")], runs)
    assert "never judged it" in verdict(head, [check(1)], {})
    # GitHub sometimes writes the file with the branch after it.
    assert verdict(head, [check(1)], {"1": dict(real, path=WORKFLOW + "@refs/heads/main")}) is None

    # A commit that is not a merge commit was judged by nothing, and GitHub is not asked.
    def never(path):
        raise AssertionError(path)

    for parents in ([], ["p"], ["p", "q", "r"]):
        assert "not a pull request's merge commit" in judge_commit("c" * 40, parents, never)

    # Read through the functions that ask GitHub, with GitHub played by a table.
    def github(table):
        def answer(path):
            if path not in table:
                raise Unreadable(path)
            return table[path]
        return answer

    listing = f"repos/{REPO}/commits/{head}/check-runs?check_name=Decision%20records&filter=all&per_page=100"
    table = {listing: {"total_count": 1, "check_runs": [check(1)]}, f"repos/{REPO}/actions/runs/1": real}
    assert judge_commit("c" * 40, ["p" * 40, head], github(table)) is None
    table[listing] = {"total_count": 1, "check_runs": [check(2)]}
    table[f"repos/{REPO}/actions/runs/2"] = stand_in
    assert "never judged it" in judge_commit("c" * 40, ["p" * 40, head], github(table))
    # A listing cut short, or a run that cannot be read, is unreadable, never a pass.
    for broken in ({listing: {"total_count": 2, "check_runs": [check(1)]}, f"repos/{REPO}/actions/runs/1": real},
                   {listing: {"total_count": 1, "check_runs": [check(1)]}}, {}):
        try:
            judge_head(head, github(broken))
        except Unreadable:
            pass
        else:
            raise AssertionError(broken)

    # The walk follows `main`'s own line, first parent to first parent, and stops before `before`.
    line = {f"repos/{REPO}/commits/m3": {"sha": "m3", "parents": [{"sha": "m2"}, {"sha": "h3"}]},
            f"repos/{REPO}/commits/m2": {"sha": "m2", "parents": [{"sha": "m1"}, {"sha": "h2"}]},
            f"repos/{REPO}/commits/m1": {"sha": "m1", "parents": []}}
    assert walk("m3", "m1", MOST, github(line)) == [("m3", ["m2", "h3"]), ("m2", ["m1", "h2"])]
    assert walk("m3", None, 1, github(line)) == [("m3", ["m2", "h3"])]
    assert walk("m1", "m1", MOST, github(line)) == []
    for after, before, most in (("m3", "gone", MOST), ("m3", "m1", 1)):
        try:
            walk(after, before, most, github(line))
        except Unreadable:
            pass
        else:
            raise AssertionError((after, before, most))

    # The whole run: a stand-in or something unreadable ends as 1, and a judged merge as 0. Nothing is printed twice.
    class Args:
        head, before, after, last = None, "m2", "m3", 20

    env, os.environ["GITHUB_STEP_SUMMARY"] = os.environ.get("GITHUB_STEP_SUMMARY"), ""
    out, sys.stdout = sys.stdout, open(os.devnull, "w", encoding="utf-8")
    try:
        whole = dict(line)
        h3 = f"repos/{REPO}/commits/h3/check-runs?check_name=Decision%20records&filter=all&per_page=100"
        whole[h3] = {"total_count": 1, "check_runs": [check(1)]}
        whole[f"repos/{REPO}/actions/runs/1"] = dict(real, head_sha="h3")
        assert run(Args, github(whole)) == 0
        whole[f"repos/{REPO}/actions/runs/1"] = dict(stand_in, head_sha="h3")
        assert run(Args, github(whole)) == 1
        assert run(Args, github(line)) == 1
        # Two commits in one push, the newer brought by a stand-in and the older judged: the run still ends as 1.
        Args.before = "m1"
        h2 = f"repos/{REPO}/commits/h2/check-runs?check_name=Decision%20records&filter=all&per_page=100"
        whole[h2] = {"total_count": 1, "check_runs": [check(4)]}
        whole[f"repos/{REPO}/actions/runs/4"] = dict(real, head_sha="h2")
        assert run(Args, github(whole)) == 1
        whole[f"repos/{REPO}/actions/runs/1"] = dict(real, head_sha="h3")
        assert run(Args, github(whole)) == 0
    finally:
        sys.stdout.close()
        sys.stdout = out
        if env is None:
            del os.environ["GITHUB_STEP_SUMMARY"]
        else:
            os.environ["GITHUB_STEP_SUMMARY"] = env
    print("merge_judged self-test: ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--before", help="the commit `main` was at before the push")
    parser.add_argument("--after", help="the commit `main` is at now (default: main)")
    parser.add_argument("--last", type=int, default=20, help="without --before: how many commits back to read")
    parser.add_argument("--head", help="judge one pull request's commit, as if it were merged")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if args.before and set(args.before) == {"0"}:
        parser.error("--before is all zeros: there is no earlier commit to stop at")
    if args.before and not args.after:
        parser.error("--before needs --after")
    return run(args)


if __name__ == "__main__":
    sys.exit(main())
