# cv has no rule for a compose service that is privileged

**Status:** done, 25 December 2026

**Found,** 25 December 2026, by the owner, trying the new `cv mcp` server by hand on a scratch folder holding a
Dockerfile and a compose file; checked the same day against `main` at `bce3d26`.

**What happens.** `cv check` on a compose file whose service has `privileged: true` lists `privileged` among the
settings it read past, with no rule for them, and has no finding. That is honest, but a privileged container is one of
the settings most worth a finding: it can reach the host's devices and its kernel. Three things make it worse than a
missing rule:

- A service with `user: "1000"` and `privileged: true` is credited as not running as root (`cv.container-root`, "set,
  safe"), as a Kubernetes container was before backlog 0849.
- `cap_add`, `pid: host`, and `ipc: host` are read past in the same way.
- `network_mode: host` is read, so it is not named as read past, but only the join `cv.proxy-header-open-port` asks
  about it, and that join runs only for a Django app. Alone it draws no line at all.

Kubernetes has all of these as one rule, `cv.kubernetes-privileged` (backlog 0849). No outside tool `cv` runs reads a
compose file (`data/cv-adapters.json`), so nothing else reports them either.

**What to do.** A rule for compose that mirrors the Kubernetes one: a finding for a service that is `privileged:
true`, adds a capability other than `NET_BIND_SERVICE` (`cap_add`), or shares the host's processes (`pid: host`),
memory (`ipc: host`), or network (`network_mode: host`), with plain words on what to do; and `cv.container-root` never
credits a privileged service as not root. A value written with a variable reads neither as on nor as off, so it is not
assessed, never "sets none". Cite a requirement only after reading its text. The Docker socket and the host's own
folders mounted into a service are backlog 0920, and `security_opt`, `devices`, and the namespaces left are backlog
0921: each needs a reader this one does not.

**Built, 25 December 2026.** A new rule, `cv.compose-privileged` (High, CWE-250, citing no requirement, after reading
ASVS 5.0 for one), finds a compose service that is `privileged: true`, adds a capability other than
`NET_BIND_SERVICE`, or sets `pid: host`, `ipc: host`, or `network_mode: host`; `cv.container-root` no longer credits a
privileged service as not root, whether its user is the compose file's or its Dockerfile's; a value `cv` cannot read
as on or off, a variable among them, is not assessed; and the four settings newly read are no longer named as read
past (ADR-157, Later, 25 December 2026). A service that writes none of them is not assessed, as for Kubernetes: the
table of defaults holds no entry to credit Docker's default with. Tests:
`crates/cv-rules/src/compose_privileged_tests.rs` and `crates/cv-cli/tests/check_compose_privileged.rs`; each guard was
taken out in turn and at least one test failed each time. Seen through `cv mcp` too, on the scratch folder the gap was
found with: "Needs attention (1)". Not built: the Docker socket and the host's folders (backlog 0920), and
`security_opt`, `devices`, and the namespaces left (backlog 0921).
