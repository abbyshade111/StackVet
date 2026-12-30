# cv reads no Terraform source, CloudFormation, Helm, Kustomize, systemd, Traefik, or wrangler files

**Status:** partly done: Helm charts and Kustomize overlays are read. What is left is items of its own: Terraform source (1039), wrangler, CloudFormation, systemd, and Traefik files (1036), and an overlay's inline and JSON patches (1037)

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, ConfigVet 8). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each format is a reader of
its own.

**What happens.** `cv` reads a Terraform plan as JSON, which the person must make first, and none of the other formats
an app is deployed with.

**What to do.** Readers in the order people use them: Helm and Kustomize output, raw Terraform, `wrangler.toml`, then
the rest.
