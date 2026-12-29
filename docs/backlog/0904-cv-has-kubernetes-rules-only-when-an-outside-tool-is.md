# cv has Kubernetes rules only when an outside tool is installed

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, ConfigVet 7). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is a family of new rules.

**What happens.** The Pod Security Standards are checked by kube-linter and Checkov when they are installed. Without
them a privileged pod draws only the two rules backlog 0854 touched, and init containers were missed until then.

**What to do.** The baseline and restricted standards as `cv`'s own rules, init and ephemeral containers included.
