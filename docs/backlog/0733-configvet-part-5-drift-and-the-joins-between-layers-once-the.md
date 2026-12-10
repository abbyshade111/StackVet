# ConfigVet part 5: drift and the joins between layers, once the files and a live account can both be read

**Status:** partly done: join 3 (Flexible SSL under the app's HSTS, through cv live cloudflare <zone> --app <folder>) with backlog 0739; drift between the files and a live account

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
