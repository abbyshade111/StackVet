# cv follows no local value or named file in Terraform source

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** building backlog 1039 on 30 December 2026.

**What happens.** Containers in a `locals` block of the same folder (`jsonencode(local.containers)`), or in a file named as it is
written (`file("web.json")`), are both there to read, and `cv` names them as not read. So is a file for `templatefile`.

**What to do.** Follow a local value that is written out, minding override files and a value that names itself. Read a file named
by `file("...")` or `file("${path.module}/...")` when it is in the folder, through `sv_frameworks::plain`, and
place a finding on its own line there. A template for `templatefile` reads as JSON in a text does. A variable's
default stays unread: what is deployed may be given another. `terraform_source_tests.rs` says what is named today.
