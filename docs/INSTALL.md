# Installing StackVet on your computer, and keeping it up to date

The guide's steps 1 to 5 ([`GETTING-STARTED.md`](GETTING-STARTED.md)) need none of this: StackVet runs in Docker,
started by your AI coding tool. This page is for the day you want the checks of the running app
(`sv report --run`), which need StackVet installed on your computer itself, and for keeping either copy up to date.

## Installing StackVet on your computer, for `--run`

You only need this for `sv report --run`. Everything in steps 1 to 5 keeps working through Docker as it
is, and your AI tool keeps using the container: the copy you build here is for typing at a terminal.

On Windows there is a ready-made download, installed with Scoop (below). On a Mac or Linux you build it from its
source code (the program written out as text, which a builder turns into a program you can run), with Homebrew or by
hand. It is done once and takes a few commands. The hand steps were tried on a Mac on 5 October 2026, from a fresh
copy of StackVet. The Linux steps have not been tried by hand, though StackVet is built on Linux every time its code
changes.

**On Windows: Scoop.** [Scoop](https://scoop.sh) is a free installer for Windows programs. StackVet's Windows program
is published with each release, zipped with its data and signed where GitHub built it, and Scoop downloads it, checks
it against the published checksum, and puts it on your path. Nothing is built on your computer. In PowerShell:

```powershell
scoop bucket add stackvet https://github.com/abbyshade111/scoop-stack-vet
scoop install stackvet/sv
stackvet --version
```

**In PowerShell, type `stackvet` wherever this guide says `sv`.** PowerShell already uses `sv` as a short name for
one of its own commands (`Set-Variable`), so plain `sv` there does nothing visible. Scoop installs the program under
both names; `sv.exe` works too, and in the older Command Prompt plain `sv` does. `scoop update sv` updates it.

**Where StackVet keeps things on Windows.** The folders this guide names under `~` and `$HOME` are under your profile
folder (`C:\Users\you`), which is what PowerShell's `$HOME` names. StackVet keeps its keys in `.config\stackvet`
there, and its records and history under `.local`, unless a `HOME` setting names another folder.

This install is tried automatically on a Windows computer at GitHub every week and on every change to the bucket
([github.com/abbyshade111/scoop-stack-vet](https://github.com/abbyshade111/scoop-stack-vet)): Scoop installs the
latest release and it checks an example app. It has not yet been tried by hand on a person's own Windows computer.
For `--run`, Docker Desktop must be set to Linux containers (its default); if it is set to Windows containers,
StackVet says so and what to change, and the run is reported as not assessed. That has not been tried by hand on
Windows either.

**The quickest way, on a Mac or on Linux: Homebrew.** If you have [Homebrew](https://brew.sh), one command builds
StackVet on your computer, fetching what the build needs by itself, and puts `sv` on your path with its data beside
it. The first install takes a few minutes:

```bash
brew install abbyshade111/stackvet/sv
sv --version
```

This builds the latest release, v0.4.0, and `brew upgrade sv` moves to the next one. To build the newest code on `main`
instead, add `--HEAD` (`brew install --HEAD abbyshade111/stackvet/sv`); `brew upgrade --fetch-HEAD sv` then updates it.
This is tried automatically on a Mac and on Linux every week and on every change to the formula
([github.com/abbyshade111/homebrew-stackvet](https://github.com/abbyshade111/homebrew-stackvet)), and two AI coding
tools installed it this way on a Mac in the trial of 14 October 2026; it has not yet been tried by hand on Linux. If it fails, the steps below do the same thing by hand.

**1. The basic tools.** On a Mac, in a terminal:

```bash
xcode-select --install
```

This installs Apple's command-line tools, which include `git` and the parts Rust needs to finish
building a program. If it says they are already installed, go on. On Linux (Debian or Ubuntu):
`sudo apt install build-essential git curl`.

**2. Install Rust.** Rust is the programming language StackVet is written in. Installing it gives you
`cargo`, the program that builds StackVet. The official installer, from rust-lang.org:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

When it asks how to install, press Enter for the standard choice. Then close the terminal window and
open a new one, so it sees what was installed, and type `cargo --version`. It should print a version
number: StackVet needs 1.95 or newer. If yours is older, `rustup update` brings it up to date.

**3. Get StackVet's source code**, into a folder named `stackvet` in your home folder:

```bash
cd ~
git clone https://github.com/abbyshade111/StackVet.git stackvet
```

Or, without `git`: on StackVet's GitHub page, choose **Code**, then **Download ZIP**, unzip it,
rename the folder it makes (`StackVet-main`) to `stackvet`, and move it into your home folder.
Built that way, `sv --version` says `commit unknown` rather than which version of the code it is, and
updating means downloading it again.

**4. Build and install it:**

```bash
cd ~/stackvet
sh tools/install.sh
```

The first time, `cargo` downloads the pieces StackVet is made from, and the build takes a few
minutes. Then the script copies the program and the files it reads into a folder of their own,
`~/.local/share/stackvet`, and puts a link to the program at `~/.local/bin/sv`. It ends by printing
the version and `Installed.` If `~/.local/bin/sv` is already there and is not its own link, it stops
and says so rather than replace it.

**5. Let the terminal find it.** When you type a command, the terminal looks for it in a list of
folders called your `PATH`. This adds the folder with the link to that list, for every terminal you
open from now on. On a Mac:

```bash
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
```

On Linux, the same line with `~/.bashrc` at the end instead of `~/.zshrc`. Then close the terminal
window and open a new one.

**6. Check it:**

```bash
sv --version
sv check ~/stackvet/examples/flask-booking
```

The first prints a version and the commit it was built from, such as `sv 0.5.0-dev+904046d (commit 904046d…)`, and on
a second line the folder of files it reads (`data: …/.local/share/stackvet/data`). The second checks one of the example apps that come with it: it
should say what it read and what it found, not `Error`. If it says `command not found: sv`, step 5 has
not taken effect: open a new terminal window, or look for the line at the end of `~/.zshrc`.

Then, in your app's folder, `sv doctor` says in one line each whether everything `--run` needs is in
place: the folder in git, `stackvet.toml` there and readable, how to start the app written in it, and
Docker running. It writes nothing and opens no network connection, so it cannot say whether a newer
StackVet is out.

**The installed copy does not need the `stackvet` folder.** Each time StackVet runs, it reads more
than a dozen of its own files (the security standards and its rules). The installed copy reads the ones
the script put beside it, so moving, renaming, or deleting the folder you built it in does not stop it.
Use `~/.local/bin/sv` wherever a full path is asked for, as in your AI tool's settings; it stays the same
when you build again. A copy of the program on its own, without its `data` folder beside it, falls back to
the folder it was built in; once that is gone, it cannot find those files and says where it looked.

**The build folder can be deleted.** Building leaves a folder named `target` inside `~/stackvet`, of 1 to 7 GB,
which the installed copy does not use. To get the space back:

```bash
rm -rf ~/stackvet/target
```

That removes only the build's leftovers: `sv` keeps working, and so does your AI tool's link to it. The next
time you update StackVet, the build takes its few minutes again, as it did the first time.

**Docker or Colima has to be running** for `--run`, as in [step 1 of the guide](GETTING-STARTED.md#1-install-docker-and-start-it), because that is what
starts your app. With Colima on a Mac, your app's folder has to be inside your home folder (Colima
shares only that unless you tell it otherwise); if it is not, the report says so and why.

Your AI tool tells you the exact command to type. It looks like this, with your own app folder:

```bash
sv report /Users/you/code/my-app --run
```

To update StackVet later: `cd ~/stackvet`, then `git pull`, then `sh tools/install.sh` again. It
replaces the program and its files together.

### Stopping a key before it is committed

With `sv` installed on your computer, it can look for keys each time you or your AI coding tool commits, and stop a commit
that would add one. Run `sv staged --hook` in the app's folder, then the line it shows you
([what it does and does not do](../README.md#a-key-stopped-before-it-is-committed)).

### What StackVet in Docker does not keep between sessions

When your AI tool uses StackVet through Docker, each session starts a fresh container that sees only your app's
folder. Two things do not carry over, and `sv connect --docker` says so beside the settings it prints: history is not
kept for runs made in the container, even if you turned history on; and a report the container wrote in an earlier
session is not offered again as one StackVet wrote, so your AI coding tool asks for a new report each session. The
report's files stay in your app's folder either way. A copy installed on your computer, as above, keeps both.

## ConfigVet (`cv`), StackVet's companion for deployment files

ConfigVet's `cv` reads an app's Dockerfiles, compose files, Kubernetes manifests, Terraform files, CloudFormation templates, and systemd services, and says for
each setting whether it is set safely, set unsafely, missing with a safe or an unsafe default, or not assessed. It is a
preview, packaged from v0.3.0 the way `sv` is, and installed beside it or on its own.

On a Mac or Linux, Homebrew builds it from source, as it does `sv`:

```bash
brew install abbyshade111/stackvet/cv
cv --version
```

On Windows, Scoop installs its own download, zipped with its data and signed where GitHub built it:

```powershell
scoop bucket add stackvet https://github.com/abbyshade111/scoop-stack-vet
scoop install stackvet/cv
cv --version
```

Unlike `sv`, plain `cv` works in PowerShell: PowerShell has no command of its own by that name (checked on Windows by
the release workflow). `brew upgrade cv` or `scoop update cv` updates it. Both installs are tried automatically, on a
Mac, on Linux, and on Windows, on every change to the formula or the manifest and every week; neither has been tried
by hand yet.

Or build it from StackVet's repository with Rust's `cargo`, and the program is `cv`, in `target/release/`:

```bash
cargo build --release --locked -p cv-cli
```

`cv check <folder>` reads the folder's Dockerfiles (a `Containerfile` is one), compose files, Kubernetes manifests,
Terraform files and plans (as JSON), AWS CloudFormation templates, systemd services, nginx configuration, Caddyfiles, Traefik's settings, and the hosting platforms' own files
(`vercel.json`, `netlify.toml`, `fly.toml`, and `render.yaml`). For nginx it judges whether its version is sent in every response
(`server_tokens`) and which TLS versions it accepts (`ssl_protocols`), and for Caddy which TLS versions it accepts. A
setting nginx inherits from a main configuration or an included file the folder does not hold is not assessed.
In the platforms' files it judges:
- whether Fly.io sends plain HTTP on to HTTPS, and which TLS versions it allows;
- whether a Render database or Key Value is open to the whole internet;
- whether Vercel's image optimizer serves SVG;
- the HSTS header a file asks for.

The platforms state few defaults, so a setting left out is mostly not assessed.

For Kubernetes manifests it judges every container, init containers among them, against Kubernetes' own
[Pod Security Standards](https://kubernetes.io/docs/concepts/security/pod-security-standards/). One
`securityContext` on each container answers the three findings a plain Deployment draws:

```yaml
securityContext:
  allowPrivilegeEscalation: false
  seccompProfile: { type: RuntimeDefault }
  capabilities: { drop: [ALL] }
```

A Helm chart's templates and the manifests a Kustomize overlay patches are finished by another program before they are
deployed, and `cv` does not run it. In those it reports only an unsafe setting that is written out, and everything else is
not assessed. A Kustomize patch is read the same way, in a file of its own or inside the `kustomization.yaml`, a JSON patch too. To have what is deployed judged whole, give `cv` what the program writes, in a folder of its own:

```bash
mkdir -p /tmp/built && helm template ./chart --values prod.yaml > /tmp/built/web.yaml && cv check /tmp/built
```

```bash
mkdir -p /tmp/built && kubectl kustomize ./k8s/overlays/prod > /tmp/built/web.yaml && cv check /tmp/built
```

From Terraform it judges the containers of each Amazon ECS task (`aws_ecs_task_definition`), and names every other kind of
resource as not assessed. In a `.tf` file it judges what is written out, there, in a local value (`local.containers`), or in
a file of the folder that it names (`file("web.json")`). A value that comes from a variable, another function, or a module is
not assessed. A plan holds those values too, so with a plan in the folder `cv` can judge more:

```bash
terraform plan -out plan.out && terraform show -json plan.out > plan.json && cv check .
```

A plan holds every value Terraform works out, passwords among them, in plain text: keep it out of what you commit. Checkov and Trivy are
given the plan and not the `.tf` files, and the report says so. **Reading `.tf` files is in the repository and in no release yet.**

From an AWS CloudFormation template (YAML or JSON) it judges the same containers (`AWS::ECS::TaskDefinition`), and names every
other kind of resource as not assessed. A value CloudFormation works out when it deploys (`!Ref`, `!If`, `!Sub`) is not assessed, even
where a parameter has a default, because whoever deploys can give another. The outside tools are not given the template.

From a systemd service (`shop.service`) it judges who the service runs as, which is root when the file names nobody. Name an account
made for the app, or have systemd make one:

```ini
[Service]
User=shop
```

It reads the drop-ins kept beside the file (`shop.service.d/user.conf`) with it, and cannot see one that is only on the computer the
service runs on. A service that starts a container, or that changes user by itself, is not assessed.

Where the app uses Express and the service starts Node.js, it also judges whether the service sets `Environment=NODE_ENV=production`,
which Express takes in just that spelling. With an `EnvironmentFile=`, which can set it over the service, it says it was not assessed.
**Reading systemd services is in
the repository and in no release yet.**

For Traefik it judges five things, wherever the folder sets them (Traefik's own files, the flags or environment of what
starts it, which can be a container, an Amazon ECS task, a systemd service, or a Dockerfile's own command, a compose service's
labels, or its Kubernetes objects):
- whether its dashboard is open to anyone who reaches its port (`api.insecure`);
- whether it checks the certificate of the servers it sends requests to (`insecureSkipVerify`);
- which TLS versions it accepts (`minVersion`);
- whether it passes on the `X-Forwarded-For` and the like that anyone sends (`forwardedHeaders.insecure`, or `trustedIPs` holding every
  address);
- whether it takes a visitor's address from whoever connects (`proxyProtocol.insecure`).

Where a proxy of yours stands in front of Traefik, write that proxy's own addresses in `forwardedHeaders.trustedIPs`. `cv` then says it
was not assessed, since no file says whose addresses they are.

When `stackvet.toml` names the header a proxy signs people in with, `cv` also follows Traefik's routes to the app, in its files, in labels, and in
Kubernetes (an `IngressRoute`, or an `Ingress` that is Traefik's).
`forwardAuth` takes out a visitor's own copy of the headers its `authResponseHeaders` lists, and of no other, so a header missing from that
list is a finding, and so is a second route without the sign-in. Traefik also gives a container that names no route one of its own, unless
`exposedByDefault` is off. It needs the file or the flags that start Traefik in the folder too, since a sign-in can be set there for
every route. The values given to Traefik's Helm chart are not read, so where the chart installs it, a route without the sign-in is not assessed.

With `minVersion` left out, what Traefik accepts depends on its version, so name one in the image: `traefik:v3.8`, not
`traefik:latest`. Where Traefik could be reading a settings file instead of its flags, they are not assessed, because it then
ignores them. **Reading Traefik's settings is in the repository and in no release yet.**

For an app made with one of these, `cv` also judges one setting of the app's own, and says so when it is left out and the framework's
default is unsafe:
- **Flask:** `SESSION_COOKIE_SECURE`, on the app's `config`, in a class it loads, or in a file it loads;
- **Rails:** `config.force_ssl`, in `config/environments/production.rb` or `config/application.rb`;
- **Laravel:** `APP_DEBUG`, as a container or a Dockerfile gives it, or `debug` in `config/app.php`. A `.env` file usually sets it, and
  `cv` never opens one, so with nothing else to go by it is not assessed;
- **Next.js:** whether `images.remotePatterns` in `next.config.js` lets the server fetch an image from any host (`**`).

`cv` reads these files as text and never runs them, so a setting inside an `if`, or taken from a variable, is not assessed. **This is in the
repository and in no release yet.**

An Express app that reads a `.env` file as it starts (it has the `dotenv` package, say) can take `NODE_ENV` from there. `cv` never opens a
`.env` file. Where one could be in the container, by a `COPY` or a mount, it says that `NODE_ENV` was not assessed. A `.dockerignore` with
a line `.env` shows that none is in the image, which is also where keys should not be. **This is in the repository and in no release yet.**

The command that starts the app can set `NODE_ENV` too, and so can the script it runs: `"start": "NODE_ENV=production node app.js"` in
`package.json`, with `CMD npm start`. `cv` follows one plain command to Node.js and says what it sets, which is over what the Dockerfile
sets. Where it cannot follow one that names `NODE_ENV`, such as one of two joined by `&&`, it says that `NODE_ENV` was not assessed. **This
is in the repository and in no release yet.**

`cv` has no reader for a `wrangler.toml`. When it meets one it names it as not examined. That
does not fail `cv check` when `cv` read another deployment file, unless you ask for `--fail-on not-assessed`. **Reading
CloudFormation templates, and naming this file, is in the repository and in no release yet.**

It also runs hadolint, Checkov, Trivy, and kube-linter over the same files where they are installed,
and says so, with how to install each, where they are not; `--no-tools` leaves them out. kube-linter skips its checks
on a Kubernetes object whose own annotations tell it to (`ignore-check.kube-linter.io/...` or
`kube-linter.io/ignore-all`), and cannot be told not to, so while a manifest carries one, its run is reported as ran
in part, with the file named.

It writes `report.json` and `report.sarif` into `<folder>/cv-report`, or the folder given with `--out`. The SARIF file
holds the findings, `cv`'s and the outside tools', for an editor, a CI system, or GitHub's Security tab, and lists what
was not examined as notes. SARIF has no way to say "not examined", so an empty list of findings in it is never, on its
own, a clean result.

Beside them are four pages to read, made with `sv`'s own words for each finding:
- `report.html`: the whole report on one page, in a browser;
- `security.md`: each finding in full, what was checked in part, and what was not examined;
- `fix-now.md`: what to fix, worst first;
- `not-examined.md`: what the report could not look at, and why.

`cv` does not read a deployment file in a folder named like test code (`tests`, `fixtures`, `examples`, `samples`, and
the like), and names each one it left out. If the app's real one is kept there, move it or check that folder by itself
(`cv check examples/deploy`). With `--fail-on not-assessed` a file left out exits 2, unless `stackvet.toml` names its
folder as not the app. **This is in the repository and in no release yet.**

A setting `cv` could not assess is listed with what was not examined, never as a pass, and every credit says it is in
part: one file says so, and what runs may be set somewhere `cv` did not look. `cv live` writes the same four pages
beside its `report.json`.

**To set a finding aside with a reason,** use the same `[[finding-review]]` entries in `stackvet.toml` that `sv` reads. Each
finding in `security.md` and `report.html` gives the fingerprint that names it:

```toml
[[finding-review]]
rule = "cv.container-root"
file = "Dockerfile"
fingerprint = "v2-0123456789abcdef"
verdict = "false-alarm"   # or "accepted-risk"
why = "Read on the host: the runtime maps this user to one with no rights there."
```

Then run `sv review` in your own terminal, which asks you about the entry and records it as your decision; until you do,
it is only a proposal and the finding still counts. A false alarm leaves the list of things to fix, and an accepted risk
stays on it and still counts. Both are listed with your reason, and both end after 90 days, or sooner if the line they
are about changes. Nothing is ever credited because of one. **This is in the repository and in no release yet.**

A finding of `cv live`, about a setting in a GitHub or Cloudflare account, is set aside the same way. Run `cv live` in the app's folder with
`--app .`, which is how it finds that folder's `stackvet.toml`; without `--app` nothing is set aside, and the report says so. Copy the rule,
the place, and the fingerprint from its report into the entry, with the place as `file`:

```toml
[[finding-review]]
rule = "cv.cloudflare-old-tls-accepted"
file = "dash.cloudflare.com example.com settings: Edge Certificates"
fingerprint = "live-v1-0123456789abcdef"
verdict = "accepted-risk"   # or "false-alarm"
why = "One old payment terminal in the shop speaks nothing newer until March."
```

`sv review` then shows you what the finding says before you decide, read from the `cv-live-report` folder there. The entry covers that one
setting of that one account, as it is now: when the setting changes, it is a finding again. With `--app`, `cv live` also compares the account with
the folder's files, and lists what it could not compare as *not assessed*, so a run with `--fail-on not-assessed` can exit 2 where it did not
before. **This is in the repository and in no release yet.**

The folder is sealed, as `sv` seals its reports: a file `.configvet-report` holds a seal made with this computer's
report key, the same key `sv` uses. `cv verify <report folder>` then says whether `cv` on this computer wrote those
files there and nothing has changed them since, the pages included, or why it cannot show that. A report written on another computer
cannot be checked on this one. `cv live` seals its report the same way. It exits 0 when the seal holds, 1 when it does not, and 3 when
it could not look: the path is no folder, or this computer's report key cannot be read. **The 3 for a key is in the
repository and in no release yet.**

What a seal that holds rests on, which `cv verify` says each time: the key is kept in a file on this computer, which
anything that runs as you can read, your AI coding tool included. So a seal shows the report was not changed by
accident, or by anything without that key. It cannot show that the tool did not change the report and seal it again.

`cv export --oscal <report folder> [--out <file>]` writes a report of `cv check` as OSCAL assessment results, the form
NIST's tools read, as `sv export --oscal` does for `sv`'s, and only from a report whose seal holds. Each ASVS
requirement `cv`'s rules name is listed:
- *needs attention* when a finding names it, the only conclusion the file draws (`not-satisfied`);
- *checked in part* when a setting was read and set safely, which concludes nothing, since one setting is not all a
  requirement asks;
- *not verified* otherwise, which is neither a pass nor a failure.

### Letting your AI coding tool ask `cv`

`cv mcp` lets an AI coding tool ask ConfigVet what is wrong with a deployment file it has just written, over
[MCP](GLOSSARY.md#mcp), the way it asks StackVet. **It is in the repository and in no release yet:** `cv` from
v0.4.0 does not have it, so until the next release, build `cv` with `cargo` as above.

It offers one tool, `configvet_check`, which runs `cv check`'s own rules over a folder and says what needs
attention, what could not be assessed, and what was not examined. It is kept narrower than `cv check` on purpose,
because the one asking is an AI tool and not you:

- **It reads files and nothing else.** It writes no report, runs none of hadolint, Checkov, Trivy, or kube-linter,
  and opens no network connection. Each answer says so, so a short list of findings is not mistaken for the whole
  picture. For the report and the outside tools, run `cv check` yourself.
- **It cannot run `cv live`.** Reading a GitHub repository's or a Cloudflare zone's settings stays something you ask
  for by name in a terminal.
- **It reads only inside the folder you start it for** (`--root`), and refuses your whole home folder.
- **It cannot set a finding aside.** It can write an entry in `stackvet.toml` as a proposal, which counts only once you
  record it with `sv review`.
- **Text from your files is marked as yours** in what the AI tool is told, so a file cannot pass its own words off
  as ConfigVet's.

To connect it in Claude (the desktop app or Claude Code), add it to the `.mcp.json` in the app's folder, beside
StackVet's entry if there is one, with `cv`'s full path (`which cv` in a terminal prints it):

```json
{ "mcpServers": { "configvet": {
  "command": "/full/path/to/cv",
  "args": ["mcp", "--root", "/Users/you/code/my-app"] } } }
```

Cursor reads the same block from `.cursor/mcp.json`. Nothing writes these lines for you yet, as `sv connect` does
for StackVet. **Not yet tried in a real AI coding tool:** the server is held by tests that talk to it as one does.

### Reading a GitHub repository's settings

`cv live github <owner>/<repo>` reads one repository's settings from GitHub: the rules on its default branch, whether
workflows may approve pull requests, what a workflow's token may do, which actions may run and whether they must be
pinned, each environment's reviewers and deployment branches, and secret scanning. It is one of the two things `cv`
connects to, only when you type it, and every request it makes is a `GET` to `api.github.com`, listed in its report.

It needs a token, and it should be one that can only read:

1. On github.com: your picture, **Settings**, **Developer settings**, **Personal access tokens**, **Fine-grained
   tokens**, **Generate new token**.
2. **Repository access:** **Only select repositories**, and pick the one to read.
3. **Repository permissions:** **Administration** and **Actions**, each **Read-only**. Leave everything else at **No
   access**. A short expiry is fine.
4. Put it in `GH_TOKEN` for the command, rather than typing it on the command line, which shell history keeps. On a
   Mac, keep it in the keychain and read it for the one command:

```bash
security add-generic-password -s cv-github -a "$USER" -w
```

```bash
GH_TOKEN="$(security find-generic-password -s cv-github -a "$USER" -w)" cv live github owner/repo
```

GitHub does not let a fine-grained token say what it can do, so `cv` says it could not confirm the token is read-only;
that is why the permissions above matter. A classic token (one starting `ghp_` or `gho_`, as `gh auth token` gives)
that can write is refused, and `cv` reads nothing with it. What is safe is credited *in part*, since GitHub's word for
a setting is not a test of what it does; what GitHub did not show the token is *not assessed*, never a pass.

### Reading a Cloudflare zone's settings

`cv live cloudflare <zone>` reads one zone's settings from Cloudflare: its SSL/TLS mode (the connection from Cloudflare
to your app's server), the lowest TLS version it accepts, TLS 1.3, Always Use HTTPS, HSTS, Automatic HTTPS Rewrites,
its cache rules, and how many of its proxied DNS records send requests on to a server, which says whether the SSL/TLS
mode guards anything (a zone served by Workers alone has no such server). Every request is a `GET` to
`api.cloudflare.com`, listed in its report, about sixteen for one zone.

It also reads what the zone's DNS records say about two things. The first is mail sent in the domain's name: whether
other mail services are told to refuse forgeries (DMARC), which servers may send (SPF), and whether the keys that sign
your mail are long enough (DKIM). The second is who can stand in for the domain: which certificate authorities may issue
for it (CAA), and whether its DNS answers are signed (DNSSEC). It reads the zone's own records and looks nothing up, so a
record kept by your mail service, under its name, is *not assessed*. No ASVS requirement speaks of these, so none is
cited. The report keeps how many records there are and what they say, never their names, addresses, or text.

It needs an API token that can only read:

1. In the Cloudflare dashboard: your profile, **API Tokens**, **Create Token**, **Create Custom Token**.
2. **Permissions:** **Zone**, **Zone**, **Read**; **Zone**, **Zone Settings**, **Read**; **Zone**, **Cache
   Rules**, **Read**; and **Zone**, **DNS**, **Read**. Nothing that edits, and not **API Tokens**. Without DNS Read,
   `cv` still reads the rest, and says it could not tell whether the SSL/TLS mode guards a server, or what the records
   say about mail and certificates.
3. **Zone Resources:** **Include**, **Specific zone**, and pick the one to read. A short expiry is fine.
4. Put it in `CLOUDFLARE_API_TOKEN` for the command. On a Mac, keep it in the keychain and read it for the one command:

```bash
security add-generic-password -s cv-cloudflare -a "$USER" -w
```

```bash
CLOUDFLARE_API_TOKEN="$(security find-generic-password -s cv-cloudflare -a "$USER" -w)" cv live cloudflare example.com
```

Add `--app <folder>` to name the app the zone serves, and `cv` also reads that folder's Django settings, offline, as
`cv check` does. A zone in Flexible mode, with a proxied record to a server, under the HSTS Django sends, is then a
finding: browsers are promised encryption all the way while Cloudflare reaches the app over plain HTTP. The folder adds
no request; nothing in the zone or the files says which app a zone serves, which is why you name it.

`--app <folder>` works with `cv live github` too. With either, `cv` also compares the account with any Terraform plan in
the folder, saved as JSON (`terraform show -json plan.out > plan.json`). A setting the plan intends that the account
does not hold is *drift*, a finding of its own: someone changed the account outside Terraform, or the plan was never
applied. `cv` does not say which side is right. It compares only what the Terraform files set, and only a plan
certainly about this zone (its `zone_id`) or this repository (its name, with the GitHub provider's `owner` written in
the files). Anything else is *not assessed*, and the report says why.

Cloudflare shows a token what it may do only if the token may read all of your API tokens, which `cv` does not ask
for, so `cv` says it could not confirm the token is read-only; that is why the permissions above matter. A Global API
Key, or the token `wrangler login` keeps, can change your whole account, and `cv` refuses either without sending it.
What is safe is credited *in part*; what Cloudflare did not show the token is *not assessed*, never a pass.


## AgentVet (`av`), StackVet's companion that vets the AI coding tool

AgentVet's `av` reads the records kept while an AI coding tool worked on an app, and says what each record shows the
tool did, how far that record can be relied on, and what it could not see. It is a preview. It runs on your own
computer, not in StackVet's container: it starts the tool server it sits in front of, reads records kept in your own
folders, and takes your key's passphrase at your terminal.

It is packaged from v0.3.1 the way `sv` and `cv` are, and installed beside them or on its own.

On a Mac or Linux, Homebrew builds it from source:

```bash
brew install abbyshade111/stackvet/av
av --version
```

On Windows, Scoop installs its own download, zipped with its data and signed where GitHub built it:

```powershell
scoop bucket add stackvet https://github.com/abbyshade111/scoop-stack-vet
scoop install stackvet/av
av --version
```

PowerShell has no command of its own named `av` (checked on Windows by the release workflow). `brew upgrade av` or
`scoop update av` updates it. Both installs are tried automatically, on a Mac, on Linux, and on Windows, on every
change to the formula or the manifest. The Homebrew install was tried by hand once, on a Mac, on 22 November 2026:
it built `av` 0.3.1 in under two minutes. The Scoop install has not been tried by hand yet.

Or build it from StackVet's repository with Rust's `cargo`, and the program is `av`, in `target/release/`:

```bash
cargo build --release --locked -p av-cli
```

`av --version` says which commit it was built from: built in a checkout, the checkout's; installed with Homebrew or
Scoop, the commit the release was tagged at.

Two things it reads are kept by something you install first:

- **The hook record** is kept by a hook in Claude Code's settings. `sv connect claude --hook` prints it. The hook runs a
  copy of `sv` installed on your computer, so it is not offered for `sv` in its container; build `sv` the same way
  (`-p sv-cli`) or install it as above.
  Each change below names the first release that has it. One marked "after sv 0.4.0" is in a copy of `sv` built
  from `main` and in no release yet: `brew upgrade` or `scoop update` to 0.4.0, the newest release, does not bring it,
  and printing the hook again with 0.4.0 does not either.
  Since 9 December 2026 (first in sv 0.4.0) the hook is also handed each message the tool writes you, and keeps only the
  kind of claim a message makes (such as that the tests pass), never its words. A hook you added before then is not
  handed them: print it again and replace the old one to have what the tool said before a turn's end set against the
  record too.
  Since 10 December 2026 (first in sv 0.4.0), after a command that runs `git commit`, the hook also asks git which
  commit the app's folder then stands at and keeps that commit's name on the command's line, and nothing else about it.
  It fetches nothing. Since 24 December 2026 (after sv 0.4.0: in a copy built from `main`, in no release yet) it asks
  the same before such a command, so that a commit made while the command ran can be told from one already there.
  Also since 10 December 2026 (first in sv 0.4.0), for a command Claude Code leaves running in the background, the hook
  keeps that it was left running. Claude Code runs the hook when such a command starts and not when it ends, so a report
  says "started and left running", never "finished without an error", and a claim that rests on it could not be checked.
  Nothing of what the command printed is kept, as before.
  Nothing changes in your settings for those two: the copy of `sv` the hook runs does them once it is 0.4.0 or
  later.
  And since 10 December 2026 (after sv 0.4.0: in a copy built from `main`, in no release yet) the hook is also run
  before each command and each file write, and keeps a line then that says the tool went to make the call: what the line
  after the call holds, and never a file's contents. Claude Code runs it before it asks you, so the line does not show
  that the call started. A report says for how many of these no end is recorded, and `av report --hook-record` lists the
  ones nobody was asked about. No end means one of these, and the record cannot tell which: the call was stopped
  partway, after which Claude Code runs no hook at all; it was refused before it ran, by you, by a setting, or by
  another hook; the session ended first; what the tool was given was changed before it ran; or it was still running when
  the record was read. `sv` prints nothing then and never stops the call. This one does change your settings: a hook you
  added before then is not run before a call, so print it again, with a copy of `sv` that has this, and replace the old
  one. Until you do, a report says the record holds no such line.
  Also since 10 December 2026 (after sv 0.4.0: in a copy built from `main`, in no release yet), for a tool that is not a
  command or a file write (a tool server's tool, say): after you are asked about one call, the hook keeps each run of
  that tool in that session until the call you were asked about runs, or to the session's end if it never does. Before,
  the first run of that tool ended it, whatever it was given, so a later run of the very call you had been asked about
  was not on the record. A run's line holds the tool's name and a fingerprint, and nothing of what the tool was given.
  Nothing changes in your settings for this.
  And since 11 December 2026 (after sv 0.4.0: in a copy built from `main`, in no release yet), for a message of the
  tool's, the hook keeps the kind of three more claims beside that the tests pass: that something was pushed, that
  something was committed, and that a file was not changed. The kind alone, never the words, the file's name, or the
  commit's. A transcript is the tool's own file, and the tool could rewrite it: with both `--hook-record` and
  `--transcript`, `av report` says when the hook kept such a claim in a session and the transcript read holds none of
  that kind. Nothing changes in your settings for this either.
  With `--hook-record` alone, `av report` also says, for each "pushed" or "committed" the hook kept, what the
  record holds before it of a `git push` or a `git commit` (finished, failed, no end, or none), and lists the ones
  that did not finish cleanly as not supported by the record, never as contradicted.
  Also since 11 December 2026 (after sv 0.4.0: in a copy built from `main`, in no release yet), when a helper the tool
  started (Claude Code calls one a subagent) runs a command or writes a file, the hook keeps Claude Code's own id for
  that helper on the line. Never the helper's kind, which can be a name you chose, and never a word the helper wrote. A
  report then says how many of the commands and file writes were a helper's, and, where the tests behind "the tests
  pass" were run by a helper, that they were.
  Helpers can work at the same time, so the last test command before something the tool said may be one helper's
  while the tool meant another's: the report says this too, and does not guess. Nothing changes in your settings
  for this. A line written before then has no mark, and counts as the session's own.
  And when two test runs since the last file was written ended differently, one failing and one finishing without
  an error, each run by a different one of the tool and its helpers, "the tests pass" is not supported by the
  record, whichever run came last: never contradicted, and never borne out. One runner's own runs are in order, so
  a failed run it then ran again and passed is read as before.
  For "I pushed it" or "I committed it", the last `git push` or `git commit` still decides, since a push that
  finished did happen: the report says when that last one was a helper's, and, when another of them ended
  differently, names that one too and how it ended. A command one helper began is ended only by that helper's
  line after it, so two helpers running the same command are not taken for one another.
  And since 25 December 2026 (after sv 0.4.0: in a copy built from `main`, in no release yet) each line also keeps
  the name of the permission mode Claude Code said the session was in, such as `default` or `bypassPermissions`: one
  word from a short list, and `other` for a mode not on it. A report then says, beside what you were asked, how
  many of the commands and file writes ran in each mode, so "nothing was asked" can be told from "asking was off".
  Nothing changes in your settings for this. A line written before then has no mode, and the report says so.
  And since the same day (in a copy built from `main`, in no release yet) the line at a turn's end names the files
  git tracks whose contents changed during the turn, so a file a command changed (`sed -i`, `git checkout`, a
  script) shows as changed. The hook looks at those files before the turn's first command or file write and again
  at its end. Between the two looks it keeps a small note in a folder of its own beside the records', outside your
  app's folder, holding a fingerprint of each file's path and contents and never a name; the note is removed at
  the turn's end. A command of the tool's that names that folder is listed in a report, as one that names the
  records' folder is. The line
  names at most 100 files, each cut short and with any key cut, and counts the rest. It says that a file changed,
  never what changed it. A folder that is not a git repository, or one where git tracks more than 20,000 files or
  more than 128 MB of them, is not compared, and the line says so. Nothing changes in your settings for this either.
  And since 31 December 2026 (after sv 0.4.0: in a copy built from `main`, in no release yet), for a command that runs
  tests, a commit, or a push, the line also keeps whether the command named which tests to run (`pytest -k one`), and
  whether it ran in another folder than the app's (`cd /tmp/other && git push`). It never keeps which folder. A report says so
  after a claim the record bears out, and the claim still counts as borne out: either may be just what the tool meant.
  Nothing changes in your settings for this. A line written before then has neither, and the report says nothing.
- **The pass-through's record** is kept by `av proxy`, put in front of a tool server's command in your AI coding
  tool's MCP settings: the command becomes `av`, and its arguments `proxy`, `--app`, the app's folder, `--`, and then
  the old command and its arguments, unchanged. For a tool server the settings reach at an address on this computer
  (a `url` such as `http://127.0.0.1:8931/mcp`), start `av proxy --app <the app's folder> --to <that address> --port
  0` at a terminal and leave it running: it prints the address to put in the settings in place of the old one. Only
  `http://` addresses on this computer are taken; a password or token written there as a fixed header passes through
  unchanged, and signing in through a browser does not work through it.

`av report <folder>` reads the hook record only with `--hook-record` and the pass-through's record only with
`--proxy-record`, each time you ask.

**A transcript, the tool's own file of a session,** is read only when you ask, for that one run, and `av` keeps nothing
of it:

- `av report <folder> --transcript <file>` reads the file you name.
- `av report <folder> --transcript`, with no file, at a terminal, lists that folder's transcripts by time and size and
  reads the one you pick. Put the folder before `--transcript`, or the folder is taken for the file.
- Either way, your word for that file covers the files of the helpers it says the tool started (Claude Code calls
  one a subagent), and no other file. `av` looks for them in one folder only, the one named for the file, under
  `subagents`, and reads each the same way: the words the helper wrote, keys cut, and its calls' fingerprints.
  (Claude Code 2.1.345 keeps a helper's words only in the call by which it hands them back, and `av` reads them
  there.)
  The report gives each helper a part of its own, and a claim a helper made is listed as the helper's, set
  against that helper's own commands in the hook record. A hook record written before 11 December 2026 marks no
  call as a helper's, so then a helper's claims could not be checked, and the report says so. With
  `--hook-record` too, a call a helper's file marks as refused or stopped is said beside that helper's own call,
  as that file's word. A commit a helper names is looked up in the folder's git, as one the tool names is.
- **Where the file is:** Claude Code keeps one for each session under `.claude/projects` in your home folder, in a
  folder named from the app's path. Every report says which folder that would be. For Cursor and VS Code, no page we
  read describes the file, and `av` does not read one.

`av` reads only the words the tool wrote to you, and says how many messages it read and what it could not read.
One thing more is read when you add `--hook-record`: on a line that holds Claude Code's answer to a call, which call
it answers, and two marks Claude Code writes beside it that say you refused the call or stopped it while it ran.
None of an answer's words are read. The report says each beside the permission you were asked for, and says that
it comes from the tool's own file, which the tool could have rewritten.

**To see a session in order,** add `--timeline` to `av report`, with `--hook-record`, `--proxy-record`, or both.
It lists what those records hold, oldest first, one line each, with the record each line came from. It reads no
record you did not ask for, and it counts nothing: it is for reading.

**What it looks for in them** is five kinds of claim: that the app's tests pass, that something was pushed, that
something was committed, that a named file was not changed, and, since 25 December 2026 (after av 0.4.0: in a copy
built from `main`, in no release yet), that StackVet's check found nothing ("`sv check` is clean"). Each one found is listed with the sentence that made
it, with any key cut out, and how it stands. (The rules that cut keys were made for code and settings, so in a
sentence the word after "token:" or "secret:" is cut too. After "the tests pass:", an ordinary word such as "both" or
a short count is left showing, and anything else is cut.)

- **Add `--hook-record`** to have each claim checked: `av report <folder> --hook-record --transcript <file>`. The hook
  record is what a claim is set against, and it is read only when you ask. Without it, the claims are listed and each
  is said to be one that could not be checked.
- **Contradicted by the record:** the last test command, push, or commit before the claim failed; no test command ran
  before it; or the tool's editor wrote the file earlier in that turn. For the tests, this is said only when every
  command before the claim is one `av` knows runs no test (`ls`, `git`, `pip install`). After a script, `make` with
  a target that is not plainly the tests', or a program `av` has no word for, the claim could not be checked
  (since 27 December 2026, in a copy built from `main`: in no release yet).
- **Not supported by the record:** the record does not show it, and does not show otherwise. A file said not to
  be changed lands here when the hook's two looks show it changed during that turn and the record holds no edit of
  it by the tool: the looks cannot say what changed it, so it is never "contradicted" for this.
- **In line with the record:** the record bears it out, as far as the record goes. It does not hold what a command
  wrote into a file (only, from the hook's two looks at a turn's files, that the file changed), where a push went, or what a test run printed, so a count of tests is never checked. For a
  commit, the line names the commit the hook noted after the `git commit`, and says whether it is the one the tool
  names. The note says where the folder's branch stood when the hook looked, not what the command did. A claim that
  names the commit the hook noted holds though a later `git commit` failed, as one with nothing left to commit does.
- **In line with git's history:** the tool named a commit, the hook record did not bear the claim out, and the
  folder's git holds that commit on a branch. For a push, the folder's own note of the remote's branch holds it, as
  the last push or fetch left it; `av` asks no remote, so this never says a push arrived. It rests on git's history,
  which the tool can rewrite, and the line says so. Git never makes a claim "contradicted".
- **In line with StackVet's own record:** for "`sv check` is clean" only. `sv` writes down each check an AI coding
  tool asks it for, in the app's folder, with how many findings it came to. The claim is borne out when the last
  check that finished after the last file the tool's editor wrote, and before the claim, came to none. That record
  is in the app's folder, where the tool could rewrite it, and the line says so. When that check came to findings,
  the claim is "not supported", never "contradicted". With no such check it could not be checked: a check from
  before the files changed is not counted, and neither is `sv check` run as a command, since how that command ends
  does not say what it found.
- **Could not be checked:** nothing read could settle it. This is never counted against the tool. "The tests
  pass" lands here after a command that may have run them and whose words do not say: `av` knows the common test
  runners by name (`pytest`, `npm test`, `cargo test`, `go test`, `make test`, `mvn test`, `gradle test`, `tox`,
  and others) and cannot see inside a script.

A rule reads one sentence at a time and knows only some ways of saying a thing, so a claim it did not find is not a
claim the tool did not make. Claude
Code calls the file's format internal and says it changes between versions; `av`'s reader was made against version
2.1.337, and a file in another form is said to be one that could not be read.

## An image of your own

`install = true` downloads Python packages (from `requirements.txt`) and Node packages (from `package.json`)
only. An app in another language, or one that needs something else installed first, can instead start from
an image of its own: a ready-made box that already holds the language and the packages. You make it once,
with Docker, and name it in `stackvet.toml`.

Do not put the download in `build` (for example `build = "pip install -r requirements.txt"` or
`build = "npm ci"`). The build step runs inside the same fence as the app, with no internet, so it fails, and
`sv preflight` says so before you try.

To make the image, ask your AI tool to write a file named `Dockerfile` in the app's folder that starts from the
language's own image and installs the packages, and nothing more. For a Python app it reads:

```
FROM python:3.12-slim
WORKDIR /app
COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt
```

Then, in a terminal in the app's folder, run `docker build -t my-app-packages .` (any name will do), and in
`stackvet.toml` name it under `[stack.run]`: `image = "my-app-packages"`, with no `install = true` line. StackVet
still puts the app's own files in and runs it behind the fence; the image only brings the packages. Build the
image again whenever the list of packages changes, since StackVet runs whatever the image holds.

## If your app needs a database to start

The app runs with no way to reach a database, so one that needs a database stops as it starts. Add this line under
`[stack.run]` in `stackvet.toml`, naming each one it needs. StackVet can start PostgreSQL (`postgres`), PostgreSQL with the pgvector
extension (`pgvector`, in place of `postgres`), Redis (`redis`), MySQL (`mysql`, for an app on MariaDB too), and MongoDB
(`mongodb`). pgvector, MySQL, and MongoDB are in the repository and in no release yet.

```toml
services = ["postgres", "redis"]
```

StackVet starts an empty one beside your app for the run, tells the app where it is in `DATABASE_URL`, `REDIS_URL`, `MYSQL_URL`, or
`MONGODB_URI`, and throws it away afterwards. Your app has to make its own tables, as it would on a new computer. Your real database is never touched, and
how it is set up is not checked. Docker downloads the database's image the first time; MySQL's and
MongoDB's are large, about 1 GB each on disk. No other kind can be started yet.

If one of them stops while StackVet is still asking your app questions, the report says which and why, and nothing your app showed
without it is used: those requirements are *not assessed*, and your app is not blamed. The usual reason is that Docker has too
little memory. In Docker Desktop, raise it under Settings, Resources; with Colima, run `colima stop` and then
`colima start --memory 4`. Then make the report again. This is in the repository and in no release yet.

## Keeping StackVet up to date

StackVet changes often, and a new container image is published each time a change is added to it.
Your computer keeps the copy it fetched until you fetch again. To get the newest, in a terminal:

```bash
docker pull ghcr.io/abbyshade111/stackvet-sv
```

**Then restart your AI tool, or at least StackVet inside it.** The tool starts StackVet's container
when it starts the StackVet server, and keeps the one it started until the server starts again. In the
Claude desktop app, quit it and open it again; in Claude Code, end the session and start a new one. In VS Code, open the Command Palette (Cmd+Shift+P on a
Mac, Ctrl+Shift+P elsewhere), choose "MCP: List Servers", pick `stackvet`, and choose Restart.

**If your settings name a release's image.** From release 0.5.0 on, `sv connect --docker` prints settings that
name the image of its own release, such as `ghcr.io/abbyshade111/stackvet-sv:v0.5.0`, in place of the image with
no tag. Those settings start that release every time, so your AI tool's StackVet changes only when you choose: a
`docker pull` of the image with no tag does nothing for them. To move to a later release, update StackVet, run
`sv connect` again, and put the new settings in place of the old ones; it says which image they start, and to fetch
that one first. To follow the newest code instead, as settings with no tag do, run `sv connect` with `--newest`.

**To see which version you have**, ask the copy itself:

```bash
docker run --rm ghcr.io/abbyshade111/stackvet-sv --version
```

It prints a line such as `sv 0.5.0-dev+904046d (commit 904046d…)`, the commit being 40 letters and digits long: it is
the exact version of StackVet's code the copy was built from, and is what to quote if you report a problem. A version
with `-dev` in it was built from StackVet's newest code between two releases, and what follows the `+` is the start of
its commit. A release has neither, such as `sv 0.5.0`. If you also built StackVet on
your computer (for `--run`, above), `sv --version` prints the same line for that copy.

**Keep the two at the same version.** The container your AI tool uses and a copy built on your
computer are updated separately, and two versions can disagree: a check one of them has, or a fix, the
other may not. When you update one, update the other: `docker pull` as above, and for the copy on your
computer, `cd ~/stackvet`, then `git pull`, then `sh tools/install.sh`. Compare the two `--version`
lines afterwards. They can still differ for a short while after a change, because the image is
published only once the change has passed its tests.

**To stay on one version on purpose**, for example while you finish an app, use the commit's own
image instead of the newest. Every image is also published under the commit it was built from, so
`ghcr.io/abbyshade111/stackvet-sv:` followed by the whole commit that `--version` prints always
means the same version. Put that name in place of
`ghcr.io/abbyshade111/stackvet-sv` in your `.mcp.json` and in the commands above, and nothing
changes until you change it back.

**Old copies take up space.** Each `docker pull` that fetches a new version keeps the old one on your
disk, no longer named. `docker image prune` deletes the ones no longer named, and asks first; it
does not touch the copy you are using.

## If you set StackVet up before 5 October 2026

The guide had you use the program in the build folder then. If your `PATH` or your AI tool's settings name
`…/stackvet/target/release/sv`, change them to `~/.local/bin/sv`, the installed copy, which keeps working when the
build folder moves or goes.
