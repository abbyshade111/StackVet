# cv has no rule for a privileged ECS container or a task that shares the host's namespaces

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** building backlog 1039 on 30 December 2026.

**What happens.** `cv` reports a privileged container in a compose file and a Kubernetes manifest, and not in an Amazon ECS task,
from a plan or from a `.tf` file. It takes away the credit for not running as root, and a `.tf` file's report names
`privileged` as read past. A task's `pid_mode = "host"`, `ipc_mode = "host"`, `network_mode = "host"`, and a volume with a
`host_path` are the same kind of thing. From a plan, none of them is even named.

**What to do.** One rule, as `cv.compose-privileged` is, for both layers, with each setting's text read in AWS's own
documentation first. At the least, name what a plan's task sets that no rule speaks of.
