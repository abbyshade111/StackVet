# ConfigVet part 5: drift and the joins between layers, once the files and a live account can both be read

**Status:** partly done: drift between the files and a live account

Filed 22 November 2026, at the owner's word ("file the rest of the items"). Part 5 of ADR-157's build order (the design
entry `docs/design/0396-configvet-a-companion-for-an-app-s-deployment-configuration.md`, "Proposed order of the build"), after part 4's two live providers (0717, GitHub; 0732, Cloudflare).

- **Drift:** a setting in the repository's files that differs from the live account is a finding of its own (ADR-157,
  point 6): the files are what someone intended, and the account is what is running. Neither side is taken as right.
- **The joins between layers** the design entry names ("What ConfigVet looks for"), each a finding only where both
  layers were read: the app trusts `X-Forwarded-For` with nothing in front that sets it; a secret the code reads that
  no layer defines; Cloudflare's SSL mode Flexible while the app's HSTS promises encryption end to end; a Dockerfile
  that drops root under a pod spec that sets `runAsUser: 0` (the last may already be part 2's rule; check first).
- **Before any code:** which pairs of a file setting and a live setting name the same thing, each from both sides'
  documentation, recorded on ADR-157; a pair whose two readings cannot be matched with certainty is not assessed.
- **Check:** each join and each drift pair has a test with both sides given, and one with either side missing, which
  says not assessed, never a pass.
- **Order,** after 0732.

## Proposed record, 9 December 2026 (Status: proposed)

At the owner's word, joins come first and drift after. Read for this record on 9 December 2026: Django's own
documentation source (`docs/ref/settings.txt` and `docs/ref/middleware.txt` on Django's main branch), Cloudflare's
Flexible mode page (developers.cloudflare.com/ssl/origin-configuration/ssl-modes/flexible/), and Cloudflare's page on
the headers it sends an origin (developers.cloudflare.com/fundamentals/reference/http-headers/).

**What ties two layers together.** A join needs certainty that both readings are about the same running thing:

- **A compose service and its Dockerfile:** `build:` names it. Already followed by part 2.
- **A compose service and the app's code:** the service's `build:` context holds the Django `settings.py`.
- **A folder and a Cloudflare zone:** nothing in the files says which zone serves the app, so the owner says so:
  `cv live cloudflare <zone> --app <folder>` reads the folder's files as `cv check` does, offline, beside the zone.
  `cv check` stays without a connection of its own.
- **A Kubernetes image and a Dockerfile:** there's no tie. The image is named by whatever builds it, outside the
  files, so no join is made through it.

**The first round of joins.** Each is a finding only where both layers were read. With either one missing, it is not
assessed and says which is missing, never a pass.

- **Join 1: `X-Forwarded-Proto` trusted, with the app's port open to anyone.** `settings.py` sets `SECURE_PROXY_SSL_HEADER`,
  and the compose service that builds the app publishes its port on the host (`ports:`). Django's text says to set it
  only where the proxy sets or strips the header, and a client that reaches the published port goes around any proxy.
  So it can send `X-Forwarded-Proto: https` over plain HTTP and be taken for HTTPS. Django uses that judgment for its
  CSRF protection. Where the port is not published, or is bound to `127.0.0.1`, it is not a finding.
  - Narrowed from the design entry's `X-Forwarded-For`: Django does not read that header for the client's address, so
    the header Django trusts by a setting is the one checked. Express's `trust proxy` is set in code, which `cv` does
    not read, so it is not assessed.
- **Join 2: A secret the code falls back on that no layer sets.** `settings.py` reads `SECRET_KEY` from the environment with
  a value written in the code as the fallback (`os.environ.get("SECRET_KEY", "...")`), and the compose service that
  builds the app does not set `SECRET_KEY`. The app then runs with the key in the code, and Django's text says
  "Running Django with a known SECRET_KEY defeats many of Django's security protections".
  - It is a finding only where every layer `cv` reads that could set it was read in full. An `env_file` it could not
    read, a bare name passed through from the host (`- SECRET_KEY`), or a variable in the file left to the shell
    makes it not assessed.
  - The value is never shown, only its name, as `sv` shows a secret.
- **Join 3: Flexible SSL under the app's HSTS.** The zone's SSL mode is Flexible, a proxied record serves the app (backlog
  0739's DNS read), and `settings.py` sets `SECURE_HSTS_SECONDS` above 0 with `SECURE_PROXY_SSL_HEADER`.
  - Under Flexible, Cloudflare reaches the origin over plain HTTP. Django sends HSTS only on responses it judges
    HTTPS, and Cloudflare sends the visitor's protocol as `X-Forwarded-Proto`, so with that setting Django sends HSTS.
    The browser is promised encryption all the way, but the last leg is plain HTTP.
  - Without `SECURE_PROXY_SSL_HEADER`, Django sends no HSTS through Flexible, so there's nothing to join. The zone's
    own HSTS setting under Flexible is part 4's (`cv.cloudflare-hsts-weak`).
- **Join 4: A pod or service run as root over a Dockerfile that drops root:** already part 2's `cv.container-root`. A
  compose service's `user:` or a pod's `runAsUser` decides over the Dockerfile's `USER`, and `build:` is followed.
  Kubernetes has no tie to a Dockerfile (above), so nothing is added.

**Citations:** none in this round's proposal. Each join's citation is read from ASVS 5.0's text in the pull request
that builds it, and left uncited where none speaks to it.

**Check:** each join has a test with both layers given that finds it, one with the safe setting that doesn't, and
one with each layer missing that says not assessed. Each guard is broken once to see its test fail.

## Proposed record for drift, 10 December 2026 (Status: proposed)

Asked which settings the first round of drift compares, the owner chose everything that has a pair on both sides (10
December 2026). Drift is a setting the folder's files intend that differs from what the live account holds (ADR-157,
point 6); neither side is taken as right, and it is a finding of its own.

**The files' side is a Terraform plan as JSON**, read as `cv check` reads one (backlog 0736): `planned_values`, which
is what the files intend. `cv` does not read Terraform's own `.tf` files. A plan is made at a moment, so the report
names the plan's file and says drift is against what the plan held.

**How a plan is tied to a live account.** A pair is compared only where the tie is certain; otherwise it is not
assessed, and the report says why.

- **Cloudflare:** a resource's `zone_id` in `planned_values` equals the zone's ID that `cv live cloudflare` looked up.
  A `zone_id` the plan leaves unknown (a zone made in the same plan) ties only through a `cloudflare_zone` in the same
  plan whose `name` is the zone.
- **GitHub:** a resource's `repository` (`repository_id` for `github_branch_protection`) equals the live repository's
  name, and the provider's `owner` is written in the plan's configuration and equals the live owner. The provider's
  documentation says the `GITHUB_OWNER` environment variable can also set it, so an owner not written in the plan
  leaves the tie unknown.
- **How it is run:** `cv live cloudflare <zone> --app <folder>` (already there for the joins) and a new
  `cv live github <owner>/<repo> --app <folder>`. `cv check` keeps no connection of its own.

**The pairs.** Each was read from both sides' documentation on 10 December 2026: the Terraform providers' resource pages
(Cloudflare provider v5.30.0's `zone_setting` and v4's `zone_settings_override`; GitHub provider's resource pages on
its main branch) and the live APIs `cv live` already reads.

| Live setting | Terraform |
|---|---|
| Cloudflare `ssl`, `min_tls_version`, `tls_1_3`, `always_use_https`, `automatic_https_rewrites` | `cloudflare_zone_setting` with that `setting_id` and its `value` (v5); `cloudflare_zone_settings_override`'s `settings` attribute of the same name (v4) |
| Cloudflare `security_header` (HSTS: `enabled`, `max_age`, `include_subdomains`, `preload`, `nosniff`) | v5's `value.strict_transport_security`; v4's `settings.security_header` |
| GitHub default workflow token, Actions approving pull requests | `github_workflow_repository_permissions`: `default_workflow_permissions`, `can_approve_pull_request_reviews` |
| GitHub Actions enabled, allowed actions, SHA pinning | `github_actions_repository_permissions`: `enabled`, `allowed_actions`, `sha_pinning_required` |
| GitHub secret scanning, push protection, private | `github_repository`: `security_and_analysis`'s two `status` values, `visibility` |
| GitHub default branch | `github_branch_default`'s `branch` |
| A ruleset, matched by name and target | `github_repository_ruleset`: `enforcement`, and the rule types it holds |
| Classic protection's reviews, on the default branch | `github_branch_protection` whose `pattern` is the default branch's name exactly: `required_pull_request_reviews` there or not |
| An environment, matched by name | `github_repository_environment`: how many reviewers, `prevent_self_review`, and where it deploys from (any branch, protected branches, or custom) |

**Not paired, so not assessed:**
- Cloudflare's `ssl_automatic_mode` and cache rules: no Terraform attribute was read for them.
- GitHub's fork approval: the provider has no resource for it.
- An environment's `wait_timer`: the provider's page gives no unit, though GitHub's API says minutes.
- A ruleset's `required_code_scanning`: neither page ties it to the API's `code_scanning` in words. A ruleset holding
  it, or a rule type the provider's page does not name alike, has its rule types not assessed; its `enforcement` is
  still compared.
- A ruleset or environment the plan holds and the account does not is drift. The other way round is not: Terraform
  leaves alone what it does not manage, and the account's list includes the organization's own rulesets.
- A setting the plan leaves out is not drift: the files intend nothing for it.

**Check:** each pair has a test with both sides agreeing (nothing said), differing (a finding), and each side missing
(not assessed). Each tie has a test where it does not hold. Each guard is broken once to see its test fail.
