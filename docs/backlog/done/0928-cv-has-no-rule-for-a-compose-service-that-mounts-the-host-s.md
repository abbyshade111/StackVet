# cv has no rule for a compose service that mounts the host's own folders

**Status:** done, 25 December 2026

**Found,** 25 December 2026, while building backlog 0920 (a compose service that mounts the Docker socket), which
named this beside the socket and left it as a decision to record; checked the same day against that build.

**What happens.** A compose service that mounts the host's own folders can read or change the host itself: `/etc`
(its accounts and scheduled jobs), `/proc` and `/sys` (its kernel's settings), `/dev` (its disks), `/boot`, `/root`,
and `/var/lib/docker` (every container's files). `cv check` names each such mount as read past, with no rule for it
(`volumes: /etc:/host-etc`), and has no finding. Backlog 0920 finds only the mounts that hand over the Docker socket:
the socket itself, and `/`, `/run`, and `/var/run`, which hold it.

**Why it is an item of its own.** Unlike the socket, a read-only mount of one of these is not the same as a writable
one: `/etc` read-only lets the service read the host's files, not change them. And some tools are for exactly this: a
monitoring agent reads `/proc` and `/sys` read-only by design. So a rule needs a list of folders, a severity for
writable and for read-only, and words that do not call a monitoring agent's mounts a fault, and `cv` has no way yet
to set a finding aside with a reason (backlog 0903).

**What to do.** Decide the list and the two severities, with a record, and build the rule; a source written with a
variable is not assessed. A compose file's own named volume bound to a host path (top-level `volumes:` with
`driver_opts` and `device`) is not read either, and belongs here.

**Built, 25 December 2026,** at the owner's word. Decided (ADR-157, Later, 25 December 2026):

- **Two rules, since a rule has one severity.** `cv.compose-host-folder-writable` (High, CWE-668) finds a mount of a
  listed folder that is not read-only. `cv.compose-host-folder-readable` (Medium, CWE-668) finds a read-only mount of
  a listed folder that holds what is private to the host. Neither cites a requirement.
- **The list.** Private, so a finding read-only too: `/etc`, `/etc/shadow`, `/etc/gshadow`, `/etc/ssh`, `/root`,
  `/root/.ssh`, `/home`, `/var`, `/var/lib`, and Docker's, containerd's, and the kubelet's own folders. A finding
  only when writable: `/proc`, `/sys`, `/dev`, `/boot`, the folders of the host's programs, `/etc/passwd`,
  `/etc/group`, `/etc/sudoers`, and what the host runs as root (cron, systemd).
- **A monitoring agent's read-only `/proc` and `/sys` are no finding,** and stay named as read past. A log shipper's
  read-only mount of Docker's folders is a Medium finding whose words say it is mounted so on purpose.
- **A folder that may be the app's own is not on the list** (`/etc/nginx`, `/home/ana/app`, `/var/www`), and stays
  named as read past.
- **A named volume the file binds to a path of the host** (`driver_opts` with `o: bind` and a `device`) is read as
  that path, for these rules and for the Docker socket's.
- A mode `cv` cannot read is not assessed, never read as read-only.

Tests: `crates/cv-rules/src/compose_host_folder_tests.rs` and `crates/cv-cli/tests/check_compose_host_folder.rs`;
each of twelve guards was taken out in turn and at least one test failed each time. Left out, as backlog 0929: the
person's own keys (`~/.ssh`, `~/.aws`, `~/.kube`).
