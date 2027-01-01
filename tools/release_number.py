#!/usr/bin/env python3
"""Stops a build of `main` being published under a number a release already has (ADR-198, backlog 0826).

    python3 -I tools/release_number.py COMMIT
    python3 -I tools/release_number.py --self-test

Between releases the version in `Cargo.toml` ends in `-dev`, and every program adds its commit to it, so no two builds
share a name. Only the commit that is to be a release has the bare number. If nobody puts the mark back after a release,
the builds that follow would all use that release's number again. The Rust workflow runs this before it publishes an
image: a bare number is let through when no release has it yet, or when COMMIT is the release's own commit, and stops
the publishing otherwise. It asks GitHub for the release's tag, so it needs the network. When GitHub cannot be asked it
stops too, and says so.
"""

import re
import subprocess
import sys
import time
from pathlib import Path

ADDRESS = "https://github.com/abbyshade111/StackVet"
MARK = "-dev"


def version_in(cargo):
    """The workspace's version, from the text of `Cargo.toml`; None when it has none."""
    section = re.search(r"^\[workspace\.package\]$(.*?)(?=^\[|\Z)", cargo, re.M | re.S)
    found = section and re.search(r'^version = "([^"]+)"$', section[1], re.M)
    return found[1] if found else None


def tagged_commit(listing, tag):
    """The commit `tag` is at, from what `git ls-remote` printed; None when the tag is not there. A tag with a message
    of its own is listed twice, and the line ending in `^{}` names the commit."""
    at = {}
    for line in listing.splitlines():
        commit, _, name = line.partition("\t")
        at[name] = commit
    return at.get(f"refs/tags/{tag}^{{}}") or at.get(f"refs/tags/{tag}")


def judge(version, commit, listing):
    """Whether a build of `commit` may be published as `version`, and why, in words."""
    if version.endswith(MARK):
        return True, f"{version}: a build made between releases, which adds its commit to its name"
    release = tagged_commit(listing, f"v{version}")
    if release is None:
        return True, f"{version}: no release has this number yet"
    if release == commit:
        return True, f"{version}: this commit is the release"
    return False, (f"Cargo.toml still says {version}, which is the release at {release}, and this is {commit}. Two builds "
                   f"would share one name, so this one was not published. Give Cargo.toml the next release's number with "
                   f"{MARK} after it, and both lock files with it (docs/adr/ADR-198.md).")


def ask(tag):
    """What GitHub says of `tag`, asked up to three times; None when it could not be asked."""
    for wait in (5, 15, None):
        try:
            got = subprocess.run(["git", "ls-remote", "--tags", ADDRESS, f"refs/tags/{tag}", f"refs/tags/{tag}^{{}}"],
                                 capture_output=True, encoding="utf-8", timeout=60)
            if got.returncode == 0:
                return got.stdout
            why = got.stderr.strip()
        except subprocess.TimeoutExpired:
            why = "no answer in 60 seconds"
        print(f"could not ask GitHub for {tag}: {why}", file=sys.stderr)
        if wait:
            time.sleep(wait)
    return None


def self_test():
    a, b, tag_object = "a" * 40, "b" * 40, "c" * 40
    plain = f"{a}\trefs/tags/v0.5.0\n"
    with_message = f"{tag_object}\trefs/tags/v0.5.0\n{a}\trefs/tags/v0.5.0^{{}}\n"
    for listing in (plain, with_message):
        assert tagged_commit(listing, "v0.5.0") == a
        assert judge("0.5.0", a, listing)[0], "the release itself is published"
        ok, why = judge("0.5.0", b, listing)
        assert not ok and "0.5.0" in why and "-dev" in why, "a later build with the release's number is not"
        assert judge("0.6.0-dev", b, listing)[0]
    assert judge("0.5.0", b, "")[0], "the release commit, before its tag is made"
    assert judge("0.5.0", b, f"{a}\trefs/tags/v0.5.01\n")[0], "another tag is not this one"
    assert not judge("0.5.0-rc1", b, f"{a}\trefs/tags/v0.5.0-rc1\n")[0], "a release candidate's number is used once too"
    cargo = '[workspace.dependencies]\nx = "1"\n[workspace.package]\nversion = "0.5.0-dev"\nedition = "2024"\n[other]\nversion = "9"\n'
    assert version_in(cargo) == "0.5.0-dev"
    assert version_in('[other]\nversion = "9"\n') is None
    assert version_in('[workspace.package]\nedition = "2024"\n[other]\nversion = "9"\n') is None
    print("release_number self-test: ok")


def main():
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    if len(sys.argv) != 2 or not re.fullmatch(r"[0-9a-f]{40}", sys.argv[1]):
        sys.exit("usage: release_number.py COMMIT, the whole 40 characters, or --self-test")
    version = version_in((Path(__file__).resolve().parent.parent / "Cargo.toml").read_text(encoding="utf-8"))
    if version is None:
        sys.exit("::error title=Version::Cargo.toml gives no version for the workspace")
    listing = "" if version.endswith(MARK) else ask(f"v{version}")
    if listing is None:
        sys.exit(f"::error title=Version::GitHub could not be asked whether a release has the number {version}, so nothing was published. Run this job again.")
    ok, why = judge(version, sys.argv[1], listing)
    if not ok:
        sys.exit(f"::error title=Version::{why}")
    print(why)


if __name__ == "__main__":
    main()
