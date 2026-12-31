#!/usr/bin/env python3
"""Changes one entry at a time in the rule data and lists the changes no test notices (docs/adr/ADR-191.md).

The weekly run of changed lines (ADR-170) changes Rust only. Much of what `sv` and `cv` decide is in `data/`, and an
entry gone from there is invisible to it. This tries:

    data/ast-rules.json        each rule taken out, and each rule taken out for one language
    data/config-defaults.json  each default taken out, and each with its `safe` turned round

It works on a copy of the files git tracks here, in the system's temporary folder, never on the checked-in ones, so a
run stopped halfway leaves `data/` as it was. The copy has a build folder of its own (`--build`, or inside the copy).

    python3 tools/rule_data_breaks.py                          # everything: about an hour and a half on a Mac
    python3 tools/rule_data_breaks.py --file config-defaults   # one file
    python3 tools/rule_data_breaks.py --kind rule              # one kind of change: rule, language, default, flip
    python3 tools/rule_data_breaks.py --only ast.csrf          # the entries whose name holds this; may be repeated
    python3 tools/rule_data_breaks.py --out list.json          # what each change turned red, as JSON
    python3 tools/rule_data_breaks.py --list                   # the changes, without trying them
    python3 tools/rule_data_breaks.py --self-test

A change nothing noticed means a test is missing, not that the rule is wrong. The list is a report: the script ends with
0 whatever is on it, and with 2 when it could not do its work.
"""

import argparse
import copy
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _shared import write_text  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent

# What to run for each file: the quick tests first, and the later ones only for what those did not notice.
AST_TESTS = ["ast_rule_schema", "citations", "clean_coverage", "clean_rust_dynamic_code", "clean_rust_macros",
             "own_output", "rust_example", "stack_guidance"]
FILES = {
    "ast-rules": {
        "path": "data/ast-rules.json",
        "steps": [
            ["-p", "sv-check", "--lib", "--", "ast::"],
            ["-p", "sv-check", *[w for t in AST_TESTS for w in ("--test", t)], "--no-fail-fast"],
        ],
    },
    "config-defaults": {
        "path": "data/config-defaults.json",
        "steps": [["-p", "cv-rules", "--no-fail-fast"]],
    },
}


# The tests that ask only whether an entry is there. One that is noticed by nothing else could stop working unseen.
LISTS = {
    "every_real_rule_is_taught_every_language_it_meets_here",  # No rule is without a language `sv` reads.
    "every_language_the_rule_reads_is_one_its_findings_are_listed_apart_in",  # One rule's languages, against a list.
    "every_default_names_its_source",  # The names ConfigVet's rules ask for are in its table, each with a source.
}


class Stop(Exception):
    """The script cannot do its work, so it says why instead of giving a list."""


def without_language(rule, language):
    """The rule with everything it holds for one language gone: its query, and each field, at any depth, that goes by
    language. With the query alone gone the loader refuses the whole file, for a pattern kept for a language the rule
    lacks. `jsxQuery` is added to the query for TypeScript, so it goes with that one."""
    languages = set(rule["queries"])

    def less(v):
        if isinstance(v, list):
            return [less(x) for x in v]
        if isinstance(v, dict):
            return {k: less(w) for k, w in v.items() if not (k == language and set(v) <= languages)}
        return v

    return {k: less(v) for k, v in rule.items() if not (k == "jsxQuery" and language == "typescript")}


def changes(name, data):
    """Every change to try in one file: its kind, its name, and the file as it would then be."""
    if name == "ast-rules":
        for i, rule in enumerate(data["rules"]):
            new = copy.deepcopy(data)
            del new["rules"][i]
            yield "rule", rule["id"], new
        for i, rule in enumerate(data["rules"]):
            # A rule for one language alone is the change above.
            for language in rule["queries"] if len(rule["queries"]) > 1 else []:
                new = copy.deepcopy(data)
                new["rules"][i] = without_language(rule, language)
                yield "language", f"{rule['id']} for {language}", new
    else:
        for i, default in enumerate(data["defaults"]):
            new = copy.deepcopy(data)
            del new["defaults"][i]
            yield "default", default["id"], new
        for i, default in enumerate(data["defaults"]):
            new = copy.deepcopy(data)
            new["defaults"][i]["safe"] = not default["safe"]
            yield "flip", f"{default['id']} called {'safe' if new['defaults'][i]['safe'] else 'unsafe'}", new


def read_run(code, text):
    """What one `cargo test` said: how many tests ran, and which failed. A run that tested nothing, a build that
    failed among them, is never read as a change noticed."""
    results = re.findall(r"^test result: .*? (\d+) passed; (\d+) failed", text, re.M)
    ran = sum(int(p) + int(f) for p, f in results)
    failed = set()
    for block in re.findall(r"^failures:\n((?:    \S.*\n)+)", text, re.M):
        failed.update(line.strip() for line in block.splitlines())
    if not ran:
        raise Stop("no test ran, so nothing was learned. The end of what cargo said:\n" + text[-1500:])
    if (code != 0) != bool(failed) or len(failed) > ran:
        raise Stop(f"cargo ended with {code} and {len(failed)} tests named as failed; the end of what it said:\n"
                   + text[-1500:])
    return ran, failed


def try_all(name, data, write, run, steps, wanted, say):
    """Tries every change `wanted` of one file. `write` puts a text in the copy, and `run` runs one step there."""
    before = json.dumps(data)
    write(before)
    ran = []
    for step in steps:
        count, failed = run(step)
        if failed:
            raise Stop(f"{name}: these fail with nothing changed, so a change could not be told: {sorted(failed)[:5]}")
        ran.append(count)
    # The control: with the file ruined, tests must fail, or they are not reading the copy.
    write("{")
    ruined = []
    for step in steps:
        _, failed = run(step)
        if not failed:
            raise Stop(f"{name}: a ruined file turned nothing red in {' '.join(step)}, so those tests do not read it")
        ruined.append(failed)
    out = []
    for kind, what, new in changes(name, data):
        if not wanted(kind, what):
            continue
        write(json.dumps(new))
        found, refused = set(), False
        for at, step in enumerate(steps):
            count, failed = run(step)
            if count != ran[at]:
                raise Stop(f"{what}: {count} tests ran where {ran[at]} did before")
            if failed:
                found, refused = failed, failed >= ruined[at]
                break
        out.append({"file": name, "kind": kind, "change": what, "refused": refused, "failed": sorted(found)})
        say(f"{'refused' if refused else 'noticed' if found else 'MISSED ':7}  {kind:8}  {what}  ({len(found)} red)")
    write(before)
    return out


def by_a_list_only(rows):
    """The changes noticed by nothing but a test in `LISTS`: the entry was missed from a list, and what it does by nobody."""
    return [r for r in rows if r["failed"] and not r["refused"]
            and all(t.rsplit("::", 1)[-1] in LISTS for t in r["failed"])]


def summary(rows):
    missed = [r for r in rows if not r["failed"]]
    refused = [r for r in rows if r["refused"]]
    listed = by_a_list_only(rows)
    lines = [f"{len(rows)} changes tried: {len(rows) - len(missed) - len(refused)} noticed "
             f"({len(listed)} only by a list), {len(missed)} missed, "
             f"{len(refused)} the file is refused without"]
    for title, some in [("Missed: no test went red", missed),
                        ("Noticed only by a test that the entry is on a list; no test shows what it does", listed),
                        ("The whole file is refused, so nothing is said about the entry itself", refused)]:
        if some:
            lines += ["", f"{title}:"] + [f"  {r['kind']:8}  {r['change']}" for r in some]
    return "\n".join(lines)


def copy_tree(to):
    names = subprocess.run(["git", "-C", str(ROOT), "ls-files", "-z"], capture_output=True, check=True).stdout
    for name in filter(None, names.decode().split("\0")):
        here = ROOT / name
        if not (here.is_symlink() or here.is_file()):
            continue  # Taken out here and not yet committed.
        (to / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(here, to / name, follow_symlinks=False)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--file", choices=sorted(FILES))
    p.add_argument("--kind", choices=["rule", "language", "default", "flip"])
    p.add_argument("--only", action="append", default=[])
    p.add_argument("--build", type=Path)
    p.add_argument("--out", type=Path)
    p.add_argument("--list", action="store_true")
    p.add_argument("--self-test", action="store_true")
    a = p.parse_args()
    if a.self_test:
        return self_test()

    def wanted(kind, what):
        return a.kind in (None, kind) and (not a.only or any(o in what for o in a.only))

    todo = {n: json.loads((ROOT / f["path"]).read_text(encoding="utf-8"))
            for n, f in FILES.items() if a.file in (None, n)}
    todo = {n: d for n, d in todo.items() if any(wanted(k, w) for k, w, _ in changes(n, d))}
    if not todo:
        raise Stop("no entry has that name or kind")
    if a.list:
        for n, d in todo.items():
            for kind, what, _ in changes(n, d):
                if wanted(kind, what):
                    print(f"{kind:8}  {what}")
        return 0
    rows = []
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(2))  # So that a run told to stop takes its copy away.
    with tempfile.TemporaryDirectory(prefix="rule-data-breaks-") as made:
        tree = Path(made).resolve() / "copy"
        copy_tree(tree)
        env = {k: v for k, v in os.environ.items() if k != "SV_DATA_DIR"}
        env["CARGO_TARGET_DIR"] = str((a.build or tree / "target").resolve())

        def run(step, limit=1800):
            try:
                done = subprocess.run(["cargo", "test", "--locked", *step], cwd=tree, env=env, encoding="utf-8",
                                      stdout=subprocess.PIPE, stderr=subprocess.STDOUT, errors="replace",
                                      timeout=limit)
            except subprocess.TimeoutExpired:
                raise Stop(f"cargo test {' '.join(step)} was still going after {limit} seconds") from None
            return read_run(done.returncode, done.stdout)

        for n, d in todo.items():
            started = time.time()
            rows += try_all(n, d, lambda text, at=tree / FILES[n]["path"]: write_text(at, text), run, FILES[n]["steps"], wanted,
                            lambda line: print(line, flush=True))
            print(f"{n}: {time.time() - started:.0f} seconds\n", flush=True)
    if a.out:
        write_text(a.out, json.dumps(rows, indent=1) + "\n")
    print(summary(rows))
    return 0


def self_test():
    ok = "running 3 tests\ntest result: ok. 3 passed; 0 failed; 0 ignored\n"
    red = ("test a ... FAILED\n\nfailures:\n\n---- a stdout ----\nboom\n\nfailures:\n    a\n    b::c\n\n"
           "test result: FAILED. 1 passed; 2 failed; 0 ignored\n")
    assert read_run(0, ok) == (3, set())
    assert read_run(101, red) == (3, {"a", "b::c"})
    for code, text in [(101, "error[E0425]: cannot find value\n"), (0, "Finished\n"),
                       (0, "test result: ok. 0 passed; 0 failed;\n"), (101, ok), (0, red)]:
        try:
            read_run(code, text)
        except Stop:
            continue
        raise AssertionError(f"read as a run: {code} {text!r}")

    rules = {"rules": [{"id": "one", "queries": {"python": "q", "ruby": "q"}}, {"id": "two", "queries": {"go": "q"}}]}
    assert [(k, w) for k, w, _ in changes("ast-rules", rules)] == [
        ("rule", "one"), ("rule", "two"), ("language", "one for python"), ("language", "one for ruby")]
    other = {"go": 1, "x": 2}  # Not by language: it has a key that is none.
    rule = {"id": "r", "queries": {"go": "q", "c": "q"}, "functionPatterns": {"go": ["f"]}, "other": other}
    assert without_language(rule, "go") == {
        "id": "r", "queries": {"c": "q"}, "functionPatterns": {}, "other": other}
    rule = {"queries": {"typescript": "q", "c": "q"}, "jsxQuery": "j", "alsoCites": [{"patterns": {"typescript": "p"}}]}
    assert without_language(rule, "typescript") == {"queries": {"c": "q"}, "alsoCites": [{"patterns": {}}]}
    assert without_language(rule, "c")["jsxQuery"] == "j"
    defaults = {"defaults": [{"id": "d", "safe": False}]}
    assert [(k, w, n["defaults"]) for k, w, n in changes("config-defaults", defaults)] == [
        ("default", "d", []), ("flip", "d called safe", [{"id": "d", "safe": True}])]

    # A stand-in for the tests: one looks for rule one, one for its Python, and the file must be JSON.
    now, everything = [""], {"has one", "has python", "other"}

    def run(step, blind=False, red=False, fewer=False):
        if red:
            return 3, {"other"}
        try:
            got = {r["id"]: r["queries"] for r in json.loads(now[0])["rules"]}
        except ValueError:
            return 3, set() if blind else everything
        failed = set() if "one" in got else {"has one"}
        if "python" not in got.get("one", {}):
            failed.add("has python")
        return 2 if fewer and len(got) < 2 else 3, failed

    def go(**how):
        return try_all("ast-rules", rules, lambda t: now.__setitem__(0, t), lambda s: run(s, **how), [["x"]],
                       lambda k, w: True, lambda line: None)

    rows = go()
    assert [r["change"] for r in rows if not r["failed"]] == ["two", "one for ruby"], rows
    assert not any(r["refused"] for r in rows)
    assert json.loads(now[0]) == rules, "the copy is put back"
    assert "4 changes tried: 2 noticed (0 only by a list), 2 missed, 0" in summary(rows)
    for how, says in [("red", "with nothing changed"), ("blind", "do not read it"), ("fewer", "tests ran where")]:
        try:
            go(**{how: True})
        except Stop as stop:
            assert says in str(stop), stop
        else:
            raise AssertionError(f"{how} was not turned away")
    # A change the loader refuses outright turns red what a ruined file does.
    everything = {"has one", "has python"}
    assert [r["change"] for r in go() if r["refused"]] == ["one"]

    one = sorted(LISTS)[0]
    some = [{"kind": "rule", "change": str(i), "refused": i == 3, "failed": f}
            for i, f in enumerate([["a::" + one], ["a::" + one, "own"], [], [one]])]
    assert [r["change"] for r in by_a_list_only(some)] == ["0"]
    # A test in `LISTS` that was given another name would count as showing what an entry does.
    code = "".join(f.read_text(encoding="utf-8") for f in (ROOT / "crates").rglob("*.rs"))
    assert not [t for t in LISTS if f"fn {t}()" not in code], "a test named in LISTS is gone"
    print("rule_data_breaks: self-test passed")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Stop as stop:
        print(f"rule_data_breaks: {stop}", file=sys.stderr)
        sys.exit(2)
