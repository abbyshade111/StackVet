//! ConfigVet's first rules (the owner's choice, 20 November 2026; backlog 0687):
//!
//! - [`NODE_ENV`]: an Express app's containers run with `NODE_ENV` unset or not `production`.
//! - [`SESSION_COOKIE_SECURE`] and [`CSRF_COOKIE_SECURE`]: a Django app's settings leave its cookies without `Secure`.
//! - [`CONTAINER_ROOT`]: a container runs as root.
//! - [`KUBERNETES_PRIVILEGED`]: a Kubernetes container is privileged, shares the host's namespaces, or adds a
//!   capability beyond those the standard's baseline level allows (backlog 0849 and 1083).
//! - [`KUBERNETES_HOST_PATH`] to [`KUBERNETES_NOT_RESTRICTED`]: the rest of Kubernetes' Pod Security Standards, read and
//!   judged in [`crate::pods`] (backlog 0904). They are written here because `tools/website.py` counts the rules by
//!   the ids in this file.
//! - [`COMPOSE_PRIVILEGED`]: a compose service is privileged, shares the host's namespaces, or adds a capability
//!   (backlog 0919).
//! - [`ECS_PRIVILEGED`] and [`ECS_HOST_PATH`]: an Amazon ECS container is privileged or adds a capability Docker does not give, its task
//!   shares the host's namespaces, or it mounts a part of the host that gives it the host. They are judged in
//!   [`crate::ecs`] (backlog 1045).
//! - [`COMPOSE_DOCKER_SOCKET`]: a compose service mounts the Docker socket (backlog 0920).
//! - [`COMPOSE_HOST_WRITABLE`] and [`COMPOSE_HOST_READABLE`]: a compose service mounts one of the host's own folders,
//!   and may change it, or may read what is private in it (backlog 0928).
//! - [`COMPOSE_KEYS`]: a compose service mounts a folder or file where keys or sign-ins are kept (backlog 0929).
//! - [`COMPOSE_SSH_AGENT`]: a compose service mounts an SSH agent's socket (backlog 0930).
//! - [`COMPOSE_UNCONFINED`]: a compose service turns off seccomp, AppArmor, SELinux's labels, or the cover over the
//!   system's own paths (backlog 0921).
//! - [`COMPOSE_CAPABILITIES_KEPT`], [`COMPOSE_ESCALATION`], and [`COMPOSE_READ_ONLY`]: what a compose service writes to
//!   have less than a container is given, judged in [`crate::hardening`] (backlog 0820).
//! - [`IMAGE_NO_DIGEST`]: a Dockerfile or a compose service names an image with no digest, judged in [`crate::images`]
//!   (backlog 0820).
//! - [`COMPOSE_HOST_DEVICES`]: a compose service is handed a disk of the host, its memory, or every device (backlog
//!   0921).
//!
//! Each is asked of every deployment unit and answers with one of the five outcomes. A setting left out is a finding
//! only when the table of defaults holds the default for the version in use; otherwise it is not assessed.

use crate::defaults::{KnownDefault, Table, Version};
use crate::dockerfile::{self, Effective};
use crate::outcome::{Assessed, Outcome, Place, Rule};
use crate::started::{self, Says};
use crate::unit::{Image, Layer, Unit};
use crate::{Dockerfile, Folder, env_file};
use sv_core::Severity;

/// `sv`'s rule for a Dockerfile's final stage setting a development mode (`sv-check`'s `launch::DEV_SERVER`), named
/// here as text so this crate does not build `sv`'s checks.
pub const SV_DEV_SERVER: &str = "config.development-server-started";

pub const NODE_ENV: Rule = Rule {
    id: "cv.express-node-env",
    setting: "NODE_ENV",
    // V13.4.2: debug modes off in production. V16.5.1: a generic message on an unexpected error, no stack trace.
    // Express outside production is its development mode, and its default error handler sends the stack trace.
    requirement_ids: &["V13.4.2", "V16.5.1"],
    cwe: &["CWE-489", "CWE-209"],
    severity: Severity::Medium,
    title: "An Express app runs without NODE_ENV=production",
    impact: "Express runs in development mode, and its default error handler sends the error's stack trace to \
             whoever made the request: file paths, library versions, and sometimes values from the code.",
    fix: "Set NODE_ENV=production where the container is run (the compose service's `environment`, the Kubernetes \
          container's `env`, the ECS container definition, or `Environment=` in a systemd service), or with \
          `ENV NODE_ENV=production` in the Dockerfile's final stage. Express takes only that spelling, in small letters.",
    scope: "Express's environment for",
};

pub const SESSION_COOKIE_SECURE: Rule = Rule {
    id: "cv.django-session-cookie-secure",
    setting: "SESSION_COOKIE_SECURE",
    // V3.3.1: cookies carry the Secure attribute (and a __Host- or __Secure- prefix, which this does not read).
    requirement_ids: &["V3.3.1"],
    cwe: &["CWE-614"],
    severity: Severity::Medium,
    title: "Django's session cookie is sent without the Secure attribute",
    impact: "A browser also sends the session cookie over plain HTTP, where anyone on the network path can read it \
             and take over the session.",
    fix: "Set SESSION_COOKIE_SECURE = True in the settings the production app runs with.",
    scope: "The Secure attribute of Django's session cookie, for",
};

pub const CSRF_COOKIE_SECURE: Rule = Rule {
    id: "cv.django-csrf-cookie-secure",
    setting: "CSRF_COOKIE_SECURE",
    requirement_ids: &["V3.3.1"],
    cwe: &["CWE-614"],
    severity: Severity::Low,
    title: "Django's CSRF cookie is sent without the Secure attribute",
    impact: "A browser also sends the CSRF cookie over plain HTTP, where anyone on the network path can read it.",
    fix: "Set CSRF_COOKIE_SECURE = True in the settings the production app runs with.",
    scope: "The Secure attribute of Django's CSRF cookie, for",
};

/// Flask's session cookie sent over plain HTTP too (backlog 0899).
pub const FLASK_SESSION_COOKIE_SECURE: Rule = Rule {
    id: "cv.flask-session-cookie-secure",
    setting: "SESSION_COOKIE_SECURE",
    requirement_ids: &["V3.3.1"],
    cwe: &["CWE-614"],
    severity: Severity::Medium,
    title: "The session cookie is not marked Secure",
    impact: "A browser sends the session cookie over plain HTTP as well as HTTPS, so anyone who can read the network can take over the session.",
    fix: "Set `SESSION_COOKIE_SECURE=True` on the app's `config` in production, and serve the app over HTTPS only.",
    scope: "The setting as it is written. That the app is served over HTTPS, and that no other setting overrides this one when it starts, is not seen.",
};

/// A Rails app that answers over plain HTTP (backlog 0899).
pub const RAILS_FORCE_SSL: Rule = Rule {
    id: "cv.rails-force-ssl",
    setting: "config.force_ssl",
    requirement_ids: &["V3.3.1", "V3.4.1", "V12.2.1"],
    cwe: &["CWE-319", "CWE-614"],
    severity: Severity::Medium,
    title: "Rails does not insist on HTTPS",
    impact: "Rails answers over plain HTTP, doesn't tell browsers to come back over HTTPS, and doesn't mark its cookies Secure, so anyone who can read the network can read a visitor's pages and take over their session. A proxy in front may do some of this instead.",
    fix: "Set `config.force_ssl = true` in `config/environments/production.rb`. Behind a proxy that ends HTTPS, set `config.assume_ssl = true` too, or have the proxy send `X-Forwarded-Proto`.",
    scope: "The setting as production's files write it. That the app is reached through HTTPS at all, and which of its requests are left out of the redirect, is not seen.",
};

/// A Laravel app that shows its errors to visitors (backlog 0899).
pub const LARAVEL_APP_DEBUG: Rule = Rule {
    id: "cv.laravel-app-debug",
    setting: "APP_DEBUG",
    requirement_ids: &["V13.4.2", "V16.5.1"],
    cwe: &["CWE-489", "CWE-209"],
    severity: Severity::High,
    title: "Laravel's debug mode is on",
    impact: "When something goes wrong, Laravel shows the visitor its debug page: the code that failed, the request, and the app's settings, which can include passwords and keys.",
    fix: "Set `APP_DEBUG=false` for the container that runs the app, and in its `.env` file on the server.",
    scope: "What the files give the app. A setting changed on the server is not seen.",
};

/// A Next.js server that fetches images from any host for anybody (backlog 0899).
pub const NEXT_IMAGE_HOSTS: Rule = Rule {
    id: "cv.next-image-hosts",
    setting: "images.remotePatterns",
    requirement_ids: &["V13.2.5"],
    cwe: &["CWE-918"],
    severity: Severity::Medium,
    title: "Next.js fetches images from any host",
    impact: "Anyone can have the server fetch an image from any address they choose, through `/_next/image`, which uses its bandwidth and its name. Before Next.js 16, that includes hosts that only the server can reach.",
    fix: "In `images.remotePatterns`, name each host the app shows images from, instead of `**`.",
    scope: "The hosts for images only. What else the app's own code fetches, and where a named host sends the request on to, is not seen.",
};

pub const CONTAINER_ROOT: Rule = Rule {
    id: "cv.container-root",
    setting: "the user the container runs as",
    // No ASVS 5.0 requirement asks this of a container; the finding cites none (the owner's choice, 20 November 2026).
    requirement_ids: &[],
    cwe: &["CWE-250"],
    severity: Severity::Medium,
    title: "A container runs as root",
    impact: "Whoever takes over the app's process holds root inside the container, which makes breaking out of it, \
             or changing what the image holds, much easier.",
    fix: "Add `USER` with an unprivileged user to the Dockerfile's final stage (the official node image has one, \
          `node`), or set `user:` in the compose service, `runAsNonRoot: true` and a non-zero `runAsUser` in the \
          Kubernetes securityContext, or `user` in the ECS container definition.",
    scope: "The user of",
};

pub const KUBERNETES_PRIVILEGED: Rule = Rule {
    id: "cv.kubernetes-privileged",
    setting: "privileged, the host's namespaces, and added capabilities",
    // No ASVS 5.0 requirement asks this of a container; like `CONTAINER_ROOT`, the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-250"],
    severity: Severity::High,
    title: "A Kubernetes container is privileged, shares the host's namespaces, or adds capabilities",
    impact: "Whoever takes over the app's process gets much of the node it runs on: a privileged container has the \
             host's devices and every capability, `hostNetwork` puts it on the node's own network, `hostPID` and \
             `hostIPC` let it see and signal the node's processes, `hostCgroupNamespace` shows it the node's own \
             resource groups, `hostProcess` runs a Windows container as a process of the node, and an added \
             capability such as SYS_ADMIN undoes much of what keeps a container apart.",
    fix: "Remove `privileged: true` and the added capabilities from the container's securityContext, and \
          `hostNetwork`, `hostPID`, `hostIPC`, `hostCgroupNamespace`, and `hostProcess` from the pod spec, unless the workload is a node agent that needs \
          them; an app does not.",
    scope: "The privileges of",
};

pub const COMPOSE_PRIVILEGED: Rule = Rule {
    id: "cv.compose-privileged",
    setting: "privileged, the host's namespaces, and added capabilities",
    // No ASVS 5.0 requirement asks this of a container (read again on 25 December 2026: V13.2.2's least privilege is
    // of the accounts backend components talk to each other with, and V15.2.5's is sandboxing as an extra guard
    // around dangerous functionality); like `KUBERNETES_PRIVILEGED`, the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-250"],
    severity: Severity::High,
    title: "A compose service is privileged, shares the host's namespaces, or adds capabilities",
    impact: "Whoever takes over the app's process gets much of the computer it runs on: a privileged container has \
             the host's devices and every capability, `network_mode: host` puts it on the host's own network, \
             `pid: host` and `ipc: host` let it see and signal the host's processes and share their memory, and an \
             added capability such as SYS_ADMIN undoes much of what keeps a container apart. `userns_mode: host` \
             undoes the setting that makes the container's root an ordinary user on the host, where the host has \
             it, and `cgroup: host` and `uts: host` show the container the host's own resource groups and share \
             the host's name with it.",
    fix: "Remove `privileged: true`, `pid: host`, `ipc: host`, `network_mode: host`, `userns_mode: host`, \
          `cgroup: host`, and `uts: host` from the service, and every capability under `cap_add` that the app \
          cannot run without; an app that answers requests needs none of them. To reach the app from outside, publish its port with `ports:` instead of sharing the host's network. \
          If a tool truly needs one thing from the host, give it that one thing (a single capability, or a single \
          device with `devices:`) rather than `privileged: true`.",
    scope: "The privileges of",
};

pub const ECS_PRIVILEGED: Rule = Rule {
    id: "cv.ecs-privileged",
    setting: "privileged, the host's namespaces, and added capabilities",
    // No ASVS 5.0 requirement asks this of a container (read with `COMPOSE_PRIVILEGED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-250"],
    severity: Severity::High,
    title: "An ECS container is privileged, shares the host's namespaces, or adds capabilities",
    impact: "Whoever takes over the app's process gets much of the container instance it runs on (the EC2 computer \
             Amazon ECS put it on): a privileged container has rights there like the root user's, `network_mode` \
             set to `host` puts it on that computer's own network, `pid_mode` and `ipc_mode` set to `host` let it \
             see and signal that computer's processes and share their memory, and an added capability such as \
             SYS_ADMIN undoes much of what keeps a container apart.",
    fix: "Remove `privileged` and the capabilities under `linuxParameters.capabilities.add` from the container \
          definition, and `pid_mode`, `ipc_mode`, and `network_mode` set to `host` from the \
          `aws_ecs_task_definition` (`PidMode`, `IpcMode`, and `NetworkMode` in a CloudFormation template); an app that answers requests needs none of them. For the network, set \
          `network_mode` to `awsvpc`, which gives the task an address of its own. Running the task on Fargate \
          takes the shared computer away: AWS allows none of these there but the capability SYS_PTRACE.",
    scope: "The privileges of",
};

pub const ECS_HOST_PATH: Rule = Rule {
    id: "cv.ecs-host-path",
    setting: "mountPoints of a volume with a host_path",
    // No ASVS 5.0 requirement asks this of a container (read with `COMPOSE_DOCKER_SOCKET`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-668"],
    severity: Severity::High,
    title: "An ECS container is handed a part of the host that gives it the host",
    impact: "The mount is a part of the container instance (the EC2 computer Amazon ECS runs the container on) that is \
             as good as the whole of it: the socket Docker takes orders on, a folder of its own system that the \
             container may change, or a place where keys are kept. Whoever takes over the app's process can then \
             take over that computer, and every other container on it, or sign in elsewhere with the keys.",
    fix: "Remove the volume's `host_path` (`SourcePath` in a CloudFormation template) and its mount. For data the app keeps, use a volume on Amazon EFS or Amazon \
          EBS, and for a key it needs, name it under `secrets`, from AWS Secrets Manager or Parameter Store. If \
          the task is an agent that truly needs the folder, mount only the part it needs, with `readOnly` set to \
          true, and keep it apart from anything the internet reaches.",
    scope: "The mounts of",
};

pub const COMPOSE_DOCKER_SOCKET: Rule = Rule {
    id: "cv.compose-docker-socket",
    setting: "volumes",
    // No ASVS 5.0 requirement asks this of a container (read on 25 December 2026, with `COMPOSE_PRIVILEGED`); the
    // finding cites none, as kube-linter's `docker-sock` is mapped to none in `data/cv-adapters.json`.
    requirement_ids: &[],
    cwe: &["CWE-250"],
    severity: Severity::High,
    title: "A compose service mounts the Docker socket",
    impact: "Whoever takes over the app's process can give Docker orders through the socket: start any container, \
             one that holds the whole computer among them, and read or change every other container and its data. \
             Mounting the socket read-only does not prevent this, because orders are sent through the socket, not \
             written to it.",
    fix: "Remove the mount from the service's `volumes`; an app that answers requests has no need to control \
          Docker. If a tool in the stack truly needs to (a proxy that finds the other containers by itself, say), \
          put a socket proxy between it and Docker that allows only the requests it needs, and keep that tool off \
          the internet.",
    scope: "The mounts of",
};

pub const COMPOSE_HOST_WRITABLE: Rule = Rule {
    id: "cv.compose-host-folder-writable",
    setting: "volumes",
    // No requirement asks this of an app's container (read on 25 December 2026, with `COMPOSE_UNCONFINED`); the
    // finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-668"],
    severity: Severity::High,
    title: "A compose service can change the host's own files",
    impact: "The mount hands the container a part of the computer it runs on, with leave to change it. Whoever \
             takes over the app's process can then add an account or a scheduled job, replace a program the \
             computer runs, change a setting of its kernel, reach into every other container's files, or add a \
             key or a startup file that lets them in as one of its users, and so take over the computer or an \
             account on it.",
    fix: "Remove the mount, or mount only the one folder the app needs: its own data, never `/etc`, `/var`, or \
          another folder the computer itself runs from. If the service only needs to read the folder, as a \
          monitoring agent or a log shipper does, add `:ro` to the mount (`read_only: true` in the long form), so \
          that it can read and not change.",
    scope: "The mounts of",
};

pub const COMPOSE_HOST_READABLE: Rule = Rule {
    id: "cv.compose-host-folder-readable",
    setting: "volumes",
    // As `COMPOSE_HOST_WRITABLE`: no requirement asks this of an app's container, and the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-668"],
    severity: Severity::Medium,
    title: "A compose service can read files that are private to the host",
    impact: "The mount is read-only, so the container cannot change the computer it runs on, but it can read what \
             the folder holds: the computer's password hashes and SSH keys, its users' own files, or every other \
             container's files and settings, with the secrets in them. Whoever takes over the app's process can \
             read them too. A backup tool or a log shipper is mounted this way on purpose; for one of those, this \
             finding says what it can reach.",
    fix: "If the app does not need the folder, remove the mount. If it needs a part of it, mount that part alone: \
          one folder of logs, or one settings file. If the service is a backup tool or a log shipper that needs \
          all of it, keep it off the internet and its image up to date.",
    scope: "The mounts of",
};

pub const COMPOSE_KEYS: Rule = Rule {
    id: "cv.compose-keys-mounted",
    setting: "volumes",
    // No requirement asks this of an app's container (read on 25 December 2026). ASVS 5.0's V13.3.1 and V13.3.2 are
    // about how the app keeps its own backend secrets, and whether a service needs the keys it is handed is not
    // something a compose file says. AISVS 1.0's C9.2.9 and C9.5.4 are about an agent's credentials. The finding cites
    // none.
    requirement_ids: &[],
    cwe: &["CWE-668"],
    severity: Severity::High,
    title: "A compose service is handed a folder or file where keys are kept",
    impact: "The mount puts keys or sign-ins from outside the app inside its container: SSH keys, the keys to a \
             cloud account, or the sign-in to a cluster, a registry, or a code host. Whoever takes over the app's \
             process can read them, whether the mount is read-only or not, and use them from anywhere, as the \
             person they belong to. A deploy tool is mounted this way on purpose; for one of those, this finding \
             says what it holds.",
    fix: "If the service does not need the keys, remove the mount. If it does, give it a key made for that one job \
          (a deploy key for one repository, or an account that can do only what the job needs) and mount that one \
          file, not a person's own folder of keys.",
    scope: "The mounts of",
};

pub const COMPOSE_SSH_AGENT: Rule = Rule {
    id: "cv.compose-ssh-agent",
    setting: "volumes",
    // As `COMPOSE_KEYS`: no requirement asks this of an app's container, and the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-668"],
    severity: Severity::Medium,
    title: "A compose service can use the SSH keys of the person who runs it",
    impact: "The mount is the socket of an SSH agent, the program that holds a person's unlocked SSH keys. The \
             container cannot copy the keys, but for as long as it runs it can ask the agent to sign in with them, \
             to other computers or to a code host, as that person. Whoever takes over the app's process can do \
             the same. Lending keys this way is safer than mounting the keys themselves, and a deploy tool does \
             it on purpose; for one of those, this finding says what it can use.",
    fix: "If the service does not sign in anywhere, remove the mount. If only building the image needs the keys, \
          lend the agent to the build alone (`ssh` under the service's `build`), so that the running service has \
          none. If the running service needs them, load into the agent only a key made for that one job.",
    scope: "The mounts of",
};

pub const COMPOSE_UNCONFINED: Rule = Rule {
    id: "cv.compose-unconfined",
    setting: "security_opt",
    // No requirement asks this of an app's container (read on 25 December 2026). ASVS 5.0's V15.2.5 is extra
    // sandboxing around functionality the app documents as dangerous, and V13.2.2 is about accounts. AISVS 1.0's
    // C4.1.1, C4.3.3, C9.3.1, and C10.1.3 ask for a sandbox around a model, an inference runtime, a tool, or an MCP
    // server, and cv cannot tell from a compose file that a service is one. The finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-693"],
    severity: Severity::High,
    title: "A compose service turns off one of the kernel's guards around its container",
    impact: "Docker runs a container behind a few guards: a filter on what it may ask of the kernel (seccomp), a \
             profile of what it may touch (AppArmor, or SELinux's labels on the systems that use them), and a cover \
             over the parts of `/proc` and `/sys` that speak for the whole computer. With one turned off, a flaw in \
             the app or in the kernel that the guard would have stopped can reach the computer the container runs \
             on, and the other containers on it.",
    fix: "Remove the `unconfined` and `disable` entries from the service's `security_opt`. If the app fails without \
          one, find the one request the guard refuses and allow only that, in a seccomp or AppArmor profile of your \
          own that starts from Docker's default, rather than turning the whole guard off.",
    scope: "The kernel's guards around",
};

pub const COMPOSE_CAPABILITIES_KEPT: Rule = Rule {
    id: "cv.compose-capabilities-kept",
    setting: "cap_drop",
    // `KUBERNETES_CAPABILITIES_KEPT`'s twin. No ASVS 5.0 requirement asks this of an app's container (read again on 31
    // December 2026, with `COMPOSE_UNCONFINED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-250"],
    severity: Severity::Low,
    title: "A compose service keeps capabilities it is given by default",
    impact: "A container starts with 14 of root's powers (capabilities): to change who owns a file, or to make \
             network packets by hand, say. An app that answers requests needs few of them or none. Whoever takes over a \
             process that runs as root has each one that was kept, and one that runs as another user can reach them \
             through a program in the image that is set to run as root.",
    fix: "Set `cap_drop: [ALL]` on the service. An app that runs as an ordinary user mostly needs nothing back. An image \
          that starts as root and then changes to another user, as the official Postgres and MySQL images do, does not \
          start without a few: add `cap_add: [CHOWN, DAC_OVERRIDE, FOWNER, SETGID, SETUID]` beside it. Start the service \
          once with the change before you rely on it.",
    scope: "The capabilities of",
};

pub const COMPOSE_ESCALATION: Rule = Rule {
    id: "cv.compose-privilege-escalation",
    setting: "no-new-privileges",
    // `KUBERNETES_ESCALATION`'s twin, and cites no requirement for the same reason.
    requirement_ids: &[],
    cwe: &["CWE-250"],
    severity: Severity::Low,
    title: "A compose service's processes can gain more privileges than they started with",
    impact: "A process that starts as an ordinary user can become root inside the container by running a program that is \
             set to run as root (`sudo`, or a flawed one the image happens to hold). It is one step on the way out of a \
             container for someone who has already taken over the app's process.",
    fix: "Add `no-new-privileges:true` to the service's `security_opt` list, with no space after the colon. An app that \
          answers requests works the same, unless it calls `sudo` or the like.",
    scope: "Whether more privileges can be gained in",
};

pub const COMPOSE_READ_ONLY: Rule = Rule {
    id: "cv.compose-read-only",
    setting: "read_only",
    // Never a finding: that an app can write to its own container's files is no weakness by itself, and ADR-157 turns
    // down "a finding because a hardening guide recommends it". A service that writes it is credited, for no requirement.
    requirement_ids: &[],
    cwe: &[],
    severity: Severity::Info,
    title: "A compose service can write to its own files",
    impact: "Whoever takes over the app's process can change the files of its image while the container runs.",
    fix: "Set `read_only: true` on the service, with a `tmpfs` or a volume for each folder the app writes to.",
    scope: "Whether the files of its image can be changed, and not those of a volume mounted over them, in",
};

pub const IMAGE_NO_DIGEST: Rule = Rule {
    id: "cv.image-no-digest",
    setting: "the image it starts from",
    // No requirement asks this (read on 31 December 2026). ASVS 5.0's V15.2.4 is about which place a component comes
    // from, which a tag says as well as a digest does, and V15.2.1 about how old one is. AISVS 1.0's pinning is of
    // models and of a GPU's firmware. The finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-494"],
    severity: Severity::Low,
    title: "An image is named with no digest, so what it holds can change",
    impact: "A tag such as `3.12-slim` is a name whoever publishes the image can move to another one. The next build or \
             pull can then hold other code, with nothing in your files to show it: a new version that breaks the app, \
             or one put there by someone who got into the publisher's account.",
    fix: "Write the digest after the tag, as in `python:3.12-slim@sha256:...`. `docker buildx imagetools inspect` \
          followed by the image's name and tag prints it. Have a tool such as Dependabot or Renovate propose each newer one: a digest that \
          nobody changes also keeps the old image's known weaknesses.",
    scope: "Whether what is fetched under one name can change, for",
};

pub const COMPOSE_HOST_DEVICES: Rule = Rule {
    id: "cv.compose-host-devices",
    setting: "devices and device_cgroup_rules",
    // No requirement asks this of an app's container (read on 25 December 2026, with `COMPOSE_UNCONFINED`); the
    // finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-250"],
    severity: Severity::High,
    title: "A compose service is handed a disk or the memory of the computer it runs on",
    impact: "A container normally sees only its own files. A disk handed to it whole holds every file on that disk, \
             whatever the files' own permissions say, and the computer's memory holds what every program on it is \
             working with, keys and passwords among them. Whoever takes over the app's process can read them, and \
             change them where the device can be written. Read-only access still reads everything.",
    fix: "Remove the device from the service's `devices`, and the rule from `device_cgroup_rules`. If the app needs \
          some files, mount the one folder that holds them with `volumes:`. If it needs a device, hand it that one \
          device (a serial port or a camera, say), never a whole disk, all of `/dev`, or the computer's memory.",
    scope: "The devices of",
};

pub const KUBERNETES_HOST_PATH: Rule = Rule {
    id: "cv.kubernetes-host-path",
    setting: "volumeMounts of a hostPath volume",
    // The Pod Security Standards' own words are the source (read on 29 December 2026). No ASVS 5.0 requirement asks this of
    // an app's container (read with `COMPOSE_UNCONFINED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-668"],
    severity: Severity::High,
    title: "A Kubernetes container is handed a part of the node that gives it the node",
    impact: "The mount is a part of the computer the container runs on (a node of the cluster) that is \
             as good as the whole of it: the socket its container engine takes orders on, a folder of \
             its own system that the container may change, or a place where keys are kept. Whoever \
             takes over the app's process can then take over the node, and every other container on it, \
             or sign in elsewhere with the keys.",
    fix: "Remove the volume and its mount. For data the app keeps, use a persistentVolumeClaim, and for \
          a key it needs, a Kubernetes Secret made for that one job. If the workload is a node agent \
          that truly needs the folder, mount only the part it needs, with `readOnly: true`, and keep it \
          apart from anything the internet reaches.",
    scope: "The mounts of",
};

pub const KUBERNETES_NODE_FOLDER: Rule = Rule {
    id: "cv.kubernetes-node-folder",
    setting: "volumeMounts of a hostPath volume",
    // The Pod Security Standards' own words are the source (read on 29 December 2026). No ASVS 5.0 requirement asks this of
    // an app's container (read with `COMPOSE_UNCONFINED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-668"],
    severity: Severity::Medium,
    title: "A Kubernetes container mounts a folder of the node it runs on",
    impact: "The mount (`hostPath`) reaches out of the container into the files of the computer it runs \
             on (a node of the cluster). Whoever takes over the app's process can read what is there, \
             and change it where the mount is not read-only, and other pods on the node may be using \
             the same files. Kubernetes' own baseline standard for pods forbids every such mount.",
    fix: "Use a persistentVolumeClaim for data the app keeps, an emptyDir for files it can lose, and a \
          configMap or a secret for its settings. If the workload is a node agent that reads the node's \
          files on purpose, set `readOnly: true` on the mount.",
    scope: "The mounts of",
};

pub const KUBERNETES_UNCONFINED: Rule = Rule {
    id: "cv.kubernetes-unconfined",
    setting: "the seccomp, AppArmor, SELinux, and /proc settings",
    // The Pod Security Standards' own words are the source (read on 29 December 2026). No ASVS 5.0 requirement asks this of
    // an app's container (read with `COMPOSE_UNCONFINED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-693"],
    severity: Severity::High,
    title: "A Kubernetes container turns off one of the kernel's guards around it",
    impact: "A container runs behind a few guards: a filter on what it may ask of the kernel (seccomp), \
             a profile of what it may touch (AppArmor, or SELinux's labels on the systems that use \
             them), and a cover over the parts of `/proc` that speak for the whole computer. With one \
             turned off, a flaw in the app or in the kernel that the guard would have stopped can reach \
             the node the container runs on, and the other containers on it.",
    fix: "Set `seccompProfile` and `appArmorProfile` to `type: RuntimeDefault`, and remove `procMount: \
          Unmasked` and the SELinux type. If the app fails without one, find the one request the guard \
          refuses and allow only that, in a profile of your own (`type: Localhost`), rather than \
          turning the whole guard off.",
    scope: "The kernel's guards around",
};

pub const KUBERNETES_HOST_PORT: Rule = Rule {
    id: "cv.kubernetes-host-port",
    setting: "hostPort",
    // The Pod Security Standards' own words are the source (read on 29 December 2026). No ASVS 5.0 requirement asks this of
    // an app's container (read with `COMPOSE_UNCONFINED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-668"],
    severity: Severity::Medium,
    title: "A Kubernetes container opens a port on the node itself",
    impact: "The port is opened on the address of the computer the container runs on, so whatever can \
             reach the node can reach the app there, without going through the Service or the Ingress \
             in front of it, or the sign-in and limits kept there.",
    fix: "Remove `hostPort` from the container's `ports`, and reach the app through a Service, with an \
          Ingress or a load balancer in front of it when it is to be reached from outside the cluster.",
    scope: "The ports of",
};

pub const KUBERNETES_SYSCTLS: Rule = Rule {
    id: "cv.kubernetes-sysctls",
    setting: "sysctls",
    // The Pod Security Standards' own words are the source (read on 29 December 2026). No ASVS 5.0 requirement asks this of
    // an app's container (read with `COMPOSE_UNCONFINED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-668"],
    severity: Severity::Medium,
    title: "A pod changes a kernel setting outside Kubernetes' safe list",
    impact: "A kernel setting outside that list may belong to the whole node, so that changing it for \
             one pod changes it for every other, or may turn a protection off. Kubernetes keeps a short \
             list of settings that are safe to change for one pod alone, and this one is not on it.",
    fix: "Remove the entry from the pod's `sysctls`. If the workload needs it, have whoever runs the \
          cluster set it on nodes kept for that workload.",
    scope: "The kernel settings of",
};

pub const KUBERNETES_PROBE_HOST: Rule = Rule {
    id: "cv.kubernetes-probe-host",
    setting: "the host of a probe or a lifecycle hook",
    // The Pod Security Standards' own words are the source (read on 29 December 2026). No ASVS 5.0 requirement asks this of
    // an app's container (read with `COMPOSE_UNCONFINED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-918"],
    severity: Severity::Low,
    title: "A Kubernetes health check calls an address other than the pod's own",
    impact: "The node itself makes the call, from its own place in the network, so a check that names \
             an address can be made to reach what the pod could not: a service that listens on the node \
             alone, or the cloud's address for a machine's own keys.",
    fix: "Remove `host` from the probe's or the hook's `httpGet` or `tcpSocket`, so that the node calls \
          the pod. To send a host name with the request, set a `Host` header under `httpHeaders`.",
    scope: "The health checks of",
};

pub const KUBERNETES_ESCALATION: Rule = Rule {
    id: "cv.kubernetes-privilege-escalation",
    setting: "allowPrivilegeEscalation",
    // The Pod Security Standards' own words are the source (read on 29 December 2026). No ASVS 5.0 requirement asks this of
    // an app's container (read with `COMPOSE_UNCONFINED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-250"],
    severity: Severity::Low,
    title: "A Kubernetes container's processes can gain more privileges than they started with",
    impact: "A process that starts as an ordinary user can become root inside the container by running \
             a program that is set to run as root (`sudo`, or a flawed one the image happens to hold). \
             It is one step on the way out of a container for someone who has already taken over the \
             app's process.",
    fix: "Set `allowPrivilegeEscalation: false` in the container's `securityContext`; an app that \
          answers requests works the same.",
    scope: "Whether more privileges can be gained in",
};

pub const KUBERNETES_NO_SECCOMP: Rule = Rule {
    id: "cv.kubernetes-no-seccomp",
    setting: "seccompProfile",
    // The Pod Security Standards' own words are the source (read on 29 December 2026). No ASVS 5.0 requirement asks this of
    // an app's container (read with `COMPOSE_UNCONFINED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-693"],
    severity: Severity::Low,
    title: "A Kubernetes container runs with no filter on what it may ask of the kernel",
    impact: "A container asks the kernel it shares with the node to do things for it. With no filter \
             (seccomp) it may ask for all of them, the rarely used ones among them, where most of the \
             flaws that let a container out are found.",
    fix: "Set `seccompProfile` to `type: RuntimeDefault` in the pod's `securityContext`, which covers \
          every container in it; most apps work the same.",
    scope: "The filter on what may be asked of the kernel by",
};

pub const KUBERNETES_CAPABILITIES_KEPT: Rule = Rule {
    id: "cv.kubernetes-capabilities-kept",
    setting: "capabilities.drop",
    // The Pod Security Standards' own words are the source (read on 29 December 2026). No ASVS 5.0 requirement asks this of
    // an app's container (read with `COMPOSE_UNCONFINED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-250"],
    severity: Severity::Low,
    title: "A Kubernetes container keeps capabilities it is given by default",
    impact: "A container starts with a handful of root's powers (capabilities): to change who owns a \
             file, or to make network packets by hand, say. An app that answers requests needs none of \
             them, and whoever takes over its process has each one it kept.",
    fix: "Set `capabilities` to `drop: [ALL]` in the container's `securityContext`, and add back \
          `NET_BIND_SERVICE` only if the app listens on a port below 1024. An image that starts as root and then \
          changes to another user may not start without a few more, such as `CHOWN`, `SETGID`, and `SETUID`. With \
          those the container is still short of the restricted level of Kubernetes' own standard: use an image that \
          runs as an ordinary user from the start, or set this finding aside with that reason.",
    scope: "The capabilities of",
};

pub const KUBERNETES_NOT_RESTRICTED: Rule = Rule {
    id: "cv.kubernetes-not-restricted",
    setting: "volumes and cgroupOptions",
    // The Pod Security Standards' own words are the source (read on 29 December 2026). No ASVS 5.0 requirement asks this of
    // an app's container (read with `COMPOSE_UNCONFINED`), so the finding cites none.
    requirement_ids: &[],
    cwe: &["CWE-668"],
    severity: Severity::Low,
    title: "A pod asks for something Kubernetes' strictest standard leaves out",
    impact: "The restricted level of Kubernetes' Pod Security Standards permits a short list of volume \
             types, and no container that may change its own resource groups. Another type of volume (a \
             network share, or a disk named in the manifest) is reached from the node with the node's \
             own access, so that whoever can write the manifest can reach any share or disk the node \
             can.",
    fix: "Reach the storage through a persistentVolumeClaim, so that whoever runs the cluster decides \
          what it leads to, remove volumes nothing mounts, and leave `cgroupOptions` out or set \
          `mountMode: ReadOnly`.",
    scope: "What is asked for by",
};

/// Every rule, with what it settled.
pub fn run(folder: &Folder, table: &Table) -> Vec<(&'static Rule, Vec<Assessed>)> {
    let mut out = vec![
        (&NODE_ENV, node_env(folder, table)),
        (
            &SESSION_COOKIE_SECURE,
            django_setting(folder, table, &SESSION_COOKIE_SECURE),
        ),
        (
            &CSRF_COOKIE_SECURE,
            django_setting(folder, table, &CSRF_COOKIE_SECURE),
        ),
        (
            &FLASK_SESSION_COOKIE_SECURE,
            crate::flask::session_cookie(folder, table),
        ),
        (&RAILS_FORCE_SSL, crate::rails::force_ssl(folder, table)),
        (&LARAVEL_APP_DEBUG, crate::laravel::app_debug(folder, table)),
        (
            &NEXT_IMAGE_HOSTS,
            crate::next_js::image_hosts(folder, table),
        ),
        (&CONTAINER_ROOT, container_root(folder, table)),
        (&KUBERNETES_PRIVILEGED, kubernetes_privileged(folder)),
        (&COMPOSE_PRIVILEGED, compose_privileged(folder)),
        (&ECS_PRIVILEGED, crate::ecs::privileged(folder)),
        (&ECS_HOST_PATH, crate::ecs::host_path(folder)),
        (&COMPOSE_DOCKER_SOCKET, compose_docker_socket(folder)),
        (&COMPOSE_HOST_WRITABLE, compose_host_writable(folder)),
        (&COMPOSE_HOST_READABLE, compose_host_readable(folder)),
        (&COMPOSE_KEYS, compose_keys(folder)),
        (&COMPOSE_SSH_AGENT, compose_ssh_agent(folder)),
        (&COMPOSE_UNCONFINED, compose_unconfined(folder)),
        (&COMPOSE_HOST_DEVICES, compose_host_devices(folder)),
        (
            &crate::joins::PROXY_HEADER_OPEN_PORT,
            crate::joins::proxy_header_open_port(folder),
        ),
        (
            &crate::joins::SECRET_KEY_FALLBACK,
            crate::joins::secret_key_fallback(folder),
        ),
        (
            &crate::joins::IDENTITY_HEADER_PASSED_ON,
            crate::passed_on::identity_header_passed_on(folder),
        ),
        (
            &crate::joins::IDENTITY_HEADER_OPEN_PORT,
            crate::joins::identity_header_open_port(folder),
        ),
        (
            &crate::proxies::NGINX_SERVER_TOKENS,
            crate::proxies::nginx_server_tokens(folder, table),
        ),
        (
            &crate::proxies::NGINX_TLS_PROTOCOLS,
            crate::proxies::nginx_tls_protocols(folder, table),
        ),
        (
            &crate::proxies::CADDY_TLS_PROTOCOLS,
            crate::proxies::caddy_tls_protocols(folder, table),
        ),
        (
            &crate::platforms::FLY_HTTPS_NOT_FORCED,
            crate::platforms::fly_https_not_forced(folder),
        ),
        (
            &crate::platforms::FLY_OLD_TLS,
            crate::platforms::fly_old_tls(folder),
        ),
        (
            &crate::platforms::RENDER_DATASTORE_OPEN,
            crate::platforms::render_datastore_open(folder, table),
        ),
        (
            &crate::platforms::VERCEL_SVG_IMAGES,
            crate::platforms::vercel_svg_images(folder, table),
        ),
        (
            &crate::platforms::PLATFORM_HSTS_WEAK,
            crate::platforms::platform_hsts_weak(folder, table),
        ),
        (
            &crate::systemd::SERVICE_ROOT,
            crate::systemd::service_root(folder, table),
        ),
        (
            &crate::traefik_rules::TRAEFIK_API_OPEN,
            crate::traefik_rules::api_open(folder, table),
        ),
        (
            &crate::traefik_rules::TRAEFIK_CERTIFICATE_UNCHECKED,
            crate::traefik_rules::certificate_unchecked(folder),
        ),
        (
            &crate::traefik_rules::TRAEFIK_TLS_VERSIONS,
            crate::traefik_rules::tls_versions(folder, table),
        ),
        (
            &crate::traefik_trust::TRAEFIK_FORWARDED_HEADERS,
            crate::traefik_trust::forwarded_headers(folder, table),
        ),
        (
            &crate::traefik_trust::TRAEFIK_PROXY_PROTOCOL,
            crate::traefik_trust::proxy_protocol(folder),
        ),
    ];
    out.extend(crate::hardening::run(folder, table));
    out.push((&IMAGE_NO_DIGEST, crate::images::no_digest(folder)));
    out.extend(crate::pods::run(folder, table));
    out
}

/// What a rule is asked about: a Dockerfile on its own, or a unit another layer describes.
pub(crate) enum Target<'a> {
    Docker(&'a Dockerfile),
    Unit(&'a Unit),
}

impl Target<'_> {
    fn describe(&self) -> String {
        match self {
            Target::Docker(d) => format!("the image built from {}", d.file),
            Target::Unit(u) => u.describe(),
        }
    }

    fn place(&self) -> Place {
        match self {
            Target::Docker(d) => Place {
                file: d.file.clone(),
                line: d.stages.last().map_or(1, |s| s.from_line),
                layer: Layer::Dockerfile,
            },
            Target::Unit(u) => Place {
                file: u.file.clone(),
                line: u.line,
                layer: u.layer,
            },
        }
    }
}

/// Every unit, and every Dockerfile that no compose service builds (a service built from one speaks for it).
pub(crate) fn targets(folder: &Folder) -> Vec<Target<'_>> {
    let built: Vec<&str> = folder
        .units
        .iter()
        .filter_map(|u| u.build.as_ref().map(|b| b.dockerfile.as_str()))
        .collect();
    let mut out: Vec<Target> = folder
        .dockerfiles
        .iter()
        .filter(|d| !built.contains(&d.file.as_str()))
        .map(Target::Docker)
        .collect();
    out.extend(folder.units.iter().map(Target::Unit));
    out
}

/// What a unit's container starts from.
pub(crate) enum Start<'a> {
    Built(&'a Dockerfile, Effective),
    BuildUnread(String),
    Image(Image),
    Nothing,
}

pub(crate) fn start<'a>(folder: &'a Folder, target: &Target<'a>) -> Start<'a> {
    match target {
        Target::Docker(d) => Start::Built(d, dockerfile::effective(&d.stages)),
        Target::Unit(u) => match (&u.build, &u.image) {
            (Some(build), _) => match folder.dockerfile(&build.dockerfile) {
                Some(d) => Start::Built(d, dockerfile::effective(&d.stages)),
                None => Start::BuildUnread(build.dockerfile.clone()),
            },
            (None, Some(image)) => Start::Image(Image::parse(image)),
            (None, None) => Start::Nothing,
        },
    }
}

pub(crate) fn unknown(why: impl Into<String>) -> Outcome {
    Outcome::Unknown { why: why.into() }
}

pub(crate) fn assessed(
    rule: &Rule,
    target: &Target,
    outcome: Outcome,
    reported_by: Option<&'static str>,
) -> Assessed {
    Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit: target.describe(),
        unit_at: target.place(),
        outcome: match target {
            Target::Unit(u) => crate::terraform_source::doubted(&u.doubts, rule, outcome),
            Target::Docker(_) => outcome,
        },
        reported_by,
    }
}

// ---- NODE_ENV -------------------------------------------------------------------------------------------------

/// Whether any `package.json` depends on Express, and its major version when every one that does agrees on it.
fn express(folder: &Folder) -> Option<Option<u32>> {
    let mut majors = Vec::new();
    for (_, text) in &folder.package_jsons {
        let Ok(json) = serde_json::from_str::<serde_json::Value>(text) else {
            continue;
        };
        if let Some(spec) = json
            .get("dependencies")
            .and_then(|d| d.get("express"))
            .and_then(serde_json::Value::as_str)
        {
            majors.push(npm_major(spec));
        }
    }
    let first = *majors.first()?;
    Some(if majors.iter().all(|m| *m == first) {
        first
    } else {
        None
    })
}

/// The one major version an npm range allows: `^4.21.2`, `~5.1.0`, `4.x`, `=5.0.1`, `5`. `None` for a range across
/// majors (`>=4`, `*`, `latest`, `4 || 5`) or one that is not a version at all (a git address, a path).
pub fn npm_major(spec: &str) -> Option<u32> {
    let spec = spec.trim();
    if spec.contains("||") || spec.contains(' ') || spec.contains('>') || spec.contains('<') {
        return None;
    }
    let bare = spec.trim_start_matches(['^', '~', '=', 'v']);
    let digits: String = bare.chars().take_while(char::is_ascii_digit).collect();
    let rest = bare.trim_start_matches(|c: char| c.is_ascii_digit());
    if digits.is_empty() || !(rest.is_empty() || rest.starts_with('.')) {
        return None;
    }
    digits.parse().ok()
}

fn node_env(folder: &Folder, table: &Table) -> Vec<Assessed> {
    let Some(express_major) = express(folder) else {
        return Vec::new();
    };
    let said: Vec<Assessed> = targets(folder)
        .iter()
        // What an init container is given, the app is not.
        .filter(|t| !matches!(t, Target::Unit(u) if u.helper))
        .filter_map(|target| {
            let (outcome, by) = if runs_node(folder, target) {
                node_env_of(folder, table, target, express_major)
            } else {
                (unknown(may_run_node(folder, target)?), None)
            };
            Some(assessed(&NODE_ENV, target, outcome, by))
        })
        .chain(crate::systemd_env::node_env(folder, table, express_major))
        .collect();
    if said.is_empty() {
        return vec![Assessed {
            rule_id: NODE_ENV.id,
            setting: NODE_ENV.setting,
            unit: "the Express app".to_owned(),
            unit_at: Place {
                file: crate::first_file(&folder.package_jsons),
                line: 1,
                layer: Layer::Dockerfile,
            },
            outcome: unknown(
                "the app depends on Express, and no Dockerfile, compose file, Kubernetes manifest, Terraform file, CloudFormation template, or systemd service \
                 in the folder runs it on the official node image, starts Node.js, or sets NODE_ENV for it",
            ),
            reported_by: None,
        }];
    }
    said
}

/// The names of what a container starts, in a Dockerfile and in each file that runs one.
pub(crate) const STARTS: [&str; 6] = [
    "CMD",
    "ENTRYPOINT",
    "command",
    "entrypoint",
    "entryPoint",
    "args",
];

/// Each container, and the Dockerfile it is built from, whose start was read for `NODE_ENV` (backlog 1061), so that it is not
/// also said to be read past.
pub(crate) fn starts_judged(folder: &Folder) -> Vec<Place> {
    if express(folder).is_none() {
        return Vec::new();
    }
    let mut judged = Vec::new();
    for target in targets(folder)
        .iter()
        .filter(|t| !matches!(t, Target::Unit(u) if u.helper) && runs_node(folder, t))
    {
        judged.push(target.place());
        if let Start::Built(d, eff) = start(folder, target) {
            judged.push(Place {
                file: d.file.clone(),
                line: eff.base_line,
                layer: Layer::Dockerfile,
            });
        }
    }
    judged
}

/// Whether a target runs Node.js, as far as the files show: it names `NODE_ENV`, or it starts from the official node
/// image.
fn runs_node(folder: &Folder, target: &Target) -> bool {
    if let Target::Unit(u) = target
        && u.env("NODE_ENV").is_some()
    {
        return true;
    }
    match start(folder, target) {
        Start::Built(_, eff) => {
            eff.env("NODE_ENV").is_some() || Image::parse(&eff.base).is_official("node")
        }
        Start::Image(image) => image.is_official("node"),
        Start::BuildUnread(_) | Start::Nothing => false,
    }
}

/// Why `cv` cannot tell whether a target that is not known to run Node.js runs the app all the same, when it is something
/// the files do not hold that leaves it open (backlog 1048). `None` for one that is another program's by its image, and
/// for one whose image and environment are both written out and say nothing of Node.js.
fn may_run_node(folder: &Folder, target: &Target) -> Option<String> {
    let image = match start(folder, target) {
        Start::Built(_, eff) => Image::parse(&eff.base),
        Start::Image(image) => image,
        Start::BuildUnread(file) => {
            return Some(format!(
                "it is built from {file}, which cv could not read, so whether it runs the Express app is not known"
            ));
        }
        Start::Nothing => {
            return Some(
                "it names no image and no build, so whether it runs the Express app is not known"
                    .to_owned(),
            );
        }
    };
    if image.unread() {
        return Some(format!(
            "which image it starts from is not written in the file (`{}`), so whether it runs the Express app, and \
             whether that image sets NODE_ENV, is not known",
            image.repository
        ));
    }
    let Target::Unit(u) = target else {
        return None;
    };
    let elsewhere = u.env_open().filter(|_| !image.is_another_program())?;
    Some(format!(
        "NODE_ENV may be set in `{elsewhere}`, which cv does not read, and whether the image `{}` runs the Express app is \
         not known",
        image.repository
    ))
}

fn node_env_of(
    folder: &Folder,
    table: &Table,
    target: &Target,
    express_major: Option<u32>,
) -> (Outcome, Option<&'static str>) {
    // What it starts is over what it is given (backlog 1061).
    let (started, says) = what_starts(folder, target);
    match says {
        Says::Sets(value, at) => return (crate::systemd_env::set_to(&value, at), None),
        Says::Open(why) => return (unknown(why), None),
        Says::Nothing => {}
    }
    if let Target::Unit(u) = target {
        if let Some(var) = u.env("NODE_ENV") {
            let at = Place {
                file: u.file.clone(),
                line: var.line,
                layer: u.layer,
            };
            return (set_to(var.value.as_deref(), "production", at), None);
        }
        if let Some(elsewhere) = u.env_open() {
            return (
                unknown(format!(
                    "NODE_ENV may be set in `{elsewhere}`, which the file points to and cv does not read"
                )),
                None,
            );
        }
    }
    match start(folder, target) {
        Start::Built(d, eff) => match eff.env("NODE_ENV") {
            Some((setting, final_stage)) => {
                let at = Place {
                    file: d.file.clone(),
                    line: setting.line,
                    layer: Layer::Dockerfile,
                };
                let outcome = set_to(Some(&setting.value), "production", at);
                // `sv check` reports a final stage that sets a development mode; that finding is `sv`'s.
                let svs = *final_stage
                    && matches!(
                        setting.value.to_ascii_lowercase().as_str(),
                        "development" | "local"
                    );
                (outcome, svs.then_some(SV_DEV_SERVER))
            }
            None => (
                unless_env_file(
                    folder,
                    Some(d),
                    target,
                    &started,
                    missing_node_env(table, &Image::parse(&eff.base), express_major),
                ),
                None,
            ),
        },
        Start::BuildUnread(file) => (
            unknown(format!("it is built from {file}, which cv could not read")),
            None,
        ),
        Start::Image(image) if image.is_official("node") => {
            let missing = missing_node_env(table, &image, express_major);
            (
                unless_env_file(folder, None, target, &started, missing),
                None,
            )
        }
        Start::Image(image) => (
            unknown(format!(
                "the image `{}` may set NODE_ENV itself; cv reads files, not images",
                image.repository
            )),
            None,
        ),
        Start::Nothing => (unknown("it names no image and no build"), None),
    }
}

/// What a target starts, and what that says `NODE_ENV` is. A script is looked for in the `package.json` files of the folder
/// its image is built from, or in every one where that has none; and in none for an image that is not built here, but for
/// the official node image, which runs the app as it is mounted.
fn what_starts(folder: &Folder, target: &Target) -> (String, Says) {
    let unit = match target {
        Target::Unit(unit) => Some(*unit),
        Target::Docker(_) => None,
    };
    let from = start(folder, target);
    let built = match &from {
        Start::Built(d, eff) => Some((*d, eff)),
        _ => None,
    };
    let Some((starts, at)) = started::started(built.map(|(d, eff)| (d.file.as_str(), eff)), unit)
    else {
        return (String::new(), Says::Nothing);
    };
    let dirs = built.map(|(d, _)| env_file::context_dirs(folder, d, unit));
    let in_context = |file: &str| {
        dirs.iter()
            .flatten()
            .any(|dir| env_file::is_below(dir, file))
    };
    let some_there = folder
        .package_jsons
        .iter()
        .any(|(file, _)| in_context(file));
    let here = built.is_some() || matches!(&from, Start::Image(image) if image.is_official("node"));
    let packages = folder
        .package_jsons
        .iter()
        .filter(|(file, _)| here && (!some_there || in_context(file)));
    let of_image = built.iter().flat_map(|(_, eff)| &eff.env);
    let set = of_image.map(|(setting, _)| setting.name.as_str()).chain(
        unit.iter()
            .flat_map(|u| &u.env)
            .map(|var| var.name.as_str()),
    );
    let says = started::Reader::new(packages, set).says(&starts, &at);
    (starts.text, says)
}

/// A finding for a value nothing sets, or why it is not one: a `.env` file may set it (backlog 1058).
fn unless_env_file(
    folder: &Folder,
    built: Option<&Dockerfile>,
    target: &Target,
    started: &str,
    missing: Outcome,
) -> Outcome {
    let unit = match target {
        Target::Unit(unit) => Some(*unit),
        Target::Docker(_) => None,
    };
    if !matches!(missing, Outcome::MissingDefaultUnsafe { .. }) {
        return missing;
    }
    crate::env_file::may_set_it(folder, built, unit, started).map_or(missing, unknown)
}

/// A set value: safe when it is `safe` to the letter, as Express compares it, unknown when it comes from a variable or another place.
pub(crate) fn set_to(value: Option<&str>, safe: &str, at: Place) -> Outcome {
    match value {
        None => unknown(format!(
            "it is set in {} line {} from a value the file does not hold",
            at.file, at.line
        )),
        Some(v) if Image::names_variable(v) => unknown(format!(
            "it is set in {} line {} from a variable (`{v}`), decided when the file is used",
            at.file, at.line
        )),
        Some(v) if v == safe => Outcome::SetSafe {
            value: v.to_owned(),
            at,
        },
        Some(v) => Outcome::SetUnsafe {
            value: v.to_owned(),
            at,
        },
    }
}

/// What Express runs as with `NODE_ENV` not set, by its major version, or why that is not known.
pub(crate) fn express_default(table: &Table, major: Option<u32>) -> Result<&KnownDefault, String> {
    let major = major.ok_or(
        "the package.json's Express version is not one major version, so which default applies is not known",
    )?;
    table
        .holding("express.env", Version::Major(major))
        .ok_or_else(|| format!("the table of defaults has not read Express {major}"))
}

fn missing_node_env(table: &Table, base: &Image, express_major: Option<u32>) -> Outcome {
    if !base.is_official("node") {
        return unknown(format!(
            "the base image `{}` may set NODE_ENV itself; cv reads files, not images",
            base.repository
        ));
    }
    let Some(node) = base.major() else {
        return unknown(format!(
            "the node image's tag (`{}`) does not say which Node.js version it is, and the table's defaults are \
             for the image's versions 22 and 24",
            base.tag.as_deref().unwrap_or("latest")
        ));
    };
    let Some(image_default) = table.holding("docker-node.node-env", Version::Major(node)) else {
        return unknown(format!(
            "the table of defaults has not read the node image's version {node}"
        ));
    };
    let express_default = match express_default(table, express_major) {
        Ok(default) => default,
        Err(why) => return unknown(why),
    };
    Outcome::MissingDefaultUnsafe {
        defaults: vec![express_default.clone(), image_default.clone()],
    }
}

// ---- Django -----------------------------------------------------------------------------------------------------

/// Whether a Python dependency file names `package`, and the releases it allows when every one that does agrees.
pub(crate) fn python_package(folder: &Folder, package: &str) -> Option<Option<Version>> {
    let mut found = Vec::new();
    for (_, text) in &folder.python_deps {
        for line in text.lines() {
            if let Some(spec) = python_spec(line, package) {
                found.push(pip_releases(&spec));
            }
        }
    }
    let first = *found.first()?;
    Some(if found.iter().all(|v| *v == first) {
        first
    } else {
        None
    })
}

/// The version part of a line that asks for `package`: `Django==5.2.1`, `django[argon2]>=4.2,<5.0`, a
/// `"Django>=5.1,<5.2"` in `pyproject.toml`, or `django = "==5.1"` in a Pipfile or Poetry table.
pub fn python_spec(line: &str, package: &str) -> Option<String> {
    let line = line.split('#').next().unwrap_or_default();
    let lower = line.to_ascii_lowercase();
    let at = lower.find(package)?;
    let before = lower.get(..at)?.trim();
    if !(before.is_empty()
        || before.ends_with('"')
        || before.ends_with('\'')
        || before.ends_with('['))
    {
        return None;
    }
    let after = line.get(at + package.len()..)?;
    if after.starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_') {
        return None; // `django-environ`, `djangorestframework`
    }
    let after = match after.split_once(']') {
        Some((_, past)) if after.starts_with('[') => past,
        _ => after,
    };
    let spec: String = after
        .trim_start_matches([' ', '"', '\'', '='])
        .trim_start()
        .chars()
        .take_while(|c| !matches!(c, '"' | '\'' | ';'))
        .collect();
    // A Poetry or Pipfile value `"==5.1"` lost its `==` to the trim above: put a bare version back as a pin.
    let spec = spec.trim().to_owned();
    if spec.starts_with(|c: char| c.is_ascii_digit()) {
        return Some(format!("=={spec}"));
    }
    Some(spec)
}

/// The releases a pip requirement allows, as `[low, high)` in `major.minor`; `None` when either end is open.
pub fn pip_releases(spec: &str) -> Option<Version> {
    let mut low: Option<(u32, u32)> = None;
    let mut high: Option<(u32, u32)> = None;
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let op_len = part
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(part.len());
        let (op, version) = part.split_at(op_len);
        let parts: Vec<u32> = version
            .trim()
            .split('.')
            .map_while(|p| p.parse().ok())
            .collect();
        let (major, minor) = match parts.as_slice() {
            [major] => (*major, 0),
            [major, minor, ..] => (*major, *minor),
            [] => return None,
        };
        match op.trim() {
            "==" | "===" | "~" => {
                low = Some((major, minor));
                high = Some((major, minor + 1));
            }
            "~=" if parts.len() >= 3 => {
                low = Some((major, minor));
                high = Some((major, minor + 1));
            }
            "~=" | "^" => {
                low = Some((major, minor));
                high = Some((major + 1, 0));
            }
            ">=" | ">" => low = Some((major, minor)),
            "<" if parts.get(2).is_some_and(|p| *p > 0) => high = Some((major, minor + 1)),
            "<" => high = Some((major, minor)),
            "<=" => high = Some((major, minor + 1)),
            _ => return None,
        }
    }
    Some(Version::Releases(low?, high?))
}

/// Each assignment of `name` at the start of a line in a settings module: the file, line, and value as written.
pub(crate) fn assignments<'a>(folder: &'a Folder, name: &str) -> Vec<(&'a str, usize, String)> {
    let mut out = Vec::new();
    for (file, text) in &folder.django_settings {
        for (index, line) in text.lines().enumerate() {
            let Some(rest) = line.strip_prefix(name) else {
                continue;
            };
            let rest = rest.trim_start();
            if let Some(value) = rest.strip_prefix('=')
                && !value.starts_with('=')
            {
                let value = value.split('#').next().unwrap_or_default().trim();
                out.push((file.as_str(), index + 1, value.to_owned()));
            }
        }
    }
    out
}

fn django_setting(folder: &Folder, table: &Table, rule: &'static Rule) -> Vec<Assessed> {
    let Some(version) = python_package(folder, "django") else {
        return Vec::new();
    };
    let (unit, unit_at) = match folder.django_settings.as_slice() {
        [] => (
            "the Django app".to_owned(),
            crate::first_file(&folder.python_deps),
        ),
        [(one, _)] => (format!("the Django settings in {one}"), one.clone()),
        [(first, _), ..] => (
            format!(
                "the Django settings in {} files",
                folder.django_settings.len()
            ),
            first.clone(),
        ),
    };
    let place = |file: &str, line: usize| Place {
        file: file.to_owned(),
        line,
        layer: Layer::DjangoSettings,
    };
    let found = assignments(folder, rule.setting);
    let outcome = if folder.django_settings.is_empty() {
        unknown("no Django settings module (`settings.py`, or a `settings` folder) was found")
    } else if let Some((file, line, value)) = found.iter().find(|(_, _, v)| v == "False") {
        Outcome::SetUnsafe {
            value: value.clone(),
            at: place(file, *line),
        }
    } else if let Some((file, line, value)) = found.iter().find(|(_, _, v)| v != "True") {
        unknown(format!(
            "it is set in {file} line {line} to `{value}`, whose value is decided when the app starts"
        ))
    } else if let Some((file, line, value)) = found.first() {
        Outcome::SetSafe {
            value: value.clone(),
            at: place(file, *line),
        }
    } else {
        let id = format!("django.{}", rule.setting);
        match version.and_then(|v| table.holding(&id, v)) {
            Some(default) if !default.safe => Outcome::MissingDefaultUnsafe {
                defaults: vec![default.clone()],
            },
            Some(default) => Outcome::MissingDefaultSafe {
                defaults: vec![default.clone()],
            },
            None => unknown(
                "the dependency files do not pin Django to releases the table of defaults has read (4.2 to 5.2), \
                 so the default that applies is not known",
            ),
        }
    };
    vec![Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit,
        unit_at: place(&unit_at, 1),
        outcome,
        reported_by: None,
    }]
}

// ---- Privileges -------------------------------------------------------------------------------------------------

/// Each Kubernetes container: a finding for what the manifest writes that hands it more of the node, and otherwise not
/// assessed. Kubernetes leaves all of these off unless asked, but the table of defaults holds no entry for them
/// (as for `CONTAINER_ROOT`), so a manifest that writes none is not credited (backlog 0849).
fn kubernetes_privileged(folder: &Folder) -> Vec<Assessed> {
    more_of_the_host(
        folder,
        &KUBERNETES_PRIVILEGED,
        Layer::Kubernetes,
        "the manifest",
        "the manifest sets none of `privileged`, `hostNetwork`, `hostPID`, `hostIPC`, `hostCgroupNamespace`, \
         `hostProcess`, or a capability beyond those the baseline level of the Pod Security Standards allows; Kubernetes leaves them off unless asked, but cv's table of defaults \
         holds no entry to credit that with",
    )
}

/// Each compose service, in the same way (backlog 0919): a finding for what the file writes that hands it more of the
/// host, and otherwise not assessed. Docker leaves all of these off unless asked, but the table of defaults holds no
/// entry for them, so a service that writes none is not credited.
fn compose_privileged(folder: &Folder) -> Vec<Assessed> {
    more_of_the_host(
        folder,
        &COMPOSE_PRIVILEGED,
        Layer::Compose,
        "the compose file",
        "the service sets none of `privileged`, `pid: host`, `ipc: host`, `network_mode: host`, `userns_mode: host`, \
         `cgroup: host`, `uts: host`, or a capability beyond those Docker gives every container; Docker leaves them off \
         unless asked, but cv's table of defaults holds no entry to credit that with",
    )
}

/// One rule's answer for each unit of a layer, from what its reader kept in `escalated` and `unclear`.
fn more_of_the_host(
    folder: &Folder,
    rule: &Rule,
    layer: Layer,
    file_is: &str,
    none_written: &str,
) -> Vec<Assessed> {
    folder
        .units
        .iter()
        .filter(|u| u.layer == layer)
        .map(|u| {
            let outcome = match u.escalated.first() {
                Some((_, line)) => Outcome::SetUnsafe {
                    value: u
                        .escalated
                        .iter()
                        .map(|(said, _)| said.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    at: Place {
                        file: u.file.clone(),
                        line: *line,
                        layer,
                    },
                },
                None => match u.unclear.first() {
                    // Never "sets none": the file does set one, in a way that reads neither as on nor as off.
                    Some((said, line)) => unknown(format!(
                        "{file_is} writes `{said}` ({} line {line}), which cv cannot read as on or off",
                        u.file
                    )),
                    None => unknown(none_written),
                },
            };
            assessed(rule, &Target::Unit(u), outcome, None)
        })
        .collect()
}

// ---- The Docker socket ------------------------------------------------------------------------------------------

/// Each compose service that mounts the Docker socket, or a folder of the host that holds it: a finding, read-only or
/// not (backlog 0920). A mount whose source `cv` cannot read as a path is not assessed. A service whose mounts were
/// all read, with no socket among them, is not spoken of: a container has no socket unless one is mounted, so there is
/// no default to credit and nothing left unknown, and the other mounts are named as read past.
fn compose_docker_socket(folder: &Folder) -> Vec<Assessed> {
    listed(
        folder,
        &COMPOSE_DOCKER_SOCKET,
        |u| &u.socket_mounts,
        // Never passed over: it may be the socket.
        |u| &u.mounts_unclear,
        |said, file, line| {
            format!(
                "the compose file mounts `{said}` ({file} line {line}), whose source cv cannot read as a path (a \
                 variable fills it in when compose runs, or it is not in a form compose takes), so cv cannot tell \
                 whether it is the Docker socket, one of the host's own folders, or a place where keys are kept"
            )
        },
        None,
    )
}

/// Each compose service that mounts one of the host's own folders or files without making it read-only: a finding
/// (backlog 0928). A mount of one whose mode `cv` cannot read is not assessed. As with the Docker socket, a service
/// with no such mount is not spoken of, and its other mounts are named as read past.
fn compose_host_writable(folder: &Folder) -> Vec<Assessed> {
    listed(
        folder,
        &COMPOSE_HOST_WRITABLE,
        |u| &u.host_writable,
        // Never passed over: it may be writable.
        |u| &u.host_mode_unclear,
        |said, file, line| {
            format!(
                "the compose file mounts `{said}` ({file} line {line}), one of the host's own folders, and cv \
                 cannot read whether the mount is read-only (a variable fills that in when compose runs, or it is \
                 not in a form compose takes)"
            )
        },
        None,
    )
}

/// Each compose service that mounts, read-only, one of the host's own folders or files that holds what is private to
/// the host: a finding of its own, a step below the writable one (backlog 0928). A read-only mount of a folder that
/// holds nothing private (`/proc` and `/sys`, as a monitoring agent mounts them) is not one, and stays named as read
/// past.
fn compose_host_readable(folder: &Folder) -> Vec<Assessed> {
    listed(
        folder,
        &COMPOSE_HOST_READABLE,
        |u| &u.host_readable,
        |_| &[],
        |_, _, _| String::new(),
        None,
    )
}

/// Each compose service that mounts a folder or file where keys or sign-ins are kept, read-only or not: reading a key
/// is the harm (backlog 0929). A mount whose source `cv` cannot read as a path is the socket rule's to say.
fn compose_keys(folder: &Folder) -> Vec<Assessed> {
    listed(
        folder,
        &COMPOSE_KEYS,
        |u| &u.key_mounts,
        |_| &[],
        |_, _, _| String::new(),
        None,
    )
}

/// Each compose service that mounts an SSH agent's socket: it can use the keys the agent holds while it runs, though
/// it cannot copy them, so it is a step below a mount of the keys themselves (backlog 0930).
fn compose_ssh_agent(folder: &Folder) -> Vec<Assessed> {
    listed(
        folder,
        &COMPOSE_SSH_AGENT,
        |u| &u.agent_sockets,
        |_| &[],
        |_, _, _| String::new(),
        None,
    )
}

/// One line for each compose service about a list the file writes: a finding naming every entry in `found`, at the
/// first one's line; with none, not assessed for the first entry in `unclear`, in `cannot`'s words (what was written,
/// the file, and the line); and with neither, not assessed in `none_written`'s words, or no line at all when there
/// are none.
fn listed(
    folder: &Folder,
    rule: &Rule,
    found: impl Fn(&Unit) -> &[(String, usize)],
    unclear: impl Fn(&Unit) -> &[(String, usize)],
    cannot: impl Fn(&str, &str, usize) -> String,
    none_written: Option<&str>,
) -> Vec<Assessed> {
    folder
        .units
        .iter()
        .filter(|u| u.layer == Layer::Compose)
        .filter_map(|u| {
            let outcome = match (found(u).first(), unclear(u).first()) {
                (Some((_, line)), _) => Outcome::SetUnsafe {
                    value: found(u)
                        .iter()
                        .map(|(said, _)| said.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    at: Place {
                        file: u.file.clone(),
                        line: *line,
                        layer: Layer::Compose,
                    },
                },
                (None, Some((said, line))) => unknown(cannot(said, &u.file, *line)),
                (None, None) => unknown(none_written?),
            };
            Some(assessed(rule, &Target::Unit(u), outcome, None))
        })
        .collect()
}

/// Each compose service whose `security_opt` turns off one of the kernel's guards around its container: a finding
/// (backlog 0921). An entry `cv` cannot say leaves a guard on (a profile of the person's own, say) is not assessed.
/// Docker keeps the guards on unless asked, where the computer has them, but the table of defaults holds no entry
/// for them, so a service that turns none off is not credited, as with [`COMPOSE_PRIVILEGED`].
fn compose_unconfined(folder: &Folder) -> Vec<Assessed> {
    listed(
        folder,
        &COMPOSE_UNCONFINED,
        |u| &u.unconfined,
        |u| &u.confinement_unclear,
        |said, file, line| {
            format!(
                "the compose file writes `{said}` ({file} line {line}), which cv cannot say leaves the guard on: it \
                 does not read a seccomp or AppArmor profile or an SELinux label of your own, an entry a variable \
                 fills in when compose runs, or one Docker has no such option for"
            )
        },
        Some(
            "the service's `security_opt` turns off none of seccomp, AppArmor, SELinux's labels, or the cover over \
             the system's own paths (or the service has no `security_opt`); Docker keeps them on unless asked, \
             where the computer has them, but cv's table of defaults holds no entry to credit that with",
        ),
    )
}

/// Each compose service handed a disk of the host, the host's memory, or every device, by `devices` or by a
/// `device_cgroup_rules` entry that allows one: a finding (backlog 0921). An entry `cv` cannot read is not assessed.
/// As with the Docker socket, a service whose entries were all read, with none of those among them, is not spoken of:
/// a container has no device of the host unless one is handed to it, and the other devices are named as read past.
fn compose_host_devices(folder: &Folder) -> Vec<Assessed> {
    listed(
        folder,
        &COMPOSE_HOST_DEVICES,
        |u| &u.host_devices,
        // Never passed over: it may be a disk.
        |u| &u.devices_unclear,
        |said, file, line| {
            format!(
                "the compose file writes `{said}` ({file} line {line}), which cv cannot read as a device (a \
                 variable fills it in when compose runs, or it is not in a form compose takes), so cv cannot tell \
                 whether it is a disk or the memory of the computer"
            )
        },
        None,
    )
}

// ---- Root -------------------------------------------------------------------------------------------------------

fn container_root(folder: &Folder, table: &Table) -> Vec<Assessed> {
    targets(folder)
        .iter()
        .map(|target| {
            assessed(
                &CONTAINER_ROOT,
                target,
                root_of(folder, table, target),
                None,
            )
        })
        .collect()
}

fn root_of(folder: &Folder, table: &Table, target: &Target) -> Outcome {
    let outcome = user_of(folder, table, target);
    // A privileged container's user holds the host's devices and every capability whatever its name or number,
    // so it is never credited as not root, whether the user is the compose file's or the Dockerfile's (backlog 0919,
    // as backlog 0849 for Kubernetes): `COMPOSE_PRIVILEGED` has the finding for compose. An ECS container's the same,
    // in a plan and in Terraform's source (backlog 1039), with no rule that reports it. A finding that it is root stands.
    if let (Target::Unit(u), Outcome::SetSafe { .. }) = (target, &outcome)
        && matches!(
            u.layer,
            Layer::Compose | Layer::TerraformPlan | Layer::TerraformSource | Layer::CloudFormation
        )
    {
        let compose = u.layer == Layer::Compose;
        if let Some(line) = u.privileged {
            return unknown(format!(
                "the {} is privileged ({} line {line}), so whatever user it runs as holds the host's devices \
                 and every capability",
                if compose { "service" } else { "container" },
                u.file
            ));
        }
        if let Some((said, line)) = u
            .unclear
            .iter()
            .find(|(said, _)| said.starts_with("privileged"))
        {
            return unknown(format!(
                "the {} writes `{said}` ({} line {line}), which cv cannot read as on or off, and a \
                 privileged {}'s user holds the host's devices and every capability whatever its name or number",
                if compose { "compose file" } else { "file" },
                u.file,
                if compose { "service" } else { "container" },
            ));
        }
    }
    outcome
}

fn user_of(folder: &Folder, table: &Table, target: &Target) -> Outcome {
    if let Target::Unit(u) = target {
        if u.layer == Layer::Kubernetes {
            return kubernetes_user(u);
        }
        if let Some((user, line)) = &u.user {
            return user_named(
                user,
                Place {
                    file: u.file.clone(),
                    line: *line,
                    layer: u.layer,
                },
            );
        }
    }
    match start(folder, target) {
        Start::Built(d, eff) => match &eff.user {
            Some((user, line)) => user_named(
                user,
                Place {
                    file: d.file.clone(),
                    line: *line,
                    layer: Layer::Dockerfile,
                },
            ),
            None => missing_user(table, &Image::parse(&eff.base)),
        },
        Start::BuildUnread(file) => {
            unknown(format!("it is built from {file}, which cv could not read"))
        }
        Start::Image(image) => missing_user(table, &image),
        Start::Nothing => unknown("it names no image and no build"),
    }
}

/// `root`, or a number that is zero, or either with a group, is root; a variable is unknown, and so is a name with
/// characters no user name or number has; any other name or number is not root.
///
/// The name is read as Docker reads it (23 December 2026): quotes around it are taken off, so `USER "root"` is root,
/// and a number is read as a number, so `USER 00` is. Until then both were "set, safe", since neither is the text
/// `root` or `0`.
fn user_named(user: &str, at: Place) -> Outcome {
    let name = user.split(':').next().unwrap_or(user).trim();
    let name = ['"', '\'']
        .iter()
        .find_map(|q| name.strip_prefix(*q).and_then(|n| n.strip_suffix(*q)))
        .unwrap_or(name)
        .trim();
    if Image::names_variable(name) {
        return unknown(format!(
            "the user is set in {} line {} from a variable (`{user}`)",
            at.file, at.line
        ));
    }
    let plain = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'+'));
    if !plain {
        return unknown(format!(
            "the user is set in {} line {} as `{user}`, which cv cannot read as a user's name or number",
            at.file, at.line
        ));
    }
    if name == "root" || name.parse::<u64>() == Ok(0) {
        Outcome::SetUnsafe {
            value: user.to_owned(),
            at,
        }
    } else {
        Outcome::SetSafe {
            value: user.to_owned(),
            at,
        }
    }
}

/// Kubernetes: `runAsUser` decides; else `runAsNonRoot: true`, which refuses to start a container whose user is root.
/// With neither, the container runs as its image's user, which cv does not read, and the table holds no Kubernetes
/// default (its reference could not be read for one on 20 November 2026).
fn kubernetes_user(u: &Unit) -> Outcome {
    let at = |line: usize| Place {
        file: u.file.clone(),
        line,
        layer: Layer::Kubernetes,
    };
    // A privileged container's user holds the node's devices and every capability whatever its number, so it is
    // never credited as not root (backlog 0849): `KUBERNETES_PRIVILEGED` has the finding.
    if let Some(line) = u.privileged {
        return unknown(format!(
            "the container is privileged ({} line {line}), so whatever user it runs as holds the node's devices and \
             every capability",
            u.file
        ));
    }
    if let Some((said, line)) = u
        .unclear
        .iter()
        .find(|(said, _)| said.starts_with("privileged:"))
    {
        return unknown(format!(
            "the manifest writes `{said}` ({} line {line}), which cv cannot read as on or off, and a privileged \
             container's user holds the node's devices and every capability whatever its number",
            u.file
        ));
    }
    if let Some((user, line)) = &u.user {
        return match user.parse::<u64>() {
            Ok(0) => Outcome::SetUnsafe {
                value: format!("runAsUser: {user}"),
                at: at(*line),
            },
            Ok(_) => Outcome::SetSafe {
                value: format!("runAsUser: {user}"),
                at: at(*line),
            },
            Err(_) => unknown(format!(
                "runAsUser is `{user}`, which is not a number cv can read"
            )),
        };
    }
    match &u.run_as_non_root {
        Some((value, line)) if crate::kubernetes::boolean(value) == Some(true) => {
            Outcome::SetSafe {
                value: format!("runAsNonRoot: {value}"),
                at: at(*line),
            }
        }
        _ => unknown(
            "neither runAsUser nor runAsNonRoot: true is set, so the container runs as its image's own user, which \
             cv does not read",
        ),
    }
}

fn missing_user(table: &Table, image: &Image) -> Outcome {
    if !image.is_official("node") {
        return unknown(format!(
            "the image `{}` may set its own USER; cv reads files, not images",
            image.repository
        ));
    }
    let Some(major) = image.major() else {
        return unknown(format!(
            "the node image's tag (`{}`) does not say which Node.js version it is, and the table's defaults are \
             for the image's versions 22 and 24",
            image.tag.as_deref().unwrap_or("latest")
        ));
    };
    match (
        table.holding("docker-node.user", Version::Major(major)),
        table.holding("docker.user", Version::Any),
    ) {
        (Some(image_default), Some(docker_default)) => Outcome::MissingDefaultUnsafe {
            defaults: vec![image_default.clone(), docker_default.clone()],
        },
        _ => unknown(format!(
            "the table of defaults has not read the node image's version {major}"
        )),
    }
}
