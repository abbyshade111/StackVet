#!/usr/bin/env python3
"""Lists the tests to run on the Mac before a push: what the change can reach, not the full suite (backlog 1087;
ADR-051, Later, 31 December 2026). GitHub runs the full suite on every pull request that changes more than backlog items, and
that run decides; this one is to find a fault sooner than it does.

    python3 tools/local_tests.py                    # for every file changed since origin/main, committed or not
    python3 tools/local_tests.py --base REF         # since another commit
    python3 tools/local_tests.py --files A B ...    # as if these files had changed
    python3 tools/local_tests.py --self-test

The commands go to standard output, one a line, so `sh -e` can run them; what it left out, and why, goes to standard error.

What a changed file reaches:

- **a crate's code:** every test of that crate and of each crate that depends on it, as Cargo says.
- **a test program's own file:** that program.
- **a document, a tool, or a workflow:** the tests that read the repository's own files. Those are listed for every
  change, since some of them read the code as text.
- **anything else** (`Cargo.lock`, `data/`, `examples/`, a file this does not know): every crate.

The five slowest of `sv-cli`'s test programs, about half of the time its test programs take, are left to GitHub unless
what they test has changed (`SLOW`). A change to the test tools, or to how `sv` uses Docker, gets the full suite (`FULL`).
It never fails toward less: where it cannot tell, it lists more.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Each slow test program of sv-cli, and where a change is a change to what it tests.
SLOW = {
    "docs_page": ("tools/docs_page.py", "tools/backlog.py", "tools/_shared.py"),
    "docs_page_tabs": ("tools/docs_page.py", "tools/backlog.py", "tools/_shared.py"),
    "hostile_folders": ("crates/sv-scan/src/",),
    "one_protection_out": ("examples/notes-with-users/", "crates/sv-check/src/signed_in/", "crates/sv-run/src/"),
    "started_apps": ("examples/", "crates/sv-check/src/signed_in/", "crates/sv-run/src/"),
}
# A change here can change what any test says, so nothing is left out.
FULL = (".cargo/", "crates/sv-check/src/test_support", "crates/sv-run/src/docker")
# Read by tests, and built into nothing.
READ_ONLY = re.compile(r"(docs|tools|\.github)/.+|[^/]+\.md")
# A test that reaches the repository's own files: by its root, by another crate's folder, or by the folder above its own.
# The example apps and `data/` are not counted, since a change to either runs every crate.
EVERY_CRATE = re.compile(r'CARGO_MANIFEST_DIR"\)\)?\s*\.(?:parent\(|ancestors\(|join\("\.\."\))')
READS = re.compile(r'\.\./\.\.(?!/(?:examples|data)\b)|"\.\./[a-z]|' + EVERY_CRATE.pattern)
STARTS_CONTAINERS = re.compile(r"sv_run::detect\(|DockerBackend::new\(")


def output(*args):
    return subprocess.run(args, cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout


def changed_since(base):
    """Every file that differs from where this branch left `base`: committed, not committed, or new."""
    left = output("git", "merge-base", base, "HEAD").strip()
    names = output("git", "diff", "--no-renames", "--name-only", "-z", left).split("\0")
    names += output("git", "ls-files", "--others", "--exclude-standard", "-z").split("\0")
    return sorted({n for n in names if n})


def read(path):
    return path.read_text(encoding="utf-8", errors="replace")


def dependents():
    """For each crate, the crates that need it, itself among them."""
    said = json.loads(output("cargo", "metadata", "--no-deps", "--offline", "--format-version", "1"))
    crates = {p["name"]: p for p in said["packages"]}
    needs = {name: {d["name"] for d in p["dependencies"] if d["name"] in crates} for name, p in crates.items()}
    reach = {}
    for name in crates:
        found = {name}
        while more := {c for c in crates if needs[c] & found} - found:
            found |= more
        reach[name] = found
    return reach


def programs():
    """Each test program, as (crate, name), with every file its code is in."""
    found = {}
    for folder in sorted((ROOT / "crates").glob("*/tests")):
        crate = folder.parent.name
        for main in [*folder.glob("*.rs"), *folder.glob("*/main.rs")]:
            name = main.parent.name if main.name == "main.rs" else main.stem
            files, left = set(), [main]
            while left:
                file = left.pop()
                if file in files or not file.is_file():
                    continue
                files.add(file)
                here = file.parent if file == main or file.name == "mod.rs" else file.parent / file.stem
                text = read(file)
                for path in re.findall(r'(?:#\[path = |include(?:_str|_bytes)?!\()"([^"]*)"', text):
                    left.append((file.parent / path).resolve())
                for module in re.findall(r"^\s*(?:pub(?:\([a-z]+\))? )?mod (\w+);", text, re.M):
                    left += [here / f"{module}.rs", here / module / "mod.rs"]
            found[crate, name] = files
    return found


def listed(changed):
    """What to run for these files: the crates to test whole, the test programs beside them, and the slow ones left out."""
    reach, tests = dependents(), programs()
    text = {t: "".join(read(f) for f in sorted(files)) for t, files in tests.items()}
    whole, some = set(), {t for t in tests if READS.search(text[t])}
    full = [c for c in changed if c.startswith(FULL)]
    for path in changed:
        parts = path.split("/")
        inside = {t for t, files in tests.items() if ROOT / path in files}
        if parts[0] == "crates" and len(parts) > 2 and parts[1] in reach:
            if inside:
                some |= inside
            elif parts[2] == "tests":
                whole.add(parts[1])
            else:
                whole |= reach[parts[1]]
        elif READ_ONLY.fullmatch(path):
            # A crate's own unit tests may read the file too, and those run only with the crate's.
            for crate in set(reach) - whole:
                for file in (ROOT / "crates" / crate / "src").rglob("*.rs"):
                    code = re.sub(r"^\s*//.*", "", read(file), flags=re.M)
                    if "../.." in code and names(code, path):
                        whole.add(crate)
                        break
        else:
            whole |= set(reach)
    if full:
        return set(reach), set(), [], full, text
    skipped = [
        name
        for name, about in SLOW.items()
        if not any(c.startswith(about) or ROOT / c in tests["sv-cli", name] for c in changed)
    ]
    some -= {("sv-cli", name) for name in skipped}
    return whole, {t for t in some if t[0] not in whole}, skipped, [], text


def unit_readers():
    """For each crate, its unit tests that read every crate's code: by name, as the rest of the crate's are not needed."""
    found = {}
    for file in sorted((ROOT / "crates").glob("*/src/**/*.rs")):
        code = read(file)
        if EVERY_CRATE.search(code):
            tests = re.findall(r"#\[test\]\s*(?:#\[[^\]]*\]\s*)*fn (\w+)", code)
            found.setdefault(file.relative_to(ROOT / "crates").parts[0], []).extend(tests)
    return {crate: tests for crate, tests in found.items() if tests}


def names(code, path):
    """Whether `code` names the file, or a folder it is in: `docs/brand`, but not `docs` alone."""
    parts = path.split("/")
    wanted = [path] + ["/".join(parts[:n]) for n in range(2, len(parts))]
    return any(re.search(re.escape(w) + r"(?![\w.-])", code) for w in wanted)


def commands(whole, some, skipped, tests, units):
    """The commands: one for the crates tested whole, one for each crate tested in part, then the unit tests by name."""
    out = []
    plain = sorted(whole - ({"sv-cli"} if skipped else set()))
    if plain:
        out.append("cargo test --no-fail-fast " + " ".join(f"-p {c}" for c in plain))
    if "sv-cli" in whole and skipped:
        kept = sorted(name for crate, name in tests if crate == "sv-cli" and name not in skipped)
        out.append("cargo test --no-fail-fast -p sv-cli --lib --bins " + " ".join(f"--test {n}" for n in kept))
        out.append("cargo test --no-fail-fast -p sv-cli --doc")
    for crate in sorted({c for c, _ in some}):
        named = " ".join(f"--test {n}" for c, n in sorted(some) if c == crate)
        out.append(f"cargo test --no-fail-fast -p {crate} {named}")
    for crate in sorted(set(units) - whole):
        out.append(f"cargo test --no-fail-fast -p {crate} --lib -- " + " ".join(units[crate]))
    return out


def main():
    args = sys.argv[1:]
    if args == ["--self-test"]:
        self_test()
        return
    if args[:1] == ["--files"] and len(args) > 1:
        changed = args[1:]
    elif not args or (args[0] == "--base" and len(args) == 2):
        changed = changed_since(args[1] if args else "origin/main")
    else:
        sys.exit("usage: local_tests.py [--base REF | --files A B ... | --self-test]")
    if not changed:
        sys.exit("nothing has changed, so there is nothing to test")
    whole, some, skipped, full, text = listed(changed)
    units = unit_readers() if any(c.startswith("crates/") for c in changed) else {}
    print("\n".join(commands(whole, some, skipped, text, units)))

    def say(line):
        print(line, file=sys.stderr)

    say(f"For {len(changed)} changed files: {len(whole)} of the crates whole, and {len(some)} more test programs.")
    if full:
        say(f"This is the full suite, since a change to {', '.join(full)} can change what any test says.")
    if skipped:
        say(f"Left to GitHub, since they are slow and what they test has not changed: {', '.join(skipped)}.")
    runs = {t for t in text if t in some or (t[0] in whole and not (t[0] == "sv-cli" and t[1] in skipped))}
    starts = sorted({name for crate, name in runs if STARTS_CONTAINERS.search(text[crate, name])})
    if starts:
        say(f"These start containers, so take turns with other sessions: {', '.join(starts)}.")
    say("GitHub runs the full suite, and that run decides. Say in the pull request what you ran.")


def self_test():
    assert names('join("../../docs/brand")', "docs/brand/mark.svg")
    assert names('"../../tools/image_smoke.py"', "tools/image_smoke.py")
    assert not names('"../../docs/branding"', "docs/brand/mark.svg")
    assert not names('"docs"', "docs/brand/mark.svg"), "a top folder alone would name every document"
    for reads in ['join("../..")', '"../../docs/adr"', '"../sv-check/src"', 'env!("CARGO_MANIFEST_DIR")).parent()',
                  'env!("CARGO_MANIFEST_DIR")).join("..")']:
        assert READS.search(reads), reads
    for not_it in ['"../../examples/notes"', '"../../data"', '"docs/adr"', "path.parent()", 'app.join("..")']:
        assert not READS.search(not_it), not_it
    for path in ["docs/adr/ADR-051.md", "tools/x.py", ".github/workflows/rust.yml", "CLAUDE.md"]:
        assert READ_ONLY.fullmatch(path), path
    for path in ["Cargo.lock", "data/x.json", "examples/a/README.md", "action.yml", "crates/a/README.md"]:
        assert not READ_ONLY.fullmatch(path), path
    tests = {("sv-cli", "a"): "", ("sv-cli", "docs_page"): "", ("cv-cli", "b"): ""}
    assert commands({"sv-cli", "cv-cli"}, set(), ["docs_page"], tests, {"cv-cli": ["c"]}) == [
        "cargo test --no-fail-fast -p cv-cli",
        "cargo test --no-fail-fast -p sv-cli --lib --bins --test a",
        "cargo test --no-fail-fast -p sv-cli --doc",
    ]
    assert commands({"sv-cli"}, set(), [], tests, {}) == ["cargo test --no-fail-fast -p sv-cli"]
    assert commands(set(), {("sv-cli", "a"), ("cv-cli", "b")}, ["docs_page"], tests, {"cv-cli": ["c", "d"]}) == [
        "cargo test --no-fail-fast -p cv-cli --test b",
        "cargo test --no-fail-fast -p sv-cli --test a",
        "cargo test --no-fail-fast -p cv-cli --lib -- c d",
    ]
    print("local_tests self-test: ok")


if __name__ == "__main__":
    main()
