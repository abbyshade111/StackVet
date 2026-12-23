# cv credits a privileged or root container when the setting is spelled another way

**Status:** done, 23 December 2026

Found 23 December 2026 by the deep review of StackVet, ConfigVet, and AgentVet at the owner's word, checked against `main` at `a2d694c` and reproduced that day; the owner asked for the review's findings to be fixed in its order of priority. Written with its fix, not before: the repository is public, and `SECURITY.md` asks that a fault of this kind not be described in the open while it stands.

**What happens.** `cv` read a Kubernetes on-or-off setting as on only when it was the text `true`. Kubernetes' own reader takes `True`, `yes`, and `on` as well, so `privileged: True` with `hostNetwork: yes` was reported as "the manifest sets none of `privileged`…" and, with a `runAsUser`, credited as not running as root (backlog 0849 fixed the lowercase spelling the day before). In a Dockerfile and a compose file, the user was root only when it was the text `root` or `0`: `USER "root"`, `USER 00`, and compose's `user: "00"` were each "set, safe". A credit the file does not establish is the worst thing a checker can give.

**What to do.** Read each setting as the program that obeys it does, and when a value reads as neither, say it is not assessed, never that it is unset or safe.

**Built, 23 December 2026.** `kubernetes::boolean` reads every spelling YAML 1.1 has for the two; a value that is neither (a template's placeholder, say) is kept as written, is never "sets none", and when it is `privileged` keeps the container from being credited as not root. `user_named` takes the quotes off a user, reads a number as a number, and does not assess a user with characters no name or number has (ADR-157, Later, 23 December 2026). Tests: `crates/cv-rules/src/spellings_tests.rs`, whose first test is the control that a plain non-root container is still credited. With either reader put back, its tests fail.
