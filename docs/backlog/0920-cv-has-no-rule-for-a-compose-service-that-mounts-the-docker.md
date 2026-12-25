# cv has no rule for a compose service that mounts the Docker socket or the host's own folders

**Status:** claimed by cloud session zen-edison, 25 December 2026

**Found,** 25 December 2026, while filing backlog 0919 (a privileged compose service has no rule); checked the same day
against `main` at `bce3d26`.

**What happens.** A compose service with `volumes: ["/var/run/docker.sock:/var/run/docker.sock"]` can start any
container it likes on the host, a privileged one among them, so it holds the host as surely as a privileged service
does. `cv check` names `volumes` among the settings it read past, with no rule for them, and has no finding. The same
holds for a service that mounts the host's own folders (`/`, `/etc`, `/proc`, `/sys`, `/var/lib/docker`). For
Kubernetes, kube-linter's `docker-sock` reports the socket when it is installed (`data/cv-adapters.json`); no outside
tool `cv` runs reads a compose file.

**Why it is an item of its own.** It needs a reader of `volumes` that 0919 does not: the short form
(`HOST:CONTAINER[:MODE]`), the long form (a map with `type`, `source`, and `target`), a named volume against a host
path, the socket's other places (`/run/docker.sock`, a rootless socket under `$XDG_RUNTIME_DIR`, Podman's), a path
written with a variable, and a read-only mount, which still lets the service give Docker orders. And once `volumes` is
read for the socket it can no longer be named whole as read past, so the reader must still say which mounts no rule
looked at.

**What to do.** A finding for a compose service that mounts the Docker socket, read-only or not, and a decision,
recorded, on the host's own folders; a mount written with a variable is not assessed. The mounts no rule looks at stay
named as read past. Kubernetes's `hostPath` volumes are the same question and belong with backlog 0904.
