# cv gives Checkov and Trivy no Terraform source

**Status:** open

**Found,** building backlog 1039 on 30 December 2026.

**What happens.** `cv` reads a folder's `.tf` files and gives them to neither Checkov nor Trivy, though both read them and have
hundreds of rules for them, where `cv` has none for a bucket, a security group, or a database. Each tool's line in the
report says so.

**What to do.** Measure both first, with a module of several files, one that calls another in the folder, and one that calls a
module on the network: whether files given one by one still find each other's variables, whether either tool fetches a
module (the fence), which notes in a file hide a finding, and what each says of a file it could not read. Then hand them over
as `cv` hands over the plan.
