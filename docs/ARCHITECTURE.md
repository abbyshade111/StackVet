# StackVet (`sv`): the ten-minute map

What `sv` is made of, how a run goes through it, and where each rule is held. Written 8 October 2026 for a session
or a person opening the repository cold. `docs/design/` is the dated record of every decision as it was made, one file per
entry (437 entries, some 17,800 lines in all, on 13 October 2026); `docs/adr/` holds the decisions that matter most, each with the files it
governs (96 records, ADR-015 to ADR-110, on the same day); this page is the map that
neither of them is. When this page and the code disagree, the code is right and this page is out of date: say so in
the pull request that finds it.

## What it does, in one paragraph

A person builds an app in their own AI coding tool, in any language. The tool writes `stackvet.toml`, a manifest of
what the app claims about itself, from the spec `sv init` prints. `sv` reads the code and the manifest, works out
which requirements of OWASP ASVS 5.0, AISVS 1.0, and the Secure by Design checklist apply, checks what it can (the
files, and, when asked, the app running behind a network fence), and writes reports that say what was verified, at
what strength, and what was not looked at. The same engine answers an AI coding tool over MCP, so the tool can check
as it builds. `sv` never says an app is secure; it says what it checked and what it did not.

## The crates, in the order a run passes through them

Lines are the Rust under each crate's `src/`, with files named `tests.rs` or `*_tests.rs` left out (a test module
written inside another file is counted), rounded to the hundred, on 13 October 2026. They move with every merge:
`find crates/<crate>/src -name '*.rs' ! -name '*tests.rs' | xargs cat | wc -l` counts them again.

| Crate | Lines | What it is |
|---|---|---|
| `sv-frameworks` | 1,400 | The standards as data (`data/frameworks/*.json`), and which requirements apply to an app with these conditions (`data/applicability-v2.json`). Also `data::file`, the one way any run-time read finds `data/` (ADR-036), and `home`, the one way `sv` and `av` find the folders they keep keys, history, and records in: `HOME`, or `USERPROFILE` where it is not set (backlog 0731). And `served`, what `sv mcp` and `cv mcp` share: how one request is read, with its limit, and which folders are too wide to serve (ADR-166). |
| `sv-manifest` | 4,600 | `stackvet.toml`: what the app claims. Nothing in it is a fact; `resolve` corroborates each claim against the code, and corroboration only ever adds requirements, never removes them. |
| `sv-scan` | 4,300 | One walk of the app's folder (`files::Listing`), its languages and frameworks by signature, what the manifest sets apart as not the app (ADR-031), and the names of a report folder so the walk leaves it out. |
| `sv-core` | 1,000 | The exit numbers and the reading of options that `sv`, `cv`, and `av` share (`exit`, `options`; ADR-029); and what a check says, shared by every crate that makes or reads it: `Finding`, `Location`, `Secret` (which redacts on the way in), `Severity`, `Confidence`, `Outranked`, `Verified`, and `Tier`, with their methods and the lists those methods read. Moved out of `sv-check` on 20 November 2026, unchanged (backlog 0686), so a crate that needs the types does not build every check to get them; the first step of ADR-157, for ConfigVet. Depends on `sv-scan` alone; `sv-check` re-exports it under the old paths. |
| `sv-yaml` | 300 | YAML read into a value whose scalars keep their lines, with the `tree-sitter-yaml` grammar, refusing an anchor, an alias, or a tag rather than following it. Moved out of `sv-check` on 20 November 2026, word for word (backlog 0687), so `sv`'s workflow checks and ConfigVet read compose files and Kubernetes manifests one way; `sv-check` re-exports it as `crate::yaml`. |
| `sv-check` | 93,500 | Every check: keys and passwords (`secrets`, and `key_in_history` for one committed and later taken out, and `staged` for one about to be committed), configuration (`config`), rules that read code with tree-sitter (`ast`, `data/ast-rules.json`), the bill of materials (`sbom`) and advisories, outside tools through adapters, and the checks of a running app (`signed_in`, `probes`, `oidc`, `ai`, `mcp_server`, `fetch`, `live`) written against a trait `Http`, so each runs against a fake app in its unit tests. Also what a person's word is worth: `design`, `hand`, `notes`, `confirm`, `review`, and the seals (`seal`). Produces `Finding` and `Verified` (the types are `sv-core`'s), never a verdict. |
| `sv-run` | 8,700 | Starts the app behind the fence: a Docker network with no gateway, a sidecar that sends every request from inside it, the helpers a run needs (a mail server, a test identity provider, a test model, a headless browser), every container read-only with every capability dropped (ADR-019, `prepared`), the install step for the app's packages (ADR-052), and the run's script (`run_after_cleanup`). Implements `Http` for the checks. Depends on `sv-check` today, the reverse of this layering (BACKLOG, 8 October, item 4). |
| `sv-report` | 10,400 | From findings and credits to a status per requirement (`status_of`), the counts, the gaps, and the fourteen files a report is written as: `report.html` (the front page), `compliance.md`, `security.md`, `low-findings.md`, `before-going-live.md` (the checklist before going live, ADR-121), the short pages `fix-now.md`, `your-decisions.md`, `not-examined.md`, and `information.md` (cut whole from the others, backlog 0590), `stackvet.sarif`, `report.json`, `seen.json`, `sbom.cdx.json`, and `report.pdf`, laid out by `sv` itself (ADR-116). In `report.json`, each requirement names its findings by rule id in `findings` and by fingerprint, in the same order, in `finding_fingerprints` (backlog 0754), `declared` holds the kinds of data and the outside services `stackvet.toml` names (backlog 0999), and each gap gives its `reason` in one word, and a gap left out also gives its `kind` (`left-out-folder`, `not-the-app`, `link`, `installed-code`, `tool-left-out`, or `loosened-setting`) and every one of its `paths`, both left out when empty (backlog 0751). The one place a conclusion is drawn. |
| `sv-cli` | 24,600 | The `sv` binary and a library under it. The library (`lib.rs`) holds everything a run, a report, a plan, a brief, or a preflight does: the stages of a run (`static_scan`, then `assemble`, one function per stage of putting the report together), what they read (`Loaded`, `ReportOptions`), `report_folder`, the report folder's lock and seal, the exit codes, the bundle, the OSCAL export (`oscal`, ADR-156), and the MCP server (`mcp/`), which can reach nothing of the command line. The binary (`main.rs`) reads the arguments, runs the commands, and prints. |
| `av-record` | 2,500 | The records of what an AI coding tool did, shared by `sv` and AgentVet (ADR-159, part 1; backlog 0705): the build-loop record (`build_loop`, ADR-076), the hook record (`hook_record`, ADR-122; the hook makes each line, and its readers take it, as the type in `hook_line`, as the pass-through's record has one in `proxy_line` and a line of the transcript in `transcript_line`), and the reader of what the tool did that is worth a look (`tool_behavior`, ADR-131), moved out of `sv-cli` on 21 November 2026 word for word, with five small helpers (`plain`). `sv-cli` re-exports each under its old path. `transcript` (ADR-159, decision 7; backlog 0768) reads the words a tool wrote to the person from one transcript the owner names, and `claims` finds five kinds of claim in them and sets each against the hook record (backlog 0768, part 3), the fifth against the build-loop record too (backlog 0909), for `av` alone: `sv` has no way to either. `http_messages` reads the HTTP messages `av proxy --to` passes on (backlog 1096). `turn_files` (backlog 0907) has the hook look at the files git tracks before a turn's first call and at its end, and name on the turn's end line those whose contents changed, keeping between the looks a note of fingerprints in a folder of its own beside the records' and never in the app's folder. Depends on `sv-check` today, for cutting keys, git, and the bill of materials. Opens no network connection. AgentVet's own binary, `av`, is not built yet. |
| `av-cli` | 400 | The `av` binary, AgentVet's command (ADR-159, part 2; backlog 0705): `av report <folder>`, which says what the build-loop record and git show an AI coding tool did, and the hook record and the pass-through's record too when asked with `--hook-record` and `--proxy-record`, each with how far it can be relied on, and what it could not see. With `--transcript` it also reads one transcript the owner names or picks, for that run, says how much it read and what it could not, and lists each claim found in it with how the claim stands against the hook record. It decides nothing and opens no network connection, and it writes nothing unless asked: with `--out <folder>`, a folder outside the app's, it writes `report.json`, `report.sarif`, and `report.md` there and seals them as `sv` seals its reports, and `av verify <folder>` checks the seal (`written.rs`, `seal.rs`; backlog 0783). `av proxy -- <command>` is the pass-through: it starts the tool server it is given, relays every line unchanged, and writes down each call to a tool; `av proxy --to <address> --port <port>` does the same for a tool server reached at an address on this computer, over HTTP written with the standard library (`proxy_http.rs`, the one file of `av` that opens a connection; backlog 0781). Depends on `av-record`, `sv-report`, `sv-check`, and `sv-frameworks`; no crate of `sv`'s depends on it. Not in the published image or a release yet. |
| `cv-rules` | 1,900 | ConfigVet's rules over an app's deployment files (ADR-157, part 2; backlog 0687): readers for Dockerfiles, compose files, Kubernetes manifests, and Terraform's own files (`hcl.rs`, `terraform_source.rs`, `terraform_follow.rs`, and `ecs.rs`) and plans as JSON, and AWS CloudFormation templates (`cloudformation`; backlog 1036), each turned into deployment units, and for nginx's configuration and Caddyfiles (`nginx`, `caddy`, `proxies`; backlog 0737; and `passed_on`, what they do with the header that names who is signed in; backlog 0965) and the hosting platforms' own files (`platforms`; backlog 0776); systemd's services and their drop-ins (`systemd`; backlog 1053; and `systemd_env`, the `NODE_ENV` each gives an Express app; backlog 1057); whether a `.env` file could be in a container (`env_file`; backlog 1058), and whether what it starts sets `NODE_ENV` itself (`started`; backlog 1061); Traefik's settings, from its files, a container's flags and environment, labels, and Kubernetes objects (`traefik`, and its rules, `traefik_rules`; backlog 1051; its routes in Kubernetes, `traefik_kubernetes`, and what starts it in systemd, ECS, and a Dockerfile, `traefik_started`; backlog 1067; and `traefik_trust`, whose word it takes for who a visitor is, with its routes in `passed_on_traefik`; backlog 1060); the kinds of file it knows and cannot read (`no_reader`; backlog 1036); Kubernetes' Pod Security Standards (`pods`; backlog 0904); one setting each of Flask, Rails, Laravel, and Next.js, read as words by `lexed` and never run (`flask`, `rails`, `laravel`, and `next_js`; backlog 0899); what Helm and Kustomize finish before it is deployed (`helm`, `built`, and `patches`; backlog 0905 and 1037); the table of defaults (`data/config-defaults.json`); the five outcomes of a setting (`outcome`); and the first rules (`rules`). On `sv-core`, `sv-scan`, `sv-frameworks`, and `sv-yaml`, never `sv-check`. Opens no network connection. |
| `cv-live` | 2,200 | ConfigVet's live clients (ADR-157, decisions 4 to 6; backlogs 0717 and 0732): `github`, which reads a repository's settings through `curl` with a fixed list of `GET` requests and tells whether the token can write, and `judge`, which settles each setting as a finding, a credit in part, or not assessed; `cloudflare` and `cloudflare_judge`, the same for one Cloudflare zone; `drift`, which compares either account with the app folder's Terraform plans (backlog 0733); and the one `Client` both send their requests through, which holds the limits and checks each redirect. On `cv-rules` and `sv-core`. The only crate that opens a connection to a hosting account; `sv-cli` never reaches it (`crates/sv-cli/tests/cv_live_fence.rs`). |
| `cv-cli` | 900 | The `cv` binary: `cv check <folder>`, which prints what each rule settled, runs hadolint, Checkov, Trivy, and kube-linter over the same files (`tools`, described in `data/cv-adapters.json`; ADR-157, part 3; backlog 0693), and writes `report.json`, `report.sarif` (by `sv-report`'s SARIF writer; backlog 0735), and four report pages (`pages`: `report.html`, `security.md`, `fix-now.md`, and `not-examined.md`, each finding in `sv-report`'s words), sealed with `.configvet-report` by `sv_check::report_seal` and checked by `cv verify`, and exported as OSCAL by `sv_report::oscal` (`cv export --oscal`), with `sv`'s exit codes (ADR-029); and `cv live github <owner>/<repo>` and `cv live cloudflare <zone>` (`live`), through `cv-live`. Depends on `cv-rules`, `cv-live`, `sv-core`, `sv-check`, for the runner of `sv`'s outside tools (the owner's choice, 21 November 2026), and `sv-report`, for its SARIF writer, its finding in full, its page styles, and its fence around the app's own text; no crate of `sv`'s depends on it. `cv mcp` (`mcp`; ADR-166; backlog 0898) offers `cv check`'s own rules to an AI coding tool as one tool, `configvet_check`: it reads files inside the folder it was started for, writes nothing, runs no outside tool, and names no live client. |

The rule of the layering: a crate below decides nothing a crate above would want to overrule. `sv-check` says what
it saw; `sv-report` says what that is called; `sv-cli` says it to a person or a tool.

## A run of `sv report`, stage by stage

1. **The manifest** is read once; its hash goes into the report, so a `stackvet.toml` that changes during the run is
   reported (`report_lock::manifest_changed`).
2. **The report folder is claimed** before anything slow happens: a lock file, the marker that keeps the next walk from
   reading the report as the app, and a refusal of any folder that holds somebody else's files (ADR-041,
   `report_folder::write_report_folder`, the same sequence the MCP server's `stackvet_write_report` runs).
3. **The static stage** (`static_scan::StaticScan::read`): one walk of the folder, the languages and packages, the
   keys and passwords, the configuration, the code. `sv check` runs exactly this and stops; `sv report` goes on. Both
   settle their findings the same way (`static_scan::settle`), so they exit alike on the same folder (ADR-023, Later,
   8 October 2026).
4. **Which requirements apply**: the manifest's claims resolved against what the scan saw (`sv_manifest::resolve`),
   then the frameworks' applicability rules (`sv_frameworks`). A claim the code contradicts is reported as such. Drawn in
   [How `sv` decides what applies](#how-sv-decides-what-applies).
5. **What else was asked for**, each opt-in and each saying in the report when it did not run: a local advisory
   database (`--advisories`, or a default folder named once: `sv-cli`'s `advisory_folder`, ADR-179), the language's own security tools (on unless `--no-tools`, ADR-111; ADR-032: never a program inside the app),
   a CodeQL results file from the owner's own CI (`--codeql-results`, read only for the commit checked out: ADR-113),
   and the running app (`--run`): the fence, the helpers, the anonymous questions, the signed-in suites as two users
   and an admin, sign-in through a test provider, the AI feature through a test model, the app's own tests inside its
   container (ADR-050), and whether the app was still up at the end (ADR-021).
6. **A person's word**: the design answers in `stackvet.toml`, the checks made by hand, the security notes and the
   decisions file, and the confirmations and reviews `sv review` sealed (ADR-022, ADR-026). Each becomes a `Verified`
   that says which tier it rests on (`sv_check::Tier`).
7. **Settled**: one weakness reported twice on a line merged, test code and bundled libraries marked, the decisions
   held to the running app, a person's reviews applied, one finding per line (ADR-023).
8. **The report built** (`sv_report::build`): per requirement, a finding beats every credit, and otherwise the
   strongest tier there decides (`status_of`). Gaps say what was not examined; `examined` says the same for a program.
9. **Written and sealed**: the fourteen files of `crates/sv-cli/src/report_files.rs` (the five reports; `low-findings.md`,
   every low-severity finding in full, ADR-095; `before-going-live.md`, the checklist before going live, ADR-121; the four short pages, backlog 0590; `seen.json`, what the running app answered with its credentials cut
   out, ADR-082; `sbom.cdx.json`, the bill of materials; and `report.pdf`, the report as one file to print, ADR-116), each under a new name and renamed into place, never through a link; the
   folder sealed with this computer's report key so the MCP server can tell `sv`'s report from one anything else wrote
   (ADR-034). The lock goes; the folder stays.

## How `sv` decides what applies

Every requirement of ASVS, AISVS, and the Secure by Design checklist lands in one of four bins for an app
(`sv_frameworks::applicability::bucket`), from what `stackvet.toml` claims and what the code shows
(`sv_manifest::resolve`). This is the part of `sv` a person most affects: every line of `stackvet.toml` they or their
AI coding tool writes.

```text
 stackvet.toml says                        the code shows (signatures:
 (true / false / left out)                 packages, frameworks, files)
          │                                          │
          └──────────────► resolve ◄─────────────────┘
                              │   a yes from either side is a yes: the code can add, never remove
                              │   left out stays unknown, even when the code found nothing
                              │   a false the code contradicts is reported, and counts as yes
                              ▼
               each condition: yes / no / unknown

 [app] audience ──┐
 [data] categories┴──► the level: 2 if customers or the public use it, or it holds sensitive information,
                        or the list of what it holds is missing; otherwise 1. Both answers are the AI
                        coding tool's until you confirm them with sv review.

 for each requirement, in this order:
   above the level ......................................► ABOVE THE APP'S LEVEL
   no rule ties it to a condition .......................► APPLIES
   a condition that brings it in is yes .................► APPLIES
   a condition that brings it in is unknown .............► NOT ASSESSED (the question that would settle it)
   every condition that brings it in is no ..............► DOES NOT APPLY (with its reason)

 A Secure by Design control takes the level of the ASVS requirement that asks the same thing
 (data/sbd-asvs-crosswalk.json), or every level when nothing in ASVS does.
```

So a line left out of `stackvet.toml` costs nothing but a question in the report, while a wrong `false` switches
whole sets of requirements off until the code shows otherwise: that is why the guide's prompt says to leave a line
commented out rather than guess `false`.

## The nine statuses, strongest evidence first

What a requirement that applies is called in a report (`crates/sv-report/src/lib.rs`, `Status`), decided by
`status_of` from its findings and the tiers of its credits: a finding beats every credit, and otherwise the strongest
tier there decides. This is the one drawing of them; the README, the guide, and the glossary link here. Who can grant
each tier is the whole reason `sv review` exists, and why the AI coding tool's word ranks last.

```text
  strongest                                                    who can grant it
 ┌──────────────────────────────────────┐
 │ needs attention                      │  a check sv runs, its own or an outside tool's, finding a problem
 │ checked                              │  a check of sv's own, satisfied
 │ checked in part                      │  a check of sv's own that tried only part of what is asked
 ├──────────────────────────────────────┤  ── nothing below this line is ever checked, or counts toward a threat
 │ tested by the app's own tests        │  the app's tests, run when sv starts the app
 │ documented by the owner              │  the owner, at their own terminal, through sv review
 │ checked by hand by the owner         │  the owner, at their own terminal, through sv review
 │ attested by the owner                │  the owner, at their own terminal, through sv review
 │ stated by the AI coding tool         │  the AI coding tool, or an owner's entry never recorded through sv review
 │ not verified                         │  nobody: nothing produced evidence either way
 └──────────────────────────────────────┘
  weakest

  Not a tier: "does not apply" (left out of the app's requirements) and "not assessed" (a check that could not run,
  or a question nobody answered); neither is a pass, and neither is a failure.
```

| Status | Means | Who can grant it |
|---|---|---|
| needs attention | A check found something and named this requirement. | A check `sv` runs, its own or an outside tool's |
| checked | A check of `sv`'s own ran and was satisfied. One automated check, never a pass. | A check of `sv`'s own |
| checked in part | Every check behind it tried only part of what it asks (ADR-053). | A check of `sv`'s own |
| tested by the app's own tests | The app's tests name the requirement, in code, and passed (ADR-050). The tool wrote both the test and the command. | The app's tests, run when `sv` starts the app (`sv run`, `sv report --run`) |
| documented by the owner | The owner answered its question in the security notes, recorded through `sv review`. A decision, not a reading of the code. | The owner, through `sv review` |
| checked by hand by the owner | The owner watched the app behave and recorded what they saw. | The owner, through `sv review` |
| attested by the owner | The owner answered `yes` to a design question. Asserting a property is not the property. | The owner, through `sv review` |
| stated by the AI coding tool | The tool answered, or nobody recorded that the owner did: the author grading its own work. | The AI coding tool |
| not verified | Nothing produced evidence either way. The honest default, and the common one. | Nobody |

Nothing below *checked in part* is ever *checked*, and none of it counts toward a threat (`threats.rs`). An answer of
the tool's that the owner confirmed through `sv review` keeps its tier and says so ("confirmed through sv review").
*Attested*, *checked by hand*, *stated*, and *not verified* stay on the list of tests to write, unless no test could
show the requirement or a test already names it: a person's word never retires a test (`lib.rs`, `tests_to_write`).

## The five kinds of rule, and where a new one goes

Every rule cites the requirements it speaks to where it is written, and nowhere else; a citation is a claim.

| Kind | Where | A new one |
|---|---|---|
| Keys and passwords | `data/secret-rules.json`, read by `crates/sv-check/src/secrets.rs` | A new entry: the pattern, the first four characters shown, the length, never the key. |
| Rules that read code | `data/ast-rules.json`, a tree-sitter query per language, read by `crates/sv-check/src/ast.rs` | A new entry with a witness per language it is taught; a language it is not taught is a gap, never a clean result (ADR-054). |
| Configuration | Rust, `crates/sv-check/src/config.rs`, each check a function that reads what it needs from the listing | A new function, cited in `tools/coverage_new_checks.json`, which `tools/coverage.py` adds to its own table (`RUST_CHECKS`). The script is code-owned; that file is not, and can only add (ADR-051, Later, 25 December 2026). |
| Outside tools | `data/adapters.json`: how each tool is run, in a container of its own, and how its findings map to requirements, read by `crates/sv-check/src/adapters.rs` | A new entry; never a program inside the app (ADR-032). |
| The running app | Rust, `crates/sv-check/src/signed_in/` and `crates/sv-check/src/probes.rs`, written against `Http` so each runs against a fake app in its tests | A new check in the suite that fits, with the fake-app test that shows it fail; cited in `tools/coverage_new_checks.json`. |

A check written in Rust says three things, and each has one way in (backlog 0871): what it found, as a `Reported` handed
to `found` (`crates/sv-core/src/finding.rs`), or as one of the fixed rules in `crates/sv-check/src/rule.rs`; what it
credits, as a `Verified`; and what it could not assess and why, through `skip` (`crates/sv-check/src/skips.rs`).

Four gates hold the citations to the code (`tools/coverage.py`): a requirement id written into Rust that is in
neither `RUST_CHECKS` nor `MENTIONS`, counting what `tools/coverage_new_checks.json` adds to each, stops the script; `docs/COVERAGE.md` and `docs/REQUIREMENTS.md` must be what the
script would write (`crates/sv-check/tests/coverage_doc.rs`); CI's test run logs every credit given (`SV_CREDIT_LOG`),
and a check that credits a requirement listed as finding-only, or never credits one it is listed for, fails
(`--credits`); and every prompt in `data/prompts.json` and `data/design-prompts.json` names requirements that one of
its rules cites, and nothing else.

## The exit codes

This is the one table of them; the README and the guide link here (`crates/sv-cli/src/exit.rs` decides them,
`crates/sv-cli/src/probe_verdict.rs` for `sv probe`).

| Command | 0 | 1 | 2 | 3 |
|---|---|---|---|---|
| `sv check`, `sv report` | Finished | Only with `--fail-on attention`: a finding of low severity or worse, leaving out those marked only for information (`attention:high` for high and critical only) | A check could not run (a file that could not be read or parsed, a language nothing here reads, a code rule that would not compile), no file of the app was read, or, for `sv report --run`, the app could not be started; with `--fail-on not-assessed`, also a symbolic link not followed, an outside tool that did not run, or a comparison with the advisory database (`--advisories`, or a default folder) that did not cover the app | `sv` itself failed: a folder that is not there, an option it does not know, a `stackvet.toml` that is there and cannot be read (for `sv report`, none at all), or a fault in `sv`; there is no result |
| `sv audit` | Every package was compared, and none matched a known vulnerability | A package matched a known vulnerability | The comparison did not cover the whole app: no database, a default folder more than 30 days old, an ecosystem the database holds nothing about, or a list of packages `sv` could not complete | As above |
| `sv run` | The app started and answered | Never | The app could not be started, or never answered, so nothing about it running was checked | As above |
| `sv weaken` | At least one page got an answer: a test failed, or none noticed | Never | Nothing could be told: the app could not be started, its tests are missing or do not pass as they are, there is no check `sv` can take out, or every page tried ended in "could not tell" | As above |
| `sv probe` | The address answered | Never | The address was not reached, or its answer came from an address `sv` had not checked, so nothing about it was checked | As above |
| `sv staged` | No key found, and everything the commit adds was looked at | The commit would add a key, or a file for holding keys | Something in the commit could not be looked at, or git could not say what is in it; the hook lets the commit through and says so | As above |
| Every other command | Finished | Never | Never | Its own failure |

- `--fail-on any` is both `attention` and `not-assessed`. 1 outranks 2, and 3 is never combined with anything, since a
  run that failed has no result to rank. Ctrl-C keeps 130, the usual code for it. A reader that closes the output
  before `sv` finishes printing (`sv --version | head -1`) gets 141, the usual code for that, with nothing said: never
  0, so a check whose output was cut short is not read as passing.
- `--baseline <an older report folder>`: `--fail-on attention` then exits 1 only for a finding that report did not
  hold. Every finding is still listed and counted, and those it held are marked; a baseline `sv` cannot read, or one
  for an app of another name, stops the run (3).
- `--oscal FILE`: when the OSCAL file cannot be written, the report is still written, and the run exits 3, so a
  pipeline that asked for the file does not go on without it.
- What a static run cannot see by its nature, such as requirements nothing verified or a check that needs a Dockerfile
  the app lacks, does not count toward 2, or every run would exit 2 and the status would say nothing.
- `sv`, `cv`, and `av` take the four numbers and `--fail-on` from one place, `crates/sv-core/src/exit.rs`, and read
  their options in one way, `crates/sv-core/src/options.rs`. An option a command does not know, one given twice, and one
  whose value is missing or empty each stop the run (3) before anything is read. `--fail-on` may be given more than
  once, and everything asked for counts. `--out=x` is `--out x`.
- By default findings alone do not fail a run (ADR-029): an AI coding tool that reads a failure rewrites the code until
  it stops, so the bar is the person's to set.

## The MCP server (`crates/sv-cli/src/mcp/`)

JSON-RPC over stdio, hand-written, one request at a time, each on a thread with a time limit. The tools are the
commands (`stackvet_check`, `stackvet_write_report`, `stackvet_plan`, `stackvet_spec`,
`stackvet_record_answer`, and the rest in `catalog.rs`), built on the same `assemble_report_saying` as `sv report`,
so what the tool is told is what the report says. Three rules hold everywhere in it: every path stays below the folder
the server was started for (`confine.rs`); the app's own text is fenced as data before it reaches the tool, since the
app can write anything (`sv_report::fence`); and a report is offered as a resource only when its seal shows `sv` wrote
it (`resources.rs`, ADR-034). The server never starts the app, and runs the outside tools only when the person started it
with `--tools`, which no call can ask for (ADR-182); it says what it did not run and names the terminal command the person
can run.

## The rules that hold everywhere

- **Evidence is honest.** Not assessed is never a pass and never a failure; a check that could not run says so.
  Credit is given only over what was read, in a person's words (`Verified::scope`), and a check that names more
  requirements when it passes than when it fails is wrong by construction (`verified.rs`).
- **Whose word, at which rank.** A check of `sv`'s own, then the app's tests, then the owner's written answer, a check
  by hand, the owner's yes, the tool's yes; nothing a model says makes a requirement *checked* (ADR-022, ADR-050).
- **The fence.** The app runs on a Docker network with no gateway, read-only, every capability dropped; every request
  to it is sent from inside; `sv` opens no network connection of its own, with four exceptions, drawn and listed in
  [The fence](#the-fence-what-can-reach-the-internet-and-what-turns-it-on) below (ADR-019, ADR-027, ADR-052,
  ADR-111, ADR-154). Verified by asking Docker, not by trusting the flag.
- **What `sv` writes into somebody's folder** is the report folder, the record of the build loop in the app's hidden
  `.stackvet` folder (ADR-076), `security-notes.md`, its section of `AGENTS.md`, and, when the owner runs `sv review` at their own terminal, what
  they recorded and its seal in `stackvet.toml` and seal lines in `design-decisions.md`; nothing else (ADR-017, with
  its Later entry of 5 October 2026); never through a link.
- **Every decision has a record** in the same pull request, and the "Decision records" check holds it (`docs/adr/README.md`).

## The fence: what can reach the internet, and what turns it on

This is the one place the network rule is written out in full; every other page says it in a sentence and links here.
`sv` opens no network connection of its own, with **four exceptions**. Three are off until the person turns them on by
name; the outside tools are on unless they turn them off. The app being checked has no way out at all.

```text
                                          the internet
       ▲                   ▲                   ▲                    ▲
       │ 1. asked for      │ 2. asked for      │ 3. on unless       │ 4. asked for
       │    by name        │    by name        │    --no-tools      │    by name
 ┌─────┴───────────────────┴───────────────────┴────────────────────┴──────────────────┐
 │ this computer                                                                       │
 │                                                                                     │
 │   sv probe <address>  install = true      the outside tools    sv report <address>  │
 │   sv ─── curl, to     install container   Semgrep (or          sv ─── curl, one     │
 │   the address typed   (Docker's python    Opengrep) fetching   archive of one       │
 │   sv ─── one DNS      or node image;      its rule packs       commit from          │
 │   question about it   sees the            from semgrep.dev     github.com or        │
 │                       dependency files                         gitlab.com, unpacked │
 │                       only, never the                          as files only into   │
 │                       code)                                    stackvet-fetched     │
 │                                                                                     │
 │   ┌─ the fence: a Docker network made for the run, with no gateway ──────────────┐  │
 │   │                                                                              │  │
 │   │   ┌───────────────────────────┐        ┌──────────────────────────────────┐  │  │
 │   │   │ the app's container       │ ◄───── │ the sidecar: every request sv    │  │  │
 │   │   │ folder read-only,         │        │ sends to the app starts here     │  │  │
 │   │   │ every capability dropped, │        └──────────────────────────────────┘  │  │
 │   │   │ no keys but placeholders  │                                              │  │
 │   │   └───────────────────────────┘        the stand-ins, when the run needs     │  │
 │   │                                        them: mail catcher, test sign-in      │  │
 │   │                                        provider, test model, name server,    │  │
 │   │                                        headless browser, and an empty        │  │
 │   │                                        database                              │  │
 │   └──────────────────────────────────────────────────────────────────────────────┘  │
 └─────────────────────────────────────────────────────────────────────────────────────┘
```

| | What turns it on | What leaves this computer | Where it is held |
|---|---|---|---|
| 1 | `sv probe <address>`, typed by the person: **off** until asked for | At most four read-only requests through `curl` to the public address typed (five with `--api`), and one question to this computer's own DNS resolver about that name | ADR-027 |
| 2 | `install = true` under `[stack.run]`: **off** until asked for | The app's packages, downloaded from PyPI or npm before the run, in a container of its own that sees only the dependency files, never the app's code or its `.env`, and runs none of the packages' own install code; the report says when it did. For a project fetched from its address (4), its author's `install = true` is not enough: only with the reader's `--install` | ADR-052, ADR-154 |
| 3 | The outside tools, which `sv report` and `sv bundle` run: **on** unless `--no-tools`. `sv mcp` runs them only when the person starts it with `--tools` | Semgrep (or Opengrep in its place) fetches its rule packs from semgrep.dev every time it runs, with its usage reporting off; nothing of the app's is sent. Nothing at all when `SV_SEMGREP_RULES` names a folder the person downloaded the packs to. gosec is started so that it cannot download the app's modules | ADR-111, ADR-182 |
| 4 | `sv report <address>`, typed by the person with a public project's `https://github.com/...` or `https://gitlab.com/...` address in place of a folder: **off** until asked for | One download through `curl` of that host's archive of one commit: HTTPS only, to github.com, gitlab.com, and codeload.github.com (where GitHub sends its archives), each redirect checked before it is followed, at most three, 500 MB, and ten minutes. Nothing is sent but the request for the archive. Nothing in it runs as it is unpacked and read: `sv` unpacks it itself, as files only, into `stackvet-fetched` in the folder it was started in, and leaves out links and any name that would land outside it. Started only with `--run`, after every check that reads its code, only when it carries its own `stackvet.toml`, inside the fence below as any app is, and every page then says that code nobody vetted was run | ADR-154 |

Two more things are worth knowing, though neither is `sv` opening a connection. `sv run` (and `sv report --run`)
starts containers, and Docker itself downloads any image it does not have yet (a database's only when `services` under `[stack.run]` names it, ADR-177). And the advisory data is something the
person downloads and points `sv` at; `sv` never fetches it. The MCP server opens no connection, and runs none of the
outside tools unless the person started it with `--tools`. The GitHub Action runs `sv` in a container with no network;
asked for the tools (`tools: 'true'`, **off** until then), its runner first downloads Semgrep's rules from semgrep.dev,
and the container reads them from a folder it cannot write to (ADR-081, ADR-182).

AgentVet's `av` (ADR-159) opens no network connection, but for one on this computer alone, `av proxy --to` below. `av report` reads records and git's history on this computer,
and writes nothing but, when asked with `--out`, a sealed report folder outside the app's folder (backlog 0783). When a claim found in a transcript names a commit, it also asks the app's own git whether that commit is there and which branches hold it, fetching nothing and asking no remote (ADR-159, Later, 10 December 2026; ADR-032). `sv hook-record`, the command the hook runs, opens no connection either: before and after a command that commits it asks the app's own git which commit the folder stands at, the same way, and keeps that name on the command's lines (ADR-122, Later, 10 and 24 December 2026); and after a `git push` written so that its command ends without an error whatever the push did, it asks the same git whether one of the folder's notes of a remote's branch holds that commit, fetching nothing and asking no remote (ADR-122, Later, 26 December 2026). Only with `--transcript` does it read a file outside the app's folder that `sv` does not keep: the one transcript the owner names, for that run, never through a link. With `--transcript` and no file, at a terminal, it looks at the names, times, and sizes in the one folder where Claude Code keeps that app's transcripts, lists them, and opens only the one the owner picks (ADR-159, decision 7; backlog 0768). Without `--transcript` it looks at neither. `av proxy`, the pass-through, starts one program, the tool server named on its command line,
relays between it and the agent unchanged, and writes its record outside the app's folder; what that server connects
to is the server's own. `av proxy --to <address>`, its form for a tool server reached at an address, typed by the
person: **off** until asked for. It listens on 127.0.0.1 only, and connects only to the address named, which must be
on this computer (127.0.0.0/8, `[::1]`, or `localhost`, taken as 127.0.0.1 with no name server asked). It sends on only
the requests the AI coding tool sends it and makes none of its own; a request whose `Host` is not its own, or that
comes from a page not on this computer, is refused and never sent on. Nothing leaves the computer by it. What the tool
server it relays to connects to is the server's own, as it was before `av` was put in front of it (ADR-159, Later,
11 December 2026; backlog 0781). `av checkpoint`, run by the owner at a terminal, signs where each record has got to with the key
`sv review` signs with, and writes that signature beside the records; the first time for an app, it also adds that key to
this computer's list of keys trusted for the app, as `sv review` does, and says so, naming the list (backlog 0743). With `--task-file` it signs one other thing in place of the records: the fingerprint of the app's task file, on a typed yes, written beside the same signatures (backlog 0791). And `sv mcp` notes, in a file beside them, where the build-loop
record's chain has got to each time it writes a line, so a record rewritten inside the app's folder shows; through Docker it can only when `sv connect --docker` was given `--notes`, which mounts that one folder of notes into the container. A test holds what `av`'s source can show: one file connects, once, to the address it checked
is on this computer, and asks no name server, and one file starts a program (`crates/av-cli/tests/report.rs`).

ConfigVet's `cv` (ADR-157) opens no network connection in `cv check`, and none in `cv mcp` (ADR-166), which reads files and starts no program at all: a test holds that its file names no live client, no outside tool, and no way to write (`crates/cv-cli/src/mcp_tests.rs`). `cv check` reads files and, unless given `--no-tools`,
starts hadolint, Checkov, Trivy, and kube-linter when they are installed, each with the flags that kept it offline when measured
(`data/cv-adapters.json`, which names the version each was measured at; the report names the version that ran beside it, and says plainly when they differ, backlog 0746). One request was missed when they were first measured: Checkov asks `pypi.org` whether a newer Checkov exists when it starts, naming the package and nothing of the app; `cv` now starts it with `CKV_SKIP_PACKAGE_UPDATE_CHECK=true`, measured on 9 December 2026 to stop that request with the same results, and a test holds it (backlog 0749). Its two connections are
`cv live github <owner>/<repo>` and `cv live cloudflare <zone>`, typed by the person: **off** until asked for by name,
never run by `cv check`. The first
reads one repository's settings through `curl`, a fixed list of `GET` requests to `api.github.com` only, HTTPS only, a
redirect followed only to that host, at most 40 requests of 1 MB and 20 seconds each, and lists every request in its
report. The token comes from `GH_TOKEN` or `GITHUB_TOKEN`, never from an option, and reaches `curl` on its input, never
its command line; nothing shows more of it than `Secret::redact` does. A classic token that can write is refused; a
fine-grained one cannot say its permissions, so the report says it could not be confirmed read-only (ADR-157, Later,
21 November 2026; backlog 0717). `cv live cloudflare` is held to the same limits, through the same client, with a fixed
list of `GET` requests to `api.cloudflare.com` only, under `/client/v4`: the zone, the token's verify, seven settings,
the cache rules, the proxied DNS records, of which only counts are kept (backlog 0739), the records on the zone's own name, at `_dmarc`, at its wildcard, and under `_domainkey`, of which only what they say about mail and certificates is kept, and DNSSEC's status (backlog 0901). Its token comes from `CLOUDFLARE_API_TOKEN` alone; a Global API Key (`cfk_`) and Wrangler's own
sign-in token (`cfoat_`) are refused before anything is sent, and a Global API Key's headers are never sent at all.
Cloudflare shows a token its permissions only if it may read every API token, which `cv` does not ask for, so the report
says it could not be confirmed read-only (ADR-157, Later, 22 November 2026; backlog 0732). Both live in `cv-live`, which `sv` never reaches: `crates/sv-cli/tests/cv_live_fence.rs`
follows every dependency of `sv-cli` and fails if one does. None of this is `sv`, so its four exceptions above are
unchanged.

The fence is checked, not assumed: `sv run` asks Docker whether the network it made has a gateway and refuses to run
if it does (`crates/sv-run/src/docker/fence.rs`, ADR-019). A report that reached the internet any other way is a
vulnerability in `sv` (`SECURITY.md`).

## Where to look

| To change | Start at |
|---|---|
| Which requirements apply to an app | `data/applicability-v2.json`, `crates/sv-frameworks/src/applicability.rs` |
| A rule that reads code | `data/ast-rules.json`, then `python3 tools/coverage.py` (a test holds `docs/COVERAGE.md` current) |
| Whether a test would notice a rule or a default gone from `data/` | `tools/rule_data_breaks.py` (ADR-191) |
| A check of the running app | `crates/sv-check/src/signed_in/`, against the fake app in its tests; the run's script in `crates/sv-run/src/docker/probes.rs` |
| What `sv weaken` takes out of a copy of an app, and what a result means | `crates/sv-check/src/route_guards/removable.rs`, `crates/sv-check/src/weaken.rs`; an Express app, `crates/sv-check/src/route_guards/removable/express.rs` and the folder `crates/sv-check/src/route_guards/removable/express`; the address of a page about one record, `crates/sv-check/src/route_guards/removable/records.rs`; such a page asked for as a second person, with nothing taken out, `crates/sv-check/src/signed_in/second_person.rs`; the command in `crates/sv-cli/src/weaken.rs` (ADR-190, ADR-192, ADR-196) |
| What a report says | `crates/sv-report/src/` (`lib.rs` decides, `html.rs`, `markdown.rs`, `sarif.rs`, `json.rs` render) |
| What the AI coding tool is told | `crates/sv-cli/src/mcp/catalog.rs` (tools and prompts), `check_text.rs` |
| What a person can set aside or confirm | `crates/sv-check/src/review.rs`, `confirm.rs`, `seal.rs`; `sv review` in `crates/sv-cli/src/review.rs`; for `cv`'s findings, `crates/cv-cli/src/set_aside.rs` |
| A data file | `data/README.md` says what each is and what reads it; `sv_frameworks::data::file` finds it |
| A helper two scripts in `tools/` need | `tools/_shared.py` (`write_text`, `slug`); a script imports it after putting its own folder on `sys.path`, since CI runs the tools with `python3 -I` (`crates/sv-cli/tests/tools_shared.rs`) |
| What is still to do | `docs/backlog/`, one file per item with its status on its third line; `docs/BACKLOG.md` holds the rules. Claim an item with `python3 tools/backlog.py claim` before starting it |
| A document, and whether it is live or a dated reading | `docs/README.md` lists every document in `docs/`; the dated readings are in `docs/research/`, and a document added there or in `docs/` needs a row (`crates/sv-cli/tests/docs_index.rs`) |

`cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --workspace` are what CI runs;
a test that starts the app needs a container backend and says which branch it took without one.
