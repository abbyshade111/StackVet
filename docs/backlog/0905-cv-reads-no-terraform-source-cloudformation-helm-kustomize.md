# cv reads no Terraform source, CloudFormation, Helm, Kustomize, systemd, Traefik, or wrangler files

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, ConfigVet 8). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each format is a reader of
its own.

**What happens.** `cv` reads a Terraform plan as JSON, which the person must make first, and none of the other formats
an app is deployed with.

**What to do.** Readers in the order people use them: Helm and Kustomize output, raw Terraform, `wrangler.toml`, then
the rest.
