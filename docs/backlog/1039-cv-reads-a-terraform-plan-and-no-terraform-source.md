# cv reads a Terraform plan and no Terraform source

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** building backlog 0905 on 30 December 2026, which was about every format `cv` does not read. Helm and Kustomize
were built first.

**What happens.** `cv` reads a Terraform plan as JSON, which the person must make first with `terraform plan` and
`terraform show -json`, and that needs their cloud account. A folder with only `.tf` files is told that no deployment file
was found.

**What to do.** A reader of Terraform's own language for what is written out in full, with a value that comes from a variable,
a module, or a function not assessed, as a Helm template is read (ADR-157, Later, 30 December 2026). At the least, say that
the `.tf` files are there and were not read. `Cargo.lock` is code-owned, so a grammar brought in as a new dependency goes
through a session on the owner's Mac; a small reader written here, as nginx's and the Caddyfile's are, does not.
