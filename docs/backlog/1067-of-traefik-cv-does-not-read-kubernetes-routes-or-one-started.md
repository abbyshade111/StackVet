# Of Traefik, cv does not read Kubernetes routes, or one started by systemd, ECS, or a Dockerfile

**Status:** claimed by cloud session funny-thompson, 2026-12-31

Found while building 1051 and 1060 (30 December 2026).

- **Routes in Kubernetes.** `cv` reads Traefik's `ServersTransport`, `Middleware`, and `TLSOption` objects, and of an `IngressRoute` only that it is
  there. So where `stackvet.toml` names the header a proxy signs people in with, each such route is named as not assessed. To judge one: the
  middlewares it names, the namespace they are in, `authResponseHeaders` of a `Middleware` object, and the
  `traefik.ingress.kubernetes.io/router.middlewares` annotation of a plain `Ingress`.
- **Traefik started another way:** by a systemd service, by an Amazon ECS task, or by a Dockerfile's own `CMD`, whose flags are the same ones
  `crates/cv-rules/src/traefik.rs` reads of a container.
- **The values given to its Helm chart,** which have names of their own.
