# stackvet.dev: ConfigVet, StackVet's companion for deployment configuration (preview)

The words of the page about ConfigVet (`cv`) for ops and DevSecOps engineers (backlog 0695), as `home-page.md` keeps
the home page's: `tools/website.py` reads them, shows each section's headline in bold as its heading, and leaves out
each section's last list, the notes on it. The owner chose on 21 November 2026 one page, labeled preview, linked from
the home page. It was written again on 25 December 2026 (backlog 0915), when the owner asked for the whole site to be
brought up to date and made easier to read: `cv` had been built on for a month and the page still described its first
week. Every claim was checked that day against `cv`'s usage text in `crates/cv-cli/src/main.rs` and
`crates/cv-cli/src/live.rs`, the rules in `crates/cv-rules/src/`, `data/cv-adapters.json`,
`data/config-defaults.json`, ADR-157, and `docs/INSTALL.md`'s sections on `cv`, which hold the detail this page leaves
out; the notes say which. ADR-157's decision 7 lets ConfigVet's pages use the field's own terms; this page still
explains the few that are StackVet's own. **The site is live,** and it changes only when the owner starts the Site
workflow.

## The opening

**ConfigVet: a review of how your app is deployed. A preview.**

ConfigVet, `cv`, is StackVet's companion for ops and DevSecOps engineers. StackVet reads an app's code and tests the
running app. ConfigVet reads the layer between them: the files that say how the app is deployed, and, when you ask,
the settings of the accounts it is deployed through.

For each setting that matters, it says whether the setting is safe, unsafe, or something it could not establish, and
it never counts what it could not establish as a pass.

**This is a preview.** It reads a short list of settings well, not every setting there is, and it has been used on
far fewer real deployments than the tools it runs beside. The end of this page lists what it does not do yet.

```
cv check <folder> [--out <folder>] [--fail-on attention|not-assessed|any] [--no-tools]
cv live github <owner>/<repo> [--app <folder>] [--out <folder>] [--fail-on attention|not-assessed|any]
cv live cloudflare <zone> [--app <folder>] [--out <folder>] [--fail-on attention|not-assessed|any]
cv verify <report folder>
cv export --oscal <report folder> [--out <file>]
cv mcp [--root <folder>]
```

- The command lines are the usage text in `crates/cv-cli/src/main.rs`, less `cv --version`. ADR-157, decisions 1
  and 7. `cv mcp` was added on 25 December 2026 (backlog 0898; ADR-166).

## What it reads

**Deployment files, read the way they are deployed.**

`cv check` reads the files in a folder, and nothing else: reading a live account is a command of its own, below. It
reads:

- **Dockerfiles (`Containerfile` included) and compose files:** each stage's and each service's environment, user, and published ports, and
  whether a service is privileged, shares the host's namespaces, mounts the Docker socket, one of the host's own
  folders, a place where keys are kept, or an SSH agent's socket, turns off one of the kernel's guards around its
  container, or is handed a disk or the memory of the computer it runs on.
- **Kubernetes manifests:** each workload's containers, their environment, who they run as, and the settings
  Kubernetes' own Pod Security Standards speak of.
- **Helm charts and Kustomize overlays, in part.** Both are finished by another program before they are deployed, so
  ConfigVet reports only an unsafe setting that is written out, in a template, a manifest, or a patch, and says the
  rest was not assessed. Give it what
  `helm template` or `kubectl kustomize` writes, and it judges all of it.
- **Terraform, as a plan or as the `.tf` files.** ConfigVet reads the containers an Amazon ECS task runs, and names
  every other kind of resource as not assessed. In a `.tf` file it judges what is written out there, in a
  local value, or in a file of the same folder that it names, and says that a value from a variable, another function, or
  a module was not assessed. A plan saved as JSON holds those values too, so it judges more.
- **AWS CloudFormation templates:** the same Amazon ECS containers. A value CloudFormation works out when it deploys, such as
  a parameter, was not assessed.
- **systemd services:** the `.service` files that start a program on a Linux computer, with the drop-ins kept beside
  them: who each runs as, and, for an Express app, whether it is told to run in production.
- **nginx configuration and Caddyfiles:** whether nginx sends its version, and which TLS versions each accepts.
- **Traefik's settings:** its own files, the flags or environment of what starts it (a container, an Amazon ECS task, a
  systemd service, or a Dockerfile's own command), a compose service's labels, and its Kubernetes objects: whether its dashboard is open to anyone, whether it checks the certificates of the
  servers behind it, which TLS versions it accepts, and whether it believes what anyone says of a visitor's address.
- **Hosting platforms' own files:** `vercel.json`, `netlify.toml`, `fly.toml`, and `render.yaml`.
- **The app itself:** `package.json`, for which version of Express the defaults are for and whether the app reads a `.env`
  file, and whether the script that starts it sets `NODE_ENV`; and the settings of a Django, Flask, Rails, Laravel, or
  Next.js app. It reads them as text and never runs them, so a setting worked out in code is not assessed.
- **`.dockerignore`:** whether a `.env` file, which can set an Express app's mode, could be in the image. ConfigVet never
  opens a `.env` file.

ConfigVet has 33 rules of its own for apps and containers: Express running in development mode, Django's
session and CSRF cookies and Flask's session cookie without the `Secure` flag, a Rails app that answers over plain
HTTP, a Laravel app that shows visitors its errors, a Next.js server that fetches images from any host for anyone, a
container that runs as root, a Kubernetes container, a
compose service, or an Amazon ECS container that is privileged, shares the host's namespaces, or adds capabilities
beyond the ordinary ones, an
ECS container that mounts a part of its host that is as good as the whole of it, and a compose service that
mounts the Docker socket, can change one of the host's own folders (`/etc`, say) or read the private files in one,
is handed a folder where keys are kept (`~/.ssh`, say) or the socket of an SSH agent, turns off one of the kernel's
guards around its container (seccomp, AppArmor, or SELinux's labels), or is handed a disk or the memory of the
computer it runs on.

Four of them are about what makes a container safer. A compose service that keeps every capability Docker gives it, or whose
processes can gain more privileges than they started with, is a low finding, and so is an image named by a tag alone,
since whoever publishes the image can move the tag to another one. A service whose own files are read-only is credited, and
one whose files are not is no finding. Compose can lay one file over another, so where a second file changes one of these
settings, ConfigVet says it cannot tell and credits nothing.

Ten more of them hold a Kubernetes pod to the standard Kubernetes itself publishes, the Pod Security Standards: what it
mounts from the computer it runs on, the guards it turns off or never turns on, the ports it opens there, the kernel
settings it changes, and the privileges its containers keep or can gain.

Eight more are for web servers and hosting platforms: nginx sending its version, nginx or Caddy accepting TLS older
than 1.2, Fly.io not sending plain HTTP on to HTTPS or allowing old TLS, a Render database open to the whole
internet, Vercel's image optimizer serving SVG, and an HSTS header that lasts less than a year.

One is for systemd services: one that runs as root, which it does when its file names nobody.

Five are for Traefik: a dashboard that answers anyone who reaches its port, a server's certificate left unchecked, TLS
older than 1.2, and a visitor's address taken from headers anyone can write or from whoever connects.

**Five rules read two layers together,** because some weaknesses are in neither file alone:

- **A header anyone can fake.** Django trusts the proxy's `X-Forwarded-Proto` header, but the service publishes the
  app's port to the network, so a visitor can go around the proxy and send the header themselves.
- **A sign-in anyone can fake.** `stackvet.toml` says a proxy in front of the app signs people in and names them in a
  header, but the service publishes the app's port to the network, so a visitor can go around the proxy and write
  anyone's name in the header. For some proxies (Tailscale Serve, for one) the proxy's own setup is in no file at all,
  and it is always listed as not examined.
- **A sign-in the proxy lets anyone fake.** The same header, where the proxy is nginx, Caddy, or Traefik and its settings are
  in the folder. Each passes a visitor's own headers on unless it is told not to, so each place that sends requests to
  the app has to set the header or take it out. ConfigVet names the place that does not, and says when it cannot tell.
- **A secret key from the code.** Django's `SECRET_KEY` falls back to a value written in the settings, and nothing
  that runs the app sets the variable, so anyone with the code knows the key. The report names the variable, never
  the value.
- **Encryption promised and not kept.** Cloudflare reaches the app over plain HTTP while the app's own HSTS header
  promises browsers encryption all the way. This one needs a live reading of the Cloudflare zone, below.

Where a layer can't be read in full, for example a port written with a variable, the rule is not assessed. Where both
layers are read and nothing is wrong, that is not counted as a pass either: one way in being closed is not the same
as the requirement being met. The one exception is the header that nginx, Caddy, or Traefik sets in every place that
sends requests to the app. That counts as part of the evidence for its requirement, never as all of it.

- The readers: ADR-157, "As built", part 2, and its Later entries of 10 December 2026 (nginx, Caddy, and the
  platforms' files). The list is the usage text's.
- The three numbers are counted by `tools/website.py` when the site is built, each from the rule ids in its files
  (backlog 0915, part 2), so a rule added to one changes the number here; its name is still added by hand. "33" is
  `crates/cv-rules/src/rules.rs`: `cv.express-node-env`, `cv.django-session-cookie-secure`,
  `cv.django-csrf-cookie-secure`, `cv.container-root`, `cv.kubernetes-privileged`, `cv.compose-privileged`,
  `cv.compose-docker-socket`, `cv.compose-host-folder-writable`, `cv.compose-host-folder-readable`,
  `cv.compose-keys-mounted`, `cv.compose-ssh-agent`, `cv.compose-unconfined`, and `cv.compose-host-devices`
  (ADR-157, Later, 25 December 2026; backlog 0919, 0920, 0921, 0928, 0929, and 0930), `cv.compose-capabilities-kept`,
  `cv.compose-privilege-escalation`, `cv.compose-read-only`, and `cv.image-no-digest` (ADR-157, Later, 31 December
  2026; backlog 0820), `cv.flask-session-cookie-secure`, `cv.rails-force-ssl`, `cv.laravel-app-debug`, and
  `cv.next-image-hosts` (ADR-157, Later, 31 December 2026; backlog 0899), `cv.ecs-privileged` and
  `cv.ecs-host-path` (ADR-157, Later, 30 December 2026; backlog 1045), and the ten for Kubernetes' Pod
  Security Standards (ADR-157, Later, 29 December 2026; backlog 0904): `cv.kubernetes-host-path`,
  `cv.kubernetes-node-folder`, `cv.kubernetes-unconfined`, `cv.kubernetes-host-port`, `cv.kubernetes-sysctls`,
  `cv.kubernetes-probe-host`, `cv.kubernetes-privilege-escalation`, `cv.kubernetes-no-seccomp`,
  `cv.kubernetes-capabilities-kept`, and `cv.kubernetes-not-restricted`. "Eight more" is three in
  `crates/cv-rules/src/proxies.rs` (`cv.nginx-server-tokens`, `cv.nginx-tls-protocols`, `cv.caddy-tls-protocols`) and
  five in `crates/cv-rules/src/platforms.rs` (`cv.fly-https-not-forced`, `cv.fly-old-tls`,
  `cv.render-datastore-open`, `cv.vercel-svg-images`, `cv.platform-hsts-weak`). The one for systemd is
  `cv.service-root` in `crates/cv-rules/src/systemd.rs` (ADR-157, Later, 30 December 2026; backlog 1053). The five for
  Traefik are `cv.traefik-api-open`, `cv.traefik-certificate-unchecked`, and `cv.traefik-tls-versions` in
  `crates/cv-rules/src/traefik_rules.rs` (ADR-157, Later, 30 December 2026; backlog 1051), and
  `cv.traefik-forwarded-headers` and `cv.traefik-proxy-protocol` in `crates/cv-rules/src/traefik_trust.rs` (ADR-157,
  Later, 30 December 2026; backlog 1060). Its routes in Kubernetes are read by
  `crates/cv-rules/src/traefik_kubernetes.rs` (ADR-157, Later, 31 December 2026; backlog 1067).
- The five that read two layers are `crates/cv-rules/src/joins.rs`: `cv.django-proxy-header-open-port`,
  `cv.django-secret-key-fallback`, `cv.identity-header-open-port` (ADR-157, Later, 27 December 2026; backlog 0821),
  `cv.identity-header-passed-on` (ADR-157, Later, 30 December 2026; backlogs 0965 and
  1060),
  and `cv.cloudflare-flexible-under-django-hsts`, which runs only in `cv live cloudflare --app` (ADR-157, Later,
  9 December 2026, and backlog 0739's record).

## The five outcomes

**A setting left out is a finding only when its default is known, and unsafe.**

Most configuration linters flag a value that is present and bad. ConfigVet also says when nothing sets a setting and
the default leaves it unsafe. It knows a default only from a table of defaults, each entry read from the vendor's own
documentation for a named range of versions. Every setting lands in one of five outcomes:

| Outcome | What it means | What the report says |
|---|---|---|
| Set, safe | Set explicitly, to a safe value | Checked in part: one file saying so is not the running system |
| Set, unsafe | Set explicitly, to an unsafe value | A finding |
| Missing, default safe | Not set, and the default for this version is safe | Checked in part |
| Missing, default unsafe | Not set, and the default for this version is unsafe | A finding, at medium confidence, since the deployment may set it somewhere the folder doesn't hold |
| Unknown | The version is unknown, the default is not in the table, or the value comes from somewhere `cv` can't read | Not assessed, saying why |

**Not assessed is never a pass.** A value that comes from a variable, an `env_file`, or an image ConfigVet can't read
is unknown, and so is a version outside what the table was read for. A hardening guide's recommendation is not enough
on its own either: unless the default is unsafe, reporting it would pass a preference off as a weakness, and a report
that cries wolf teaches its reader to ignore it.

The table holds 29 defaults today, for Express, Django, Flask, Rails, Laravel, Next.js, the official `node` image, Docker, nginx, Caddy, Vercel,
Render, Kubernetes, systemd, and Traefik.

- ADR-157, decision 3, and "As built", part 2 (`outcome.rs`, `data/config-defaults.json`). "Cries wolf" is ADR-157's
  rejected alternative, "Treat a missing setting as a finding whenever a hardening guide recommends setting it". The
  count is read from `data/config-defaults.json` when the site is built; the names after it are that file's, as it
  stood on 31 December 2026.
- Kubernetes' default for `runAsUser` is not in the table, so a pod spec that sets neither field is not assessed.

## The outside tools

**hadolint, Checkov, Trivy, and kube-linter, run offline, and kept from reading the app's own settings.**

`cv check` runs hadolint, Checkov, Trivy, and kube-linter over the same files, where they are installed, unless you
add `--no-tools`. A tool that isn't installed is reported as not run, with how to install it, and never counted as a
pass.

- **Offline, measured, not assumed.** Each tool was run in a sandbox that reports every connection a program tries.
  Run as they come, Trivy and Checkov each connected to their makers' servers. ConfigVet runs them with that switched
  off, and each gave the same results.
- **The app can't switch a rule off unseen.** A settings file or a comment in the folder being checked can tell these
  tools to skip a rule. ConfigVet starts no tool inside that folder: each is given a private copy of only the files
  ConfigVet read, with ConfigVet's own settings. The one thing it can't override is an annotation on a Kubernetes
  object that tells kube-linter to skip it, so then kube-linter's run counts as ran in part, and the file is named.
- **A file a tool skipped is named.** Trivy, Checkov, and kube-linter can each skip a file they can't read and still
  finish as if nothing were wrong. ConfigVet compares what each says it read with what it was given. If something is
  missing, that tool's run counts as ran in part, and the file is named. A Terraform plan given to Checkov is the
  exception: its list can't show whether it read one.
- **One finding where they agree.** When a tool reports what ConfigVet's own rule also found, in the same file, the
  report shows one finding and names the tools that agree.

Each tool's rules are mapped to ASVS 5.0 one at a time, after reading the requirement. Of the 41 mapped so far, only
a secret written into a Dockerfile or a Kubernetes manifest speaks to a requirement, and only ever as evidence
against it. A rule that isn't mapped is still a finding, with no requirement attached.

- ADR-157, "As built", part 3, and its Later entries of 21 November, 10 December, 29 December, and 30 December 2026. What each tool needed is its
  `note` in `data/cv-adapters.json`; the versions tried (hadolint 2.15.1, Checkov 3.4.6, Trivy 0.74.0, kube-linter
  0.8.3) and the hosts each asked for are there and in `docs/ARCHITECTURE.md`, "The fence". The secret rules are
  hadolint DL3064, Trivy DS-0031, and kube-linter env-var-secret, against V13.3.1. The mapped count is read from
  `data/cv-adapters.json` when the site is built.

## The report

**Pages to read, files for other tools, and a seal.**

`cv check` writes its report into `<folder>/cv-report`, or the folder you give with `--out`, and refuses a folder
that holds anything else:

- **Four pages to read:** `report.html`, the whole report in a browser; `security.md`, each finding in full;
  `fix-now.md`, what to fix, worst first; and `not-examined.md`, what the report could not look at, and why.
- **Two files for other tools:** `report.json`, and `report.sarif` for an editor, a pipeline, or GitHub's Security
  tab. SARIF has no way to say "not examined", so an empty list of findings in it is never, on its own, a clean
  result.
- **What changed since the last report.** When the folder already holds a report, the new one says which findings
  are new and which are no longer found. It never says "fixed": a finding can go away because a file was removed.
- **A seal.** `cv verify <report folder>` says whether `cv` on this computer wrote those files and whether they have
  changed since. The seal's key is a file on your computer that anything running as you can read, so the seal shows
  a report was not changed by accident, not that nobody could have changed it and sealed it again.
- **An export.** `cv export --oscal` writes a sealed report as OSCAL assessment results, the form NIST's tools read.

Its exit codes are StackVet's, so a pipeline can stop on them: 0 when the run finished; 1 only with
`--fail-on attention` and a finding; 2 when a deployment file could not be read or the folder holds none, or with
`--fail-on not-assessed` and anything not assessed; and 3 when `cv` itself failed.

- The files are `crates/cv-cli/src/seal.rs`'s `CHECK_FILES`; `cv live` writes the same less the SARIF (`LIVE_FILES`).
  The pages, the seal, and the export are backlog 0735 (the owner's choice of 10 December 2026); "since the last
  report" is backlog 0900 (ADR-157, Later, 24 December 2026; `crates/cv-cli/src/since.rs`).
- "Whether they have changed since" and what the seal rests on: `cv verify` itself says only the first today
  (backlog 0862, open); the page says both, since both are true.
- The exit codes are the usage text's; `cv verify` and `cv export` have their own, in `docs/INSTALL.md`.

## Live accounts: GitHub and Cloudflare

**Reading a live account is a command of its own, behind rules of its own.**

`cv check` never reads an account. `cv live github` and `cv live cloudflare` do, and only when you ask for one by
name. Reading a live account means holding a credential to production, so the rules were written before any of it
was built:

- **The token comes from an environment variable,** never from an option, since options are kept in shell history:
  `GH_TOKEN` or `GITHUB_TOKEN` for GitHub, and `CLOUDFLARE_API_TOKEN` for Cloudflare. It is never written to any
  file, log, or report, which show only its first characters and its length.
- **Read only.** A token that can plainly write is refused before anything is read: a classic GitHub token with
  write access, a Cloudflare Global API Key, or the token `wrangler login` keeps. Neither provider lets a narrower
  token say what it can do, so the report says, before any finding, that ConfigVet could not confirm it is
  read-only.
- **A fixed list of requests compiled into the program,** over HTTPS with certificate checks: for GitHub, every one a
  `GET` to `api.github.com`; for Cloudflare, every one a `GET` to `api.cloudflare.com`. Each is listed in the
  report.
- **Settings, never data:** no secret's value, no logs, and nothing from the repository's files.

**`cv live github <owner>/<repo>`** reads one repository's settings: the rules on its default branch, whether
workflows may approve pull requests, what a workflow's token may do by default, which actions may run and whether
they must be pinned, each environment's reviewers and deployment branches, and secret scanning.

**`cv live cloudflare <zone>`** reads the settings that sit between the visitor and the app: the SSL/TLS mode (the
connection from Cloudflare to the app's server), the lowest TLS version accepted, TLS 1.3, Always Use HTTPS, HSTS,
Automatic HTTPS Rewrites, the cache rules, and how many of the zone's proxied DNS records send requests on to a
server, which says whether the SSL/TLS mode guards anything. It keeps how many records there are, never their names.

It also reads what the zone's DNS records say about mail and certificates: whether mail that forges the domain is
refused (DMARC), which servers may send its mail (SPF), whether its mail-signing keys are long enough (DKIM), which
certificate authorities may issue for it (CAA), and whether its DNS answers are signed (DNSSEC). It looks nothing up
elsewhere, so a record your mail service keeps for you is *not assessed*.

A live reading counts as the provider's own account of its settings: a safe setting is *checked in part*, since it
shows a setting's value, never the behavior the setting is meant to cause. What the provider does not show the token
is *not assessed*.

**Drift: when the account is not what the files intend.** Add `--app <folder>` to either command, and ConfigVet also
compares the account with any Terraform plan in that folder. A setting the plan intends that the account does not
hold is drift, a finding of its own: someone changed the account outside Terraform, or the plan was never applied.
ConfigVet does not say which side is right.

**A setting left that way on purpose.** Set the finding aside in `stackvet.toml` with your reason, as with ConfigVet's other findings: `sv review`
shows you what the finding says and records your decision. It covers that one setting of that one account, as it is now. When the setting changes,
or after 90 days, it is a finding again.

It was tried first on stackvet.dev, this site's own zone, with a read-only token: two of its findings were real (TLS
1.0 accepted, and plain HTTP not redirected), both were changed in Cloudflare, and the next reading credited both.

- ADR-157, decision 5 (the live fence), decision 6 and the owner's answers (credit). `cv live github` is "As built,
  part 4" (backlog 0717) and its Later entry of 21 November 2026; `cv live cloudflare` is "As built, part 4,
  Cloudflare" (backlog 0732) and its Later entry of 22 November 2026, with the DNS records and the third join in
  backlog 0739's record. Drift is ADR-157's Later entry on `--app` (`crates/cv-live/src/drift.rs`).
- The limits: at most 40 requests of 1 MB and 20 seconds each (`crates/cv-live/src/lib.rs`); about sixteen for one
  Cloudflare zone. How to make each token, and which permissions it needs, is `docs/INSTALL.md`'s.
- The page makes no claim that `cv` connects nowhere: `cv check` connects nowhere, and the two live commands connect
  to `api.github.com` and `api.cloudflare.com` only, as `docs/ARCHITECTURE.md`, "The fence", says.

## How it relates to StackVet

**The same engine and the same rules of evidence, in a program of its own.**

ConfigVet is built in StackVet's workspace, on StackVet's engine. The two share what a finding is, how much credit a
piece of evidence earns, how a key is shown (its first four characters and its length, never the key), and the
runner of outside tools.

- **One rule has one home.** A check StackVet already makes stays in StackVet, and ConfigVet's report names
  StackVet's rule and leaves the finding to it.
- **StackVet's own network fence doesn't change.** The live readers are in a part of the code StackVet's program
  doesn't include, and a test fails if it ever does.
- **Installed separately.** `sv` and `cv` come from one release, with one version number, as separate packages.
  Installing StackVet never brings a program that can reach a live account.
- **Your AI coding tool can ask either one.** `cv mcp` offers ConfigVet's own rules to an AI coding tool, as
  StackVet's server offers its checks. It reads the files in one folder and nothing else: it writes no report, runs
  none of the outside tools, and cannot read a live account. It is new, in no release yet, and has not been tried in
  a real AI coding tool.

StackVet is written for people who are not programmers. ConfigVet is written for ops and DevSecOps engineers, in the
field's own terms.

- ADR-157, decisions 1 to 4 and 7, "As built", parts 1 and 2 ("One rule, one home": `sv`'s
  `config.development-server-started`), and the owner's answer on the release. The shared crate is `sv-core`; the
  runner is `sv_check::adapters`. `cv mcp` is ADR-166 and `crates/cv-cli/src/mcp.rs`.

## Not there yet

**What the preview doesn't do.**

- **It knows a few settings of six frameworks:** Express, Django, Flask, Rails, Laravel, and Next.js. Their other
  settings are not read, and neither is any other framework's.
- **It reads two live accounts,** GitHub and Cloudflare, and none of the places apps are hosted, such as Vercel,
  Fly.io, Render, or a cloud provider.
- **Of Terraform and CloudFormation, it judges only Amazon ECS containers.**
- **It has no reader for Cloudflare's wrangler files.** It names each one it meets as not examined.
- **Of Traefik, it judges five settings, and its routes.** The values given to Traefik's Helm chart are not read. A route
  that a chart of your own or a Kustomize patch finishes is not assessed.
- **Of a systemd service, it judges only who it runs as and, for Express, `NODE_ENV`.** Its other settings are named as read past, and what is set
  only on the computer it runs on is in no file ConfigVet sees.
- **It doesn't fill in a Helm chart or apply a Kustomize patch.** What those programs write is a file it reads, as
  above.
- **It reads a short list of each file's settings.** Others, such as a memory limit in a compose file, an nginx
  setting it has no rule for, or a Kubernetes `Secret`, are named in the report as read past, not assessed.
- **What your AI coding tool hears from it is the short version.** `cv mcp` gives ConfigVet's own findings, never
  the outside tools' or a live account's, and nothing sets it up for you yet.

Until these change, ConfigVet stays a preview, and this page says what each part really does as it lands.

- Each line is an open backlog item, filed from the review the owner asked for on 23 December 2026: 0902 (the hosts), 0905 (the file kinds), and 0820 (compose settings read past, partly done); 0904 (Kubernetes) and 0903
  (setting a finding aside) were done on 29 December 2026, 1032 (setting a live finding aside) on 30 December, and 0899 (four more frameworks) on 31 December. The last line is what ADR-166 says `cv mcp` does not do; backlog 0898
  (no MCP server) was done on 25 December 2026. When one is done, take its line out.

## Trying it

**Released with StackVet, as a package of its own.**

`cv` comes from the same release as StackVet, with the same version number, and installs separately. On a Mac or
Linux, Homebrew builds it on your computer:

```
brew install abbyshade111/stackvet/cv
```

On Windows, Scoop installs the signed download from the release:

```
scoop bucket add stackvet https://github.com/abbyshade111/scoop-stack-vet
scoop install stackvet/cv
```

Or build it from StackVet's repository with Rust's `cargo`, and the program is `cv`, in `target/release/`:

```
cargo build --release --locked -p cv-cli
```

Install hadolint, Checkov, Trivy, and kube-linter yourself if you want ConfigVet to run them; without them, it says
they did not run.

[The install guide](https://github.com/abbyshade111/StackVet/blob/main/docs/INSTALL.md#configvet-cv-stackvets-companion-for-deployment-files)
has the rest: every file each command writes, how to make a read-only token for GitHub and for Cloudflare, and what
each exit code means.

If something is wrong or confusing, tell us in a [GitHub issue](https://github.com/abbyshade111/StackVet/issues).

- The owner's answer on the release (ADR-157): a `cv` formula in `homebrew-stackvet` and a manifest in
  `scoop-stack-vet`. StackVet v0.3.0, published 21 November 2026, is the first release with `cv`. Each install line
  is `docs/INSTALL.md`'s, which a test holds this page to. Both installs are tried automatically on every change to
  the formula or the manifest and every week; neither has been tried by hand. Contact is GitHub issues only, as on
  the home page.
