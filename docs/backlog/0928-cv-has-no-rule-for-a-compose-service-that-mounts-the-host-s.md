# cv has no rule for a compose service that mounts the host's own folders

**Status:** claimed by cloud session zen-edison, 25 December 2026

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
