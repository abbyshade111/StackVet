# What ConfigVet (`cv`) trusts, and what it does not

This page is for whoever relies on a ConfigVet report: the person whose app it is, or someone assessing it. It says where each thing in the report came from, who else could have changed that, and what the report cannot show because of it. How to run `cv` is in
[`INSTALL.md`](INSTALL.md), and every connection it can open is in [the fence](ARCHITECTURE.md#the-fence-what-can-reach-the-internet-and-what-turns-it-on).

**In short:** `cv check` tells you what your files say. It does not tell you what is running. `cv live` reads the account itself, for one GitHub repository or one Cloudflare zone, at one moment.

## What it reads, and who else can write there

| What it reads | Who can change it | What follows |
|---|---|---|
| The app's deployment files: Dockerfiles (a `Containerfile` is one), compose files, Kubernetes manifests, Terraform's own files and plans as JSON, AWS CloudFormation templates, systemd's services, nginx's, Caddy's, and Traefik's configuration, and hosting platforms' own files. With them, the app's `package.json`, `.dockerignore`, and the settings of a Django, Flask, Rails, Laravel, or Next.js app | Anyone who can change the app's folder, your AI coding tool included | `cv` reads the files as they are. It does not know who wrote them, or whether they are the ones you deploy |
| `stackvet.toml`, for three things: the folders you say are not the app, the header a proxy names the signed-in person with, and the findings you set aside. `cv live` reads it only in the folder `--app` names | The same. A finding is set aside only when the entry is signed or sealed through `sv review` | Naming a folder as not the app hides nothing: findings there still count, and are listed apart. An entry nobody recorded with `sv review` is listed as not counted, and its finding stands |
| ConfigVet's own rules, its table of defaults, and how each outside tool is run | Whoever can change the folder `cv` is installed in, or the folder `SV_DATA_DIR` names | `cv` does not check its own files. Install it from a place you trust |
| With `cv live`, one repository's or one zone's settings | Whoever manages that account | They are the settings at the moment they were read. They can be changed a minute later |

## What it runs

`cv check` starts up to four other programs, where you have installed them: hadolint, Checkov, Trivy, and kube-linter. `--no-tools` starts none. `cv mcp`, which your AI coding tool can call, starts no program and writes nothing.

- **It runs none of the app's code.** A tool found inside the app's folder is refused. Each is given ConfigVet's settings in place of the app's, since an app's own settings file can switch a tool's rules off.
- **A note in a file can still hide what two of the tools find, and the report says so.** A note in a Kubernetes file can tell kube-linter to skip its checks, and a `#trivy:ignore` comment can tell Trivy to leave a finding out. Neither tool mentions it, so ConfigVet looks for
  the note itself. While a file carries one, the report says that the tool's run was partial, and names the file. It says so even where the note hid nothing, and it cannot say what was hidden. Neither note hides a finding of ConfigVet's own rules. A finding Checkov was told
  to skip is shown and marked, and hadolint is told to disregard such comments.
- **A tool can pass over a file it was given.** Trivy does, and says nothing of it, for a Dockerfile it cannot parse and for a Kubernetes `kind: List`, among others. ConfigVet compares what it gave Trivy with what Trivy's own report names as read, and says which files were not. Checkov passes over a `Containerfile` and a `Dockerfile-dev`, whose names it does not know, and the report names those too. Checkov and
  kube-linter pass over a Kubernetes file, or one object in it, that they cannot take in: one with a bare `{{ }}`, for example. Checkov also passes over any manifest that mentions `{{ .Values.` or `{{ .Release.`, even in a comment. ConfigVet has each write a list of the objects it read,
  compares that with the objects it read itself, and names the files where they differ. **It cannot do that for a Terraform plan with Checkov,** whose list can leave out a plan it did read, so the report does not say whether Checkov read one. hadolint reports a Dockerfile it cannot read as a finding.
- **What a tool says is the tool's word.** ConfigVet passes it on under the tool's name. Whatever could replace the program on your computer could change what it says.

## What it connects to

- **`cv check` and `cv mcp` connect to nothing.** The four tools are started with the flags that keep them offline, each measured at one version. When yours is another version, the report says that this was not checked for it.
- **`cv live github` connects to `api.github.com`, and `cv live cloudflare` to `api.cloudflare.com`,** and only when you type the command. Every request only reads, and the report lists each one.
- **Your token** comes from an environment variable. It is handed to `curl` out of sight, and the report shows only its first characters and its length. `cv` uses the first `curl` on your `PATH`, so whatever can put another program of that name there would receive the token.
- **`cv` cannot always tell whether a token can also write.** It refuses a classic GitHub token that can, and Cloudflare's Global API Key. For a fine-grained GitHub token or a Cloudflare API token it says it could not confirm. Make one that can only read, for that one repository or zone.

## What follows when you read a report

- **"Set safely" means a file says so.** It is only ever counted as part of the evidence for a requirement. To show what is running, look at the running system.
- **"Not assessed" is neither a pass nor a failure.** Read `not-examined.md` beside the findings: it lists the files `cv` could not read, those it left out because their folder is named like test code, the tools that did not run, and the settings it has no rule for. Those are named without their values. In a web server's or a hosting platform's file, a line that says only where a request goes, such as a redirect, is not named.
- **No findings does not mean a safe deployment.** It means the rules that ran found nothing in the files that were read.
- **A live finding set aside is about one setting, as it was.** The entry names the account, the setting, and what the finding said. When the setting changes, or `cv` words it differently, the finding counts again.
- **A drift finding compares two things.** With `--app`, `cv live` sets the account beside your Terraform plan. Drift says the two differ, and not which one is right.
- **A seal shows less than it seems to.** `cv verify` says whether a report is as `cv` on that computer wrote it. The key for it is a file that anything running as you can read, your AI coding tool included. So it shows the report was not changed by accident, and cannot show that the tool did not change it and seal it again. For a report you hand to someone else, run `cv check` where the tool cannot reach, such as in your pipeline, and keep the report from there.
