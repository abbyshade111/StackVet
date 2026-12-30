# cv reads no wrangler file, CloudFormation, systemd unit, or Traefik file, and says nothing of one it meets

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** building backlog 0905 on 30 December 2026, which was about every format `cv` does not read. Helm and Kustomize
were built first.

**What happens.** An app deployed with one of these is told that no deployment file was found, with no word that the file was
seen.

**What to do.** First name such a file among what was not examined, with the reason. Then a reader for each that has a
setting worth a rule, in the order people use them: `wrangler.toml` and `wrangler.jsonc`, CloudFormation, systemd, and Traefik.
