#!/usr/bin/env python3
"""Drives the sv container image over MCP the way an AI coding tool would, and says whether it works.

    python3 tools/image_smoke.py stackvet/sv                      # the image as built
    python3 tools/image_smoke.py stackvet/sv --native target/release/sv   # and compare with sv itself
    python3 tools/image_smoke.py stackvet/sv --no-git              # an image built without git
    python3 tools/image_smoke.py stackvet/sv --commit <sha>        # and built from this commit
    python3 tools/image_smoke.py stackvet/sv-tools --tools         # the image that carries Semgrep and Bandit

It makes a small app in a temporary folder, a copy of `examples/tested-notes` with a `.env` committed
to git, and starts the image the way `.mcp.json` would (`docker run -i --rm --network none -v
<folder>:<folder> <image> mcp --root <folder>`). Then, over MCP:

- the twelve tools are offered, and `stackvet_spec` answers;
- `stackvet_prompts` lists the prompt library, each marked, so the prompts file is in the image;
- `stackvet_guidance` gives the coding rules with their credit and license, so the rules file is in the image;
- `stackvet_check` ran the committed-secrets check and found the `.env`. **This is asserted before
  anything is compared.** The first local test compared the image with the native `sv` on an app with
  no stackvet.toml: neither ran the check, "no answer" matched "no answer", and the control passed
  while proving nothing;
- the same, run as root against a folder root does not own, which is what `safe.directory` is for:
  git refuses such a repository, and the check would then quietly be not assessed;
- `stackvet_record_answer`, asked for the notes file alone, writes it into the owner's folder, as a file the
  owner owns;
- `stackvet_bundle` writes a zip beside the app, as a file the owner owns, and the committed `.env` is not in it;
- run as a pipeline runs it, the image's own user with no `HOME` given, `sv report --oscal` seals its report and
  writes the OSCAL file (backlog 0753);
- the container really has no network.

With `--native`, the image's findings must be the native `sv`'s, once both are known to have run.
With `--no-git`, for an image built where packages could not be installed, the committed-secrets
check must instead be reported as not assessed, never as passed. With `--commit`, `sv --version` in the
image must name that commit: the build context has no `.git`, so the image only knows it when the build
is given it (`--build-arg SV_GIT_COMMIT`), and its reports name the `sv` that made them.

With `--tools`, for the image made from `tools-image/` (ADR-182), all of the above and then the two tools in it, still with
`--network none`, on an app with a line planted for each, which nothing else reports:

- Bandit ran and found its line;
- Semgrep ran and found its own, given a folder of rules, through `sv report` and through the server started with `--tools`;
- without the folder, Semgrep is reported as not run, with where to get each file, and never as having found nothing.

The rules are three small files written here, under the names `data/adapters.json` gives Semgrep's own, so this needs
nothing from semgrep.dev. That Semgrep's own rules load is what the Action's trial in `rust.yml` shows. Before any of it,
the script checks its own setup: the lines are in the app, the container sees the rules when it is given them, and it has
none when it is not.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path
sys.path.append(os.path.dirname(os.path.abspath(__file__)))
from _shared import write_text  # noqa: E402  (tools/_shared.py)


HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
EXAMPLE = ROOT / "examples" / "tested-notes"
TOOLS = [
    "stackvet_status",
    "stackvet_spec",
    "stackvet_prompts",
    "stackvet_plan",
    "stackvet_before",
    "stackvet_guidance",
    "stackvet_preflight",
    "stackvet_check",
    "stackvet_write_report",
    "stackvet_record_answer",
    "stackvet_explain",
    "stackvet_bundle",
]
FAILURES = []


def check(ok, what):
    print(("ok    " if ok else "FAIL  ") + what)
    if not ok:
        FAILURES.append(what)


def make_app(root: Path) -> Path:
    app = root / "app"
    shutil.copytree(EXAMPLE, app, ignore=shutil.ignore_patterns("__pycache__", "stackvet-report"))
    write_text((app / ".env"), "API_KEY=not-a-real-key\n")
    git = ["git", "-C", str(app), "-c", "user.name=smoke", "-c", "user.email=smoke@example.invalid"]
    subprocess.run(git[:3] + ["init", "-q"], check=True)
    subprocess.run(git + ["add", "-A"], check=True)
    subprocess.run(git + ["commit", "-q", "-m", "an app with its .env committed"], check=True)
    return app


def session(command, calls):
    """One MCP session: initialize, then each (method, params); the replies, in order."""
    lines = [
        {"jsonrpc": "2.0", "id": 0, "method": "initialize",
         "params": {"protocolVersion": "2025-03-26", "capabilities": {},
                    "clientInfo": {"name": "image-smoke", "version": "0"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
    ]
    for i, (method, params) in enumerate(calls, 1):
        lines.append({"jsonrpc": "2.0", "id": i, "method": method, "params": params})
    run = subprocess.run(command, input="".join(json.dumps(m) + "\n" for m in lines),
                         capture_output=True, text=True, encoding="utf-8", timeout=600)
    replies = [json.loads(line) for line in run.stdout.splitlines() if line.strip()]
    if len(replies) != len(calls) + 1:
        sys.exit(f"expected {len(calls) + 1} replies, got {len(replies)}:\n{run.stdout}\n{run.stderr}")
    return replies[1:]


# A line for each tool that nothing else reports, since `sv` lists what a tool found on a line of its own finding under
# that finding. The second is matched only by the rule written below, which has the name of one of Semgrep's own that `sv`
# ties to a requirement.
BANDITS_LINE, BANDITS_RULE = "import subprocess", "bandit.B404"
SEMGREPS_LINE = "planted_for_semgrep()"
SEMGREPS_ID = "python.lang.security.audit.subprocess-shell-true.subprocess-shell-true"
SEMGREPS_RULE = f"semgrep.{SEMGREPS_ID}"


def make_rules(folder: Path) -> list:
    """A folder of rules under the names Semgrep's are saved as: the planted rule in each, as `sv` leaves one file out
    for an app that calls no model. Returns the names."""
    adapters = json.loads((ROOT / "data" / "adapters.json").read_text(encoding="utf-8"))["adapters"]
    names = sorted(name for a in adapters for name in a.get("rules_files", {}).get("files", {}).values())
    folder.mkdir()
    for name in names:
        write_text(folder / name, f"""rules:
- id: {SEMGREPS_ID}
  languages: [python]
  severity: ERROR
  message: The line planted for Semgrep (a rule written for this test).
  pattern: {SEMGREPS_LINE}
""")
    return names


def check_tools(image, root, app, user):
    planted = app / "planted.py"
    write_text(planted, f"{BANDITS_LINE}\n\n{SEMGREPS_LINE}\n")
    rules = root / "semgrep-rules"
    names = make_rules(rules)
    given = ["-v", f"{rules}:/semgrep-rules:ro"]

    # The setup first: with any of these wrong, what follows could pass and show nothing.
    def seen(options):
        ls = subprocess.run(["docker", "run", "--rm", "--network", "none", "--user", user, *options, "--entrypoint", "ls",
                             image, "-A", "/semgrep-rules"], capture_output=True, text=True, encoding="utf-8", timeout=120)
        return sorted(ls.stdout.split()) if ls.returncode == 0 else ls.stderr.strip()

    setup = [
        (planted.read_text(encoding="utf-8").splitlines() == [BANDITS_LINE, "", SEMGREPS_LINE],
         "the setup: the app holds the planted lines"),
        (len(names) == 3, f"the setup: Semgrep's rules are three files: {names}"),
        (seen(given) == names, "the setup: the container sees the folder of rules it is given"),
        (seen([]) == [], "the setup: the image carries no rules of its own"),
    ]
    for ok, what in setup:
        check(ok, what)
    if not all(ok for ok, _ in setup):
        sys.exit("the setup is wrong, so what the tools do here would show nothing")

    def report(name, options):
        out = root / name
        out.mkdir()
        ran = subprocess.run(
            ["docker", "run", "--rm", "--network", "none", "--user", user, "-e", "HOME=/tmp", *options,
             "-v", f"{app}:{app}:ro", "-v", f"{out}:{out}", image, "report", str(app), "--out", str(out)],
            capture_output=True, text=True, encoding="utf-8", timeout=600)
        page = out / "report.json"
        if not page.is_file():
            check(False, f"sv report wrote a report (exit {ran.returncode}): {(ran.stdout + ran.stderr).strip()[-400:]}")
            sys.exit("no report, so nothing to read about the tools")
        said = json.loads(page.read_text(encoding="utf-8"))
        states = {e["outside_tool"]: e for e in said["examined"] if "outside_tool" in e}
        here = {f["rule_id"] for f in said["findings"] if (f.get("location") or {}).get("file") == planted.name}
        why = " ".join(g["why"] for g in said["gaps"] if "semgrep" in g["what"].lower())
        return states, here, why

    def state(states, tool):
        return states.get(tool, {}).get("state", "not in the report")

    states, here, why = report("with-rules", given)
    check(state(states, "Bandit") == "ran" and BANDITS_RULE in here,
          f"with no network, Bandit ran and found its line: {state(states, 'Bandit')}, {sorted(here)}")
    check(state(states, "Semgrep") == "ran" and SEMGREPS_RULE in here,
          f"with a folder of rules and no network, Semgrep ran and found its own: {state(states, 'Semgrep')} {why}")
    read = [r["file"] for r in states.get("Semgrep", {}).get("tool", {}).get("rules", [])]
    check(read and set(read) <= set(names), f"and the report names the files of rules it read: {read}")

    states, here, why = report("without-rules", [])
    check(state(states, "Bandit") == "ran" and BANDITS_RULE in here,
          "without the folder, Bandit still ran, so what is said of Semgrep is about its rules")
    check(state(states, "Semgrep") == "not-run" and not any(r.startswith("semgrep.") for r in here),
          f"without the folder, Semgrep is reported as not run: {state(states, 'Semgrep')}")
    check("https://semgrep.dev/c/p/" in why and all(name in why for name in read),
          f"and the report says which files it needs and where they are: {why[:200]}")

    # The server, as an AI coding tool starts it on Linux once the person has set it up with the tools: as a user the
    # image does not know, with no HOME given, which left Semgrep nowhere to keep its settings (found on 29 December
    # 2026). Root can write anywhere and would hide that, so it is never root here.
    os.chmod(root, 0o755)
    server = docker(image, root, user if os.getuid() != 0 else "12345:12345")
    server[server.index(image):server.index(image)] = given
    reply = session(server + ["--tools", "--time-limit", "300"],
                    [("tools/call", {"name": "stackvet_check", "arguments": {"path": "app"}})])[0]
    ids = findings(reply)
    check(BANDITS_RULE in ids and SEMGREPS_RULE in ids, f"the server started with --tools, by a user the image does not know, ran both: {ids} {gaps(reply) if SEMGREPS_RULE not in ids else ''}")


def docker(image, root, user=None):
    cmd = ["docker", "run", "-i", "--rm", "--network", "none", "-v", f"{root}:{root}"]
    if user:
        cmd += ["--user", user]
    return cmd + [image, "mcp", "--root", str(root)]


def findings(reply):
    return sorted(f["rule_id"] for f in reply["result"]["structuredContent"]["findings"])


def gaps(reply):
    return " ".join(g["what"] + " " + g["why"] for g in reply["result"]["structuredContent"]["notExamined"])


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("image")
    parser.add_argument("--native", help="an sv built on this machine, to compare the image with")
    parser.add_argument("--no-git", action="store_true", help="the image was built without git")
    parser.add_argument("--commit", help="the commit the image was built from, which `sv --version` must name")
    parser.add_argument("--tools", action="store_true", help="the image carries Semgrep and Bandit, so drive those too")
    args = parser.parse_args()

    root = Path(tempfile.mkdtemp(prefix="sv-image-smoke-")).resolve()
    try:
        app = make_app(root)
        me = f"{os.getuid()}:{os.getgid()}"
        check_call = ("tools/call", {"name": "stackvet_check", "arguments": {"path": "app"}})
        replies = session(docker(args.image, root, me), [
            ("tools/list", {}),
            ("tools/call", {"name": "stackvet_spec", "arguments": {"section": "all"}}),
            check_call,
            ("tools/call", {"name": "stackvet_record_answer", "arguments": {"path": "app"}}),
            ("tools/call", {"name": "stackvet_bundle", "arguments": {"path": "app"}}),
            ("tools/call", {"name": "stackvet_guidance", "arguments": {"path": "app"}}),
            ("tools/call", {"name": "stackvet_prompts", "arguments": {}}),
        ])
        names = [t["name"] for t in replies[0]["result"]["tools"]]
        check(names == TOOLS, f"the {len(TOOLS)} tools offered: {names}")
        prompts = replies[6]["result"]
        prompts_text = prompts["content"][0]["text"]
        check(prompts["isError"] is False and "Shown to work, on " in prompts_text
              and "Tried, not shown to work." in prompts_text,
              "stackvet_prompts lists the prompt library, each prompt marked")
        guidance = replies[5]["result"]
        rules_text = guidance["content"][0]["text"]
        check(guidance["isError"] is False and "CC BY-SA 4.0" in rules_text and "OWASP AISVS" in rules_text,
              "stackvet_guidance gives the coding rules, credited, with their license")
        spec = replies[1]["result"]["content"][0]["text"]
        check("[capabilities]" in spec, "stackvet_spec answers with the manifest spec")

        image_check = replies[2]
        if image_check["result"]["isError"] is not False:
            check(False, "stackvet_check answers: " + image_check["result"]["content"][0]["text"])
            sys.exit("the image cannot check an app, so nothing else is worth asking")
        check(True, "stackvet_check answers")
        # Starting the app cannot work from the container, so what the tool is told to have the
        # person run names `sv` on the computer itself, never the container's own path.
        told = gaps(image_check)
        check("installed on the computer itself" in told and "/usr/local/bin/sv" not in told,
              "the command to start the app is for sv on the computer, not in the container")
        committed = "config.secrets-file-committed" in findings(image_check)
        if args.no_git:
            check(not committed and "git" in gaps(image_check).lower(),
                  "without git, the committed .env is not assessed, and says so")
        else:
            check(committed, "the committed .env is found (the check ran)")

        notes = app / "security-notes.md"
        check(notes.exists(), "security-notes.md is written into the owner's folder")
        if notes.exists():
            check(notes.stat().st_uid == os.getuid(), "and the owner owns it")

        bundle_reply = replies[4]["result"]
        check(bundle_reply["isError"] is False, "stackvet_bundle answers: " + bundle_reply["content"][0]["text"][:120])
        bundle = root / "app-stackvet-bundle.zip"
        check(bundle.exists(), "the bundle is written beside the app, not inside it")
        if bundle.exists():
            check(bundle.stat().st_uid == os.getuid(), "the owner owns the bundle")
            with zipfile.ZipFile(bundle) as z:
                members = z.namelist()
                check(z.testzip() is None, "every entry in the bundle passes its CRC")
                check("app/report/report.html" in members and "app/BUNDLE.json" in members, "the bundle holds the report and its listing")
                check(not any(m.endswith("/.env") for m in members), "the committed .env is not in the bundle")
                leaked = [m for m in members if b"not-a-real-key" in z.read(m)]
                check(not leaked, f"and what it held is in no entry, whatever the entry is called: {leaked}")

        who = subprocess.run(["docker", "run", "--rm", "--entrypoint", "id", args.image, "-u"],
                             capture_output=True, text=True, encoding="utf-8", timeout=120)
        check(who.returncode == 0 and who.stdout.strip() not in ("", "0"),
              f"the image runs as a user of its own, not root: {who.stdout.strip() or who.stderr.strip()}")

        # As a pipeline that is not GitHub's runs it (backlog 0753): the image's own user, no HOME given. The report must
        # be sealed and the OSCAL export written; before the image had a home folder, it was unsealed and exited 3.
        out = root / "pipeline-out"
        out.mkdir()
        os.chmod(root, 0o755)
        os.chmod(out, 0o777)
        oscal = out / "oscal.json"
        piped = subprocess.run(
            ["docker", "run", "--rm", "--network", "none", "-v", f"{root}:{root}", "-w", str(app), args.image,
             "report", str(app), "--out", str(out / "report"), "--oscal", str(oscal)],
            capture_output=True, text=True, encoding="utf-8", timeout=600)
        said = piped.stdout + piped.stderr
        check(piped.returncode != 3 and "could not be sealed" not in said and oscal.is_file(),
              f"as the image's own user with no HOME given, sv report seals and writes the OSCAL file "
              f"(exit {piped.returncode}): {said.strip()[-200:]}")

        if not args.no_git and os.getuid() != 0:
            # Run as root, over a repository root does not own: git refuses it unless the image
            # trusts it, and the check would then be not assessed rather than run. Root by name,
            # since the image's own user is not root and could not read this folder at all.
            as_root = session(docker(args.image, root, "0:0"), [check_call])[0]
            check("config.secrets-file-committed" in findings(as_root),
                  "as another user than the folder's owner, the check still runs (safe.directory)")

        no_net = subprocess.run(
            ["docker", "run", "--rm", "--network", "none", "--entrypoint", "sh", args.image, "-c",
             "cat /sys/class/net/*/operstate 2>/dev/null; ls /sys/class/net"],
            capture_output=True, text=True, encoding="utf-8", timeout=120)
        check(no_net.stdout.split() == ["unknown", "lo"] or no_net.stdout.split() == ["lo"],
              f"--network none leaves only the loopback interface: {no_net.stdout.split()}")

        if args.commit:
            version = subprocess.run(["docker", "run", "--rm", "--network", "none", args.image, "--version"],
                                     capture_output=True, text=True, encoding="utf-8", timeout=120)
            check(f"(commit {args.commit})" in version.stdout,
                  f"sv --version in the image names the commit it was built from: {version.stdout.strip()}")

        if args.tools:
            check_tools(args.image, root, app, me)

        if args.native:
            if not (committed or args.no_git):
                check(False, "not compared with the native sv: the image's check did not run")
            else:
                native = session([args.native, "mcp", "--root", str(root)], [check_call])[0]
                native_ran = "config.secrets-file-committed" in findings(native)
                check(native_ran or args.no_git, "the native sv ran the check too")
                if args.no_git:
                    ours = [f for f in findings(image_check) if f != "config.secrets-file-committed"]
                    theirs = [f for f in findings(native) if f != "config.secrets-file-committed"]
                else:
                    ours, theirs = findings(image_check), findings(native)
                check(ours == theirs, f"the image finds what the native sv finds: {ours} / {theirs}")
    finally:
        shutil.rmtree(root, ignore_errors=True)
    if FAILURES:
        sys.exit(f"{len(FAILURES)} failed")
    print("the image works")


if __name__ == "__main__":
    main()
