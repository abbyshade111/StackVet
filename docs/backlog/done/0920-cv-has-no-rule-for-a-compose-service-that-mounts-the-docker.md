# cv has no rule for a compose service that mounts the Docker socket or the host's own folders

**Status:** done, 25 December 2026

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

**Built, 25 December 2026,** at the owner's word. A new rule, `cv.compose-docker-socket` (High, CWE-250, citing no
requirement), finds a compose service that mounts the Docker socket, read-only or not, in the short form or the long:
any source named `docker.sock` (a rootless one under a variable's folder among them), Podman's `podman.sock`, Docker's
named pipe on Windows, and `/`, `/run`, or `/var/run`, which hold the socket. A source whose last part is a variable
is not assessed, whatever its default says. `volumes` is no longer named whole as read past: each mount that is not
the socket is named by itself (`volumes: ./data:/data`), and a service with no socket among mounts that were all read
draws no line from the rule (ADR-157, Later, 25 December 2026). **The host's own folders, decided:** those that hold
the socket are findings here; the rest (`/etc`, `/proc`, `/sys`, `/dev`, `/var/lib/docker`) are not, since a
read-only mount of one is not what a writable one is, and are backlog 0928. Tests:
`crates/cv-rules/src/compose_docker_socket_tests.rs` and `crates/cv-cli/tests/check_compose_docker_socket.rs`; each
guard was taken out in turn and at least one test failed each time. Not read: containerd's and CRI-O's sockets, a
link on the host that leads to the socket, and a named volume bound to the socket's path at the top of the file.
