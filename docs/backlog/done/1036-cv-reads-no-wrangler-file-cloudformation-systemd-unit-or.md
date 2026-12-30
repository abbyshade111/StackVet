# cv reads no wrangler file, CloudFormation, systemd unit, or Traefik file, and says nothing of one it meets

**Status:** done, 2026-12-30

**Found,** building backlog 0905 on 30 December 2026, which was about every format `cv` does not read. Helm and Kustomize
were built first.

**What happens.** An app deployed with one of these is told that no deployment file was found, with no word that the file was
seen.

**What to do.** First name such a file among what was not examined, with the reason. Then a reader for each that has a
setting worth a rule, in the order people use them: `wrangler.toml` and `wrangler.jsonc`, CloudFormation, systemd, and Traefik.

**Built, 30 December 2026.** Each of the four is named where it is met, and CloudFormation is read for its Amazon ECS containers. The rest are
items of their own: systemd (backlog 1053), Traefik (backlog 1051), and giving the outside tools a template (backlog 1052). No setting of
wrangler's was found worth a rule. The record is ADR-157, Later, 30 December 2026.
