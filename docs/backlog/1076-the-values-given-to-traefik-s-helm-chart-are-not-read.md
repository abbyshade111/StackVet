# The values given to Traefik's Helm chart are not read

**Status:** open

Left over from backlog 1067 (31 December 2026), which reads Traefik's routes in Kubernetes and the flags that start it.

Traefik is often installed in a cluster by its own Helm chart, from a `values.yaml` with names of the chart's own (`ports.web.forwardedHeaders.insecure`,
`additionalArguments`, `providers.kubernetesCRD.allowCrossNamespace`). `cv` reads none of them. So for such an app the five rules on Traefik say
nothing of how it is started, and a route with no sign-in in front of it is not assessed where it could be a finding.

To build it, read what the chart's templates make of each value, version by version, and compare with what the chart itself writes when it is filled in. The
chart's files are kept at `pkg-containers.githubusercontent.com`, which the cloud session that built 1067 could not reach; its source is the
public repository `traefik/traefik-helm-chart`.
