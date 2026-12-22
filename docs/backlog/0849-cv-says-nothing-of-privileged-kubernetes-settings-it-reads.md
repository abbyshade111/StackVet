# cv says nothing of privileged Kubernetes settings it reads past

**Status:** claimed by review-fixes, 22 December 2026

Found 22 December 2026 by the review of StackVet, ConfigVet and AgentVet at the owner's word, checked against `main` at `7fb6aee`; the owner asked for this and the four items beside it (0845 to 0849) to be fixed.

**What happens.** `cv` reads only a Kubernetes container's image, environment, `runAsUser`, and `runAsNonRoot`, so
`privileged: true`, `hostNetwork`, and added capabilities get no rule and no not-assessed line, and a pod with
`runAsUser: 1000` and `privileged: true` is credited as not running as root. Without the outside tools installed, a
privileged deployment looks clean. 0820 named what is read past for compose and Dockerfiles only.

**What to do.** Flag privileged containers, host namespaces, and added capabilities in Kubernetes, never credit
"not root" to a privileged container, and list the other Kubernetes settings as read past.
