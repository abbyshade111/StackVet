# Running StackVet in a pipeline

This page is for whoever runs the checks each time the code changes, on any service. On GitHub, use [the Action](../action.yml), which does all of this for you. Everywhere else, use the script
[`pipelines/stackvet.sh`](pipelines/stackvet.sh): copy it into your repository, and run it in StackVet's own image.

It also says which file goes to which step of the NIST Risk Management Framework, for an app that has a system security plan, and what to keep as evidence.

## The script

```bash
sh stackvet.sh . /tmp/stackvet-kept
```

The first folder is the one that holds the app's `stackvet.toml`. The second is where everything is kept, and has to be outside the app and empty. Afterwards it holds:

| File | What it is |
|---|---|
| `report/` | The whole report: `report.html` for a person, and `report.json`, `stackvet.sarif`, and `sbom.cdx.json` for programs |
| `stackvet-oscal.json` | The results in OSCAL, NIST's format for security documents |
| `weakness-lists.md` | The findings under the OWASP Top 10 and the CWE Top 25, for a person who asks by those lists ([what it does not say](#if-somebody-asks-about-the-owasp-top-10)) |
| `what-changed.json` | What changed since an earlier report, when you give it one in `STACKVET_PREVIOUS` ([what is in it](ALL-YOUR-APPS.md#for-a-program-when-to-look-at-the-security-plan-again)) |
| `exit-status` | The number `sv` ended with |

The settings it reads are listed at the top of the script. It starts nothing of yours: it reads the app's files, and does not run the app.

## Eight things to get right

The script does the first four for you. The others need something from your pipeline.

1. **A home folder StackVet can write to.** It keeps the key it seals a report with there. The user a runner gives a container often has no home folder, or one it cannot write to. The script makes a temporary one.
2. **Which exit codes are a result.** 0, 1, and 2 are results, and there is a report. 3 means StackVet failed, and there is nothing to use. 2 is common and is not a failure of the app: part of what was asked could not be checked, and the
   report says which part. Findings alone do not fail a run, unless you say so with `STACKVET_FAIL_ON`. `cv` and `av` end with the same numbers, for the same reasons.
3. **What is written stays out of the checkout.** Otherwise the next run could read the last report as part of the app.
4. **The OSCAL file is written in the same run as the report.** StackVet writes it only from a report it can show it wrote, and the key for that is gone when the container is.
5. **What you signed counts only if the pipeline knows your key.** Without `SV_TRUSTED_SEALS`, what you recorded with `sv review` is reported as not counted. Set it to the one line `sv review` showed you
   ([how](REVIEW.md)). It is a public key and not a secret, but someone who can change it can have their own word counted as yours, so keep it where a change to the code cannot reach it. An answer
   you confirmed before 29 December 2026 that names a file does not count in a pipeline until you sign it again, which `sv review` offers. The pipeline's `sv` must be as new as the one you sign with: an older one stops at a line in
   `stackvet.toml` it does not know.
6. **Known vulnerabilities need data you download.** StackVet does not fetch it. Without it, that part is reported as not assessed. Have a step of your own download it ([where from](KNOWN-VULNERABILITIES.md)), and name the folder in
   `STACKVET_ADVISORIES`. Download it again each day or so, since a vulnerability can be published without your code changing.
7. **All of the git history.** Most services fetch only the latest commits. StackVet then cannot say whether a key was ever committed, and says so. A pipeline finds a key only after it is committed; `sv staged --hook`
   stops most of them before, on each person's own computer ([how](../README.md#a-key-stopped-before-it-is-committed)).
8. **A finding that is gone was not always fixed.** The check that found it may not have run. If a program of yours closes its own tickets, have it look at `examined` in `report.json`, or `looked_for` in `what-changed.json`, and close one only when it says `ran`.

## Two examples

These were written from each service's own documentation on 29 December 2026, and **have not been run on either service**. The script itself is tested. Name the image by its digest (`@sha256:...`) so that each run uses the one you chose, and
check its signature first ([how](../README.md#without-installing-rust-the-container)).

**GitLab**

```yaml
stackvet:
  image:
    name: ghcr.io/abbyshade111/stackvet-sv:latest
    entrypoint: [""]
  variables:
    GIT_DEPTH: "0"
  script:
    - code=0; sh stackvet.sh . /tmp/stackvet-kept || code=$?
    - cp -R /tmp/stackvet-kept stackvet-kept
    - exit $code
  allow_failure:
    exit_codes: 2
  artifacts:
    when: always
    paths: [stackvet-kept]
```

GitLab keeps only files inside the checkout, so they are copied there after StackVet has finished.

On its Ultimate tier, GitLab can also list the findings with its own, from `stackvet.sarif` ([its page](https://docs.gitlab.com/user/application_security/detect/sarif/), read on 31 December 2026; not tried here). It takes a severity from the
same number as GitHub. Where StackVet gives none, as for a finding in test code, that page says it goes by the finding's level, so such a finding can be listed there as high. The report says which findings are things to fix.

**Woodpecker**

```yaml
clone:
  - name: git
    image: woodpeckerci/plugin-git
    settings:
      partial: false
      depth: 0

steps:
  - name: make-the-folder
    image: alpine
    commands:
      - mkdir -m 777 /woodpecker/stackvet-kept
  - name: stackvet
    image: ghcr.io/abbyshade111/stackvet-sv:latest
    commands:
      - sh stackvet.sh . /woodpecker/stackvet-kept
```

`/woodpecker` is the folder the steps share, so a later step can send what is kept to wherever you keep it. StackVet's image does not run as an administrator, so another step makes the folder it writes to. Woodpecker fails the
step on any number but 0. To go on after a 2, end the line with `|| [ $? -eq 2 ]`, and let a later step read `exit-status`.

## What goes to which step of the Risk Management Framework

StackVet checks an app against OWASP's ASVS. It does not assess a NIST SP 800-53 control, and nothing it writes says that one is met. What it gives each step is evidence for a person to use.

| Step | What StackVet gives | What it does not do |
|---|---|---|
| Prepare | Nothing | Say who is responsible for what |
| Categorize | The kinds of data `stackvet.toml` names (`declared` in `report.json`) | Set the impact level: low, moderate, or high |
| Select | Nothing. It picks an ASVS level, which is not a control baseline | Choose or tailor controls |
| Implement | The lists of the app's packages, cryptography, AI models, and outside services, to describe the system in the plan ([the four lists](LISTS-FOR-PROGRAMS.md)) | Write the plan |
| Assess | `stackvet-oscal.json`, with each requirement's result and the controls it relates to; `report.html` for the assessor | Assess a control, or take an assessor's place |
| Authorize | The findings, for a plan of action and milestones, each with a fingerprint, so a program can follow it from one run to the next | Accept a risk for the system. A risk you accept in `sv review` is your own word, and only an authorizing official can accept one for the system |
| Monitor | `what-changed.json`, with the parts of the plan to read again; and `sv audit`, run each day against new vulnerability data | Say that a change is significant, or watch the running system |

A pipeline can open a review of the plan when `read_again` in `what-changed.json` is not empty, or when `what_the_app_is` names a new kind of data or a new outside service:

```bash
jq -r '.read_again[]? | "\(.label) \(.title): \(.because | join(", "))"' stackvet-kept/what-changed.json
```

## If somebody asks about the OWASP Top 10

StackVet grades an app against the ASVS. Reviewers often ask by one of two shorter lists: the OWASP Top 10, or the CWE Top 25 that MITRE publishes. `weakness-lists.md` puts the report's findings under both. Outside a pipeline,
`sv export --weaknesses` writes the same page from a report StackVet wrote on that computer.

**Do not hand it over as "we pass the Top 10".** Neither list is something an app can pass, and a category with nothing in it may be one that little or nothing looked at. The page's last column says how many of each category's weaknesses
StackVet's rules for reading code look for: on 31 December 2026, 40 of the 249 in the Top 10, and none of the five under logging and alerting. The checks of the running app find more, and the page says that it cannot count them.

For a program, each finding in `report.json` has its numbers in `cwe`, and `listed` says where the report puts it: `to-fix`, `note` (worth knowing), or `apart` (in test code, say). Count the ones that say `to-fix` if you want the number the
report gives.

## What to keep, and for how long

- **Keep the whole folder, as it was written.** The report is sealed, and a file changed afterwards no longer matches. The key goes with the container, though, so nobody can check that seal later. If you have to show that a kept report was not changed, have your
  pipeline sign it, or keep it where nothing can be overwritten.
- **Keep the commit and the image with it.** The report names the version of StackVet, and the OSCAL file names the commit and, when you set `STACKVET_IMAGE`, the image.
- **Keep the last report before each change that mattered,** since it is what the next one is compared with. `what-changed.json` will say that StackVet cannot show it wrote the earlier report, for the reason above.
- **How long is not StackVet's to say.** Your organization's rule for audit records decides it (control AU-11 in NIST SP 800-53). With no rule, keep at least everything since the last assessment.
- **Treat it as private.** A report names weaknesses, files, and lines. Do not publish it where anyone can read a build's files.
