# `sv` in a container with two outside tools, Semgrep and Bandit, for somebody who is not going to install them (backlog
# 0896, ADR-182). It adds them to the image the `Dockerfile` at the repository root makes, and changes nothing else in it.
#
#   docker build -t stackvet-sv-tools tools-image
#
# It is run with `--network none` like the other. Semgrep reads its rules from `/semgrep-rules`, a folder the person
# downloaded them to and gives the container read-only (`-v "$HOME/semgrep-rules:/semgrep-rules:ro"`). They are not in the
# image: the Semgrep Rules License lets a person use them, and not a project hand them on. Without them Semgrep is
# reported as not run, with where to get them, and is never left to look for them on the network.
#
# Not in it: Brakeman and CodeQL, whose licenses the owner accepted on the condition that `sv` ships neither, and gosec,
# which reaches no requirement Semgrep does not and would bring the whole Go toolchain.
ARG SV_IMAGE=ghcr.io/abbyshade111/stackvet-sv
FROM ${SV_IMAGE}
USER root
COPY requirements.txt /opt/outside-tools/requirements.txt
# Ready-built packages only (`--only-binary`): none of a package's own install code runs, here or in CI. Both programs
# are asked their version, so an image whose tools cannot start is never made.
#
# `--no-deps`, because the list holds a newer `mcp` and `wcmatch` than Semgrep asks for: the ones it asks for have known
# vulnerabilities, and pip would refuse the list (backlog 1019). `pip check` then looks at what pip was told not to, and
# those two are the only thing it may say, word for word as Semgrep asks today: a package missing, or any other version that
# does not fit, stops the build. So does a Semgrep that asks for another `mcp` or `wcmatch`, which is when to look at whether
# pyproject.toml still has to hold them (backlog 1017).
RUN apt-get update \
 && apt-get install -y --no-install-recommends python3 python3-venv \
 && rm -rf /var/lib/apt/lists/* \
 && python3 -m venv /opt/outside-tools/venv \
 && /opt/outside-tools/venv/bin/pip install --no-cache-dir --disable-pip-version-check --require-hashes \
      --only-binary :all: --no-deps -r /opt/outside-tools/requirements.txt \
 && ! /opt/outside-tools/venv/bin/pip check --disable-pip-version-check \
      | grep -vE '^(No broken requirements found\.|semgrep [0-9.]+ has requirement (mcp==1\.29\.0|wcmatch~=8\.3),)' \
 && SEMGREP_ENABLE_VERSION_CHECK=0 /opt/outside-tools/venv/bin/semgrep --version \
 && /opt/outside-tools/venv/bin/bandit --version \
 && mkdir /semgrep-rules
# `HOME` is a folder anybody can write to, as the GitHub Action gives it: Semgrep keeps its settings and its log there and
# does not start without them. Started with `--user`, as on Linux, the container has a user it does not know, whose `HOME`
# Docker makes `/`. What is written there goes with the container.
ENV PATH="/opt/outside-tools/venv/bin:${PATH}" \
    SV_SEMGREP_RULES=/semgrep-rules \
    HOME=/tmp
LABEL org.opencontainers.image.title="StackVet, with Semgrep and Bandit"
USER 10001:10001
