# cv calls a Kubernetes or ECS container that adds back a default capability High

**Status:** done, 31 December 2026

**Found,** building backlog 0820 on 31 December 2026.

**What happens.** `cv.kubernetes-capabilities-kept` tells a person to drop every capability. Someone who does, and adds back the few their image needs (`drop: [ALL]`, `add: [CHOWN, SETUID, SETGID]`), then draws a
High finding from `cv.kubernetes-privileged`, where one who dropped nothing draws a Low one. `cv.ecs-privileged` does the same for `linuxParameters.capabilities.add`. Compose's twin did too, until backlog 0820.

**What to do.** Adding a capability the container has anyway hands it nothing, so it should not be High. For Kubernetes the list is the one its baseline level allows to be added, which is Docker's 14 without
`NET_RAW`; which of them a node's own runtime gives by default is not in the manifest. For ECS it is Docker's own. `given_anyway` in `crates/cv-rules/src/hardening.rs` has the 14. The restricted level allows only `NET_BIND_SERVICE` back, so
something Low should still say so. ADR-157's entry of 29 December 2026 lists this among what was not done, so it gets a dated entry.

**The plan** (31 December 2026). In `cv.kubernetes-privileged`, a capability of the baseline level's list is no longer named; `NET_RAW`, which that level does not list, stays High. In its place `cv.kubernetes-capabilities-kept`, which
now leaves what is added back to the other rule, says it itself: Low, for a container that drops them all and adds back anything of that list but `NET_BIND_SERVICE`. In `cv.ecs-privileged`, the 14 Docker gives are no longer named.
What each engine does with a name in small letters, or with `CAP_` before it, is looked up before either list is used on it. The record is a dated entry of ADR-157.

**Built** (31 December 2026) as planned, with one thing more: `allowPrivilegeEscalation: false` is credited in part beside a capability the baseline level allows, as compose's is. ADR-157, Later, 31 December 2026, has the reasons.
