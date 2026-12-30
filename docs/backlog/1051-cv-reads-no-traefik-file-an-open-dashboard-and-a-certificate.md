# cv reads no Traefik file: an open dashboard and a certificate not checked

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** building backlog 1036 on 30 December 2026. `cv` names a Traefik file as one it has no reader for.

**What it could judge,** from the documentation in Traefik 3.8.3's source:

- `api.insecure` puts Traefik's dashboard and API on a port with no sign-in. It is off unless set.
- `insecureSkipVerify` has Traefik not check the certificate of the server it sends requests to. It is off unless set.
- `minVersion` in the TLS options. Where none is set, Traefik takes TLS 1.2, so only an older one written out is a finding.

**What makes it wrong if not looked at.** The same settings can be given as flags in a compose file's `command` or as environment variables,
and routes as labels on a container, so a file with none of these says little by itself. A dynamic file can be a template that Traefik fills in.
Traefik's own Kubernetes kinds (`IngressRoute`, `ServersTransport`) hold them too. The rule for a name a proxy passes on
(`cv.identity-header-passed-on`) would want the same for Traefik's `forwardAuth`.
