#!/usr/bin/env python3
"""Makes `data/popular-packages.json`, the well-known package names `sv` compares an app's own with (ADR-186).

    python3 -I tools/popular_packages.py                               # make it again from the versions it names
    python3 -I tools/popular_packages.py --npm 1.15.0 --guarddog 3.3.0 # move to newer ones
    python3 -I tools/popular_packages.py --self-test

`sv` asks about a package whose name is one letter from a well-known one. A package that became well known after this
list was made is asked about too, so make the list again now and then.

npm's names are the package `npm-high-impact`, by Titus Wormer (MIT). Python's are the copy inside Datadog's GuardDog
on PyPI (Apache License 2.0), which GuardDog's own code says it takes from https://hugovk.github.io/top-pypi-packages.
Both are kept in their order, best known first, and nothing else is changed.

This is maintenance of the repository's own data, run by whoever runs it: `sv` itself fetches nothing. Only the two
registries are asked, each file is checked against the hash its registry gives, and nothing in either package is run:
both are opened as archives and one file is read out of each.
"""

import argparse
import base64
import datetime
import gzip
import hashlib
import io
import json
import os
import re
import sys
import tarfile
import urllib.request
import zipfile
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _shared import write_text  # noqa: E402  (tools/_shared.py)

OUT = Path(__file__).resolve().parent.parent / "data" / "popular-packages.json"
ABOUT = (
    "The best-known packages of two registries, best known first. sv asks about a package whose name is one letter "
    "from one of these and is not here itself (ADR-186). Made by tools/popular_packages.py; not edited by hand. A name "
    "here is well known, which is not to say that it is safe."
)
VERSION = re.compile(r"\d+(\.\d+)*")
NPM_NAME = re.compile(r"(@[A-Za-z0-9._~-]+/)?[A-Za-z0-9._~!'()*-]+")
PYTHON_NAME = re.compile(r"[A-Za-z0-9]([A-Za-z0-9._-]*[A-Za-z0-9])?")
FEWEST = 5_000


def get(address: str) -> bytes:
    asked = urllib.request.Request(address, headers={"User-Agent": "StackVet-sv-repository-maintenance"})
    with urllib.request.urlopen(asked, timeout=60) as answer:
        return answer.read()


def held(names: list, shape: re.Pattern, what: str) -> list:
    """`names`, once each is seen to be a name and the list to be about the size it should be."""
    odd = [n for n in names if not isinstance(n, str) or not shape.fullmatch(n)]
    if odd:
        sys.exit(f"{what}: {len(odd)} entries are not package names, the first of them {odd[0]!r}. Nothing was written.")
    if len(names) < FEWEST:
        sys.exit(f"{what}: only {len(names)} names, and sv compares with the first {FEWEST}. Nothing was written.")
    if len(set(names)) != len(names):
        sys.exit(f"{what}: a name is there twice. Nothing was written.")
    return names


def names_in_js(text: str) -> list:
    """The strings of `export const top = [ 'a', 'b' ]`, one on each line, read as text and never run."""
    lines = [line.strip() for line in text.splitlines()]
    start = next(i for i, line in enumerate(lines) if line.endswith("= ["))
    out = []
    for line in lines[start + 1 :]:
        if line.startswith("]"):
            return out
        found = re.fullmatch(r"'([^'\\]*)',?", line) or re.fullmatch(r'"([^"\\]*)",?', line)
        if not found:
            sys.exit(f"npm-high-impact: a line is not a name: {line[:80]!r}. Nothing was written.")
        out.append(found.group(1))
    sys.exit("npm-high-impact: the list has no end. Nothing was written.")


def npm(version: str) -> dict:
    record = json.loads(get("https://registry.npmjs.org/npm-high-impact"))
    release = record["versions"][version]
    archive = get(release["dist"]["tarball"])
    kind, _, wanted = release["dist"]["integrity"].partition("-")
    if kind != "sha512" or base64.b64encode(hashlib.sha512(archive).digest()).decode() != wanted:
        sys.exit("npm-high-impact: the file is not the one the registry names. Nothing was written.")
    with tarfile.TarFile(fileobj=io.BytesIO(gzip.decompress(archive))) as box:
        text = box.extractfile("package/lib/top.js").read().decode()
        license_text = box.extractfile("package/license").read().decode()
    if release.get("license") != "MIT":
        sys.exit(f"npm-high-impact: its license is now {release.get('license')!r}. Read it first.")
    return {
        "source": f"npm-high-impact {version}, https://www.npmjs.com/package/npm-high-impact",
        "license": "MIT",
        "notice": license_text.strip(),
        "as_of": record["time"][version][:10],
        "names": held(names_in_js(text), NPM_NAME, "npm-high-impact"),
    }


def python(version: str) -> dict:
    record = json.loads(get(f"https://pypi.org/pypi/guarddog/{version}/json"))
    wheel = next(u for u in record["urls"] if u["filename"].endswith(".whl"))
    archive = get(wheel["url"])
    if hashlib.sha256(archive).hexdigest() != wheel["digests"]["sha256"]:
        sys.exit("GuardDog: the file is not the one PyPI names. Nothing was written.")
    if "Apache" not in f"{record['info'].get('license')} {record['info'].get('license_expression')}":
        sys.exit("GuardDog: its license is no longer the Apache one. Read it first.")
    with zipfile.ZipFile(io.BytesIO(archive)) as box:
        listed = json.loads(box.read("guarddog/analyzer/metadata/resources/top_pypi_packages.json"))
        notice = next(n for n in box.namelist() if n.endswith("licenses/NOTICE"))
        notice_text = box.read(notice).decode()
    made = datetime.datetime.fromtimestamp(listed["downloaded_timestamp"], datetime.timezone.utc)
    return {
        "source": f"GuardDog {version}, https://pypi.org/project/guarddog, its file top_pypi_packages.json",
        "license": "Apache-2.0, https://www.apache.org/licenses/LICENSE-2.0",
        "notice": notice_text.strip(),
        "as_of": made.date().isoformat(),
        "names": held(listed["packages"], PYTHON_NAME, "GuardDog"),
    }


def self_test() -> None:
    assert names_in_js("export const top = [\n  'a',\n  \"@b/c\",\n  'd'\n]\n") == ["a", "@b/c", "d"]
    for bad in ("export const top = [\n  run(),\n]", "export const top = [\n  'a',"):
        try:
            names_in_js(bad)
        except SystemExit:
            continue
        raise AssertionError(f"taken: {bad!r}")
    many = [f"name{i}" for i in range(FEWEST)]
    assert held(many, NPM_NAME, "a list") == many
    for bad in (many[1:], many[1:] + ["name2"], many[1:] + ["not a name"], many[1:] + [7]):
        try:
            held(bad, NPM_NAME, "a list")
        except SystemExit:
            continue
        raise AssertionError(f"taken: a list ending {bad[-1]!r}")
    print("ok")


def main() -> None:
    now = json.loads(OUT.read_text(encoding="utf-8")) if OUT.exists() else {}
    named = {k: re.search(r" (\d[\d.]*),", now[k]["source"]).group(1) for k in ("npm", "Python") if k in now}
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--npm", metavar="VERSION", default=named.get("npm"))
    ask.add_argument("--guarddog", metavar="VERSION", default=named.get("Python"))
    ask.add_argument("--self-test", action="store_true")
    given = ask.parse_args()
    if given.self_test:
        return self_test()
    for version in (given.npm, given.guarddog):
        if not version or not VERSION.fullmatch(version):
            ask.error("give both versions, as 1.14.0")
    made = {"about": ABOUT, "npm": npm(given.npm), "Python": python(given.guarddog)}
    write_text(OUT, json.dumps(made, indent=1, ensure_ascii=False) + "\n")
    for registry in ("npm", "Python"):
        print(f"{registry}: {len(made[registry]['names']):,} names, as of {made[registry]['as_of']}")


if __name__ == "__main__":
    main()
