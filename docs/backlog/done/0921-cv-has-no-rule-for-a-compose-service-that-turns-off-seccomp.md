# cv has no rule for a compose service that turns off seccomp or AppArmor, or is handed the host's devices

**Status:** done, 25 December 2026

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

**Built, 25 December 2026,** at the owner's word, as planned with the owner first. Each setting, decided (ADR-157,
Later, 25 December 2026):

- **`security_opt`:** a new rule, `cv.compose-unconfined` (High, CWE-693, citing no requirement), finds seccomp or
  AppArmor `unconfined`, `label` `disable`, and `systempaths=unconfined`, which this item did not list. A profile or
  a label of the person's own, a variable, and an entry Docker has no option for are not assessed; a service that
  turns nothing off is not assessed either, for want of a default to credit.
- **`userns_mode: host`, `cgroup: host`, and `uts: host`** are three more of the host's namespaces for
  `cv.compose-privileged`.
- **`devices` and `device_cgroup_rules`:** a new rule, `cv.compose-host-devices` (High, CWE-250, citing no
  requirement), finds a disk of the host, the host's memory, or every device. Any other device is named as read past
  by itself (`devices: /dev/ttyUSB0:/dev/ttyUSB0`), since it may be what the app is for.
- **`sysctls`** gets no rule and is still named as read past: Docker refuses a kernel setting that would reach the
  host, and `cv` cannot say whether one of the container's own is right for the app.

Tests: `crates/cv-rules/src/compose_unconfined_tests.rs`, `crates/cv-rules/src/compose_host_devices_tests.rs`, and
`crates/cv-cli/tests/check_compose_unconfined_and_devices.rs`; each of eleven guards was taken out in turn and at
least two tests failed each time. Not read: what a profile of the person's own allows, `gpus`, and a disk under a
name of someone's own. Kubernetes's own of these are still backlog 0904.
