# Of Traefik, cv does not judge whose headers it believes

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** building backlog 1051 on 30 December 2026. `cv` reads Traefik's settings and judges three. Others in the same places say whose
word Traefik takes for who a visitor is. From the source of Traefik 3.8.3:

- `entryPoints.<name>.forwardedHeaders.insecure` has it keep the `X-Forwarded-For` and `X-Forwarded-Proto` any visitor sends, and
  `proxyProtocol.insecure` has it take a visitor's address from whoever connects. Both are off unless set.
- `forwardAuth` takes out a visitor's own copy of each header in `authResponseHeaders` before the sign-in service's is put in, and of no other
  header. So a header the app reads and the list does not name is passed on as the visitor wrote it. That is the question
  `cv.identity-header-passed-on` asks of nginx and Caddy.

**Also not read:** Traefik started by a systemd service, by an ECS task, or by a Dockerfile's own `CMD`, and the values given to its Helm chart.

**Before building,** find which requirement each speaks to, by its text: a proxy in front of Traefik can be the reason `forwardedHeaders` is set.
