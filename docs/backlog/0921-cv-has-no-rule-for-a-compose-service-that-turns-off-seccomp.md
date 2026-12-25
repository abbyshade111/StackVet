# cv has no rule for a compose service that turns off seccomp or AppArmor, or is handed the host's devices

**Status:** claimed by cloud session zen-edison, 25 December 2026

**Found,** 25 December 2026, while filing backlog 0919 (a privileged compose service has no rule); checked the same day
against `main` at `bce3d26`.

**What happens.** Short of `privileged: true`, a compose file can take away most of what keeps a container apart, one
setting at a time, and `cv check` names each among the settings it read past, with no rule for them:

- `security_opt` with `seccomp:unconfined` or `apparmor:unconfined` (or `label:disable`), which turn off the filters
  on what the container may ask of the kernel.
- `devices`, which hands the container a device of the host, and `device_cgroup_rules`.
- `userns_mode: host`, `cgroup: host`, and `uts: host`, the host's namespaces that backlog 0919 does not read.
- `sysctls`, which changes kernel settings for the container.

**What to do.** Read each and decide, with a record, which is a finding and at what severity: an unconfined seccomp or
AppArmor profile is close to a privileged container, while a single device may be what the app is for. A value written
with a variable is not assessed. Kubernetes's own of these (`seccompProfile: Unconfined`, `procMount`) belong with
backlog 0904.
