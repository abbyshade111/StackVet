//! A deployment unit: one container as a compose file, a Kubernetes manifest, or a Terraform plan says to run it.
//! The three readers below each turn their layer into these, so a rule asks one shape the same questions.

use serde::Serialize;

/// The layer a value was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layer {
    Dockerfile,
    Compose,
    Kubernetes,
    /// A Helm chart's template, read before Helm fills it in (backlog 0905). Only the list of files read says so: a
    /// setting in one is a manifest's.
    HelmTemplate,
    /// A patch a `kustomization.yaml` names (backlog 0905): a piece of a manifest.
    KustomizePatch,
    /// A `kustomization.yaml` (backlog 0905), which says what changes the manifests it names.
    Kustomization,
    TerraformPlan,
    /// Terraform's own file, `.tf` or OpenTofu's `.tofu` (backlog 1039): what a person wrote, before Terraform works out
    /// its variables.
    TerraformSource,
    /// An AWS CloudFormation template (backlog 1036).
    CloudFormation,
    DjangoSettings,
    /// An app's own Python, where Flask's settings are made (backlog 0899).
    Flask,
    /// A file in a Rails app's `config/` (backlog 0899).
    Rails,
    /// A Laravel app's `config/app.php`, or its `composer.json` (backlog 0899).
    Laravel,
    /// `next.config.js`, by any of its names (backlog 0899).
    NextJs,
    /// nginx's configuration (backlog 0737).
    Nginx,
    /// A Caddyfile (backlog 0737).
    Caddyfile,
    /// A hosting platform's own file: `vercel.json`, `netlify.toml`, `fly.toml`, or `render.yaml` (backlog 0776).
    Platform,
    /// A systemd service, or a drop-in for one (backlog 1053).
    Systemd,
    /// A file of Traefik's own (backlog 1051).
    Traefik,
    /// A script of a `package.json`, which a container's command runs (backlog 1061).
    PackageJson,
    /// A Cloudflare zone, as `cv live cloudflare` read it (a join's other side, backlog 0733).
    CloudflareZone,
    /// `stackvet.toml`, for the one answer in it a join reads: that a proxy names who is signed in (backlog 0821).
    Manifest,
}

impl Layer {
    pub fn name(self) -> &'static str {
        match self {
            Layer::Dockerfile => "Dockerfile",
            Layer::Compose => "compose file",
            Layer::Kubernetes => "Kubernetes manifest",
            Layer::HelmTemplate => "Helm template",
            Layer::KustomizePatch => "Kustomize patch",
            Layer::Kustomization => "Kustomize file",
            Layer::TerraformPlan => "Terraform plan",
            Layer::TerraformSource => "Terraform source",
            Layer::CloudFormation => "CloudFormation template",
            Layer::DjangoSettings => "Django settings",
            Layer::Flask => "Flask app",
            Layer::Rails => "Rails settings",
            Layer::Laravel => "Laravel settings",
            Layer::NextJs => "Next.js configuration",
            Layer::Nginx => "nginx configuration",
            Layer::Caddyfile => "Caddyfile",
            Layer::Platform => "hosting platform file",
            Layer::Systemd => "systemd service",
            Layer::Traefik => "Traefik configuration",
            Layer::PackageJson => "package.json",
            Layer::CloudflareZone => "Cloudflare zone",
            Layer::Manifest => "stackvet.toml",
        }
    }
}

impl Layer {
    /// What works out, when it runs, a value that a file of this layer does not write out.
    pub fn works_out(self) -> &'static str {
        match self {
            Layer::CloudFormation => "CloudFormation",
            _ => "Terraform",
        }
    }
}

/// One environment variable a unit sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvVar {
    pub name: String,
    /// `None` when the value comes from somewhere the file does not hold: a Kubernetes `valueFrom`, an ECS secret, or
    /// a compose entry that names the variable and passes the shell's value through.
    pub value: Option<String>,
    pub line: usize,
}

/// A compose service's `build`: the Dockerfile it is built from, relative to the folder `cv` was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    /// The build context, relative to the folder: what the image is built from, so the code a service runs is the
    /// code under it (backlog 0733).
    pub context: String,
    pub dockerfile: String,
    /// Whether the service names the file itself, and does not leave it to the builder to find.
    pub named: bool,
    pub line: usize,
}

/// Where a compose service publishes one port on the host (Docker's `ports:`), as far as the file says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostAddress {
    /// No address, `0.0.0.0`, or `::`: every address the host has.
    All,
    /// `127.0.0.1` (or another `127.` address) or `::1`: only the host itself.
    Loopback,
    /// Another address the file names: reachable by whatever can reach that address.
    Named(String),
    /// Written with a variable, or in a form cv does not read, so where it is published is decided elsewhere.
    Unread(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    pub written: String,
    pub address: HostAddress,
    pub line: usize,
}

/// An entry point or a command: its words, one after another, and the line it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Starts {
    pub text: String,
    /// Whether a shell reads it: a Dockerfile's, when it is not a list. Compose splits one line into words itself.
    pub shell: bool,
    pub line: usize,
}

/// One container to be run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub layer: Layer,
    pub file: String,
    pub line: usize,
    /// What the file calls it: a compose service, a Kubernetes container (with its workload), an ECS container.
    pub name: String,
    /// A Kubernetes init or ephemeral container (backlog 0904): it runs beside the app, or before it, and does not
    /// serve it, so how the app itself runs is not asked of it.
    pub helper: bool,
    pub image: Option<String>,
    /// The line a compose service's `image` is on (backlog 0820).
    pub image_line: Option<usize>,
    pub build: Option<Build>,
    pub env: Vec<EnvVar>,
    /// Variables may also come from a place the file only points to (`env_file`, `envFrom`, `environmentFiles`): the
    /// first such place, as the file names it.
    pub env_elsewhere: Option<String>,
    /// The user to run as, as the file writes it (`user:`, Kubernetes `runAsUser`), with its line.
    pub user: Option<(String, usize)>,
    /// Where in the container something is mounted, as the file writes it (backlog 1058).
    pub mounted: Vec<String>,
    /// The folder it starts in, when the file names one, over the image's.
    pub working: Option<String>,
    /// Its entry point and its command, each when the file names one, over the image's (backlog 1061). Docker's words are
    /// used for both: Kubernetes calls the first `command` and the second `args`.
    pub entry: Option<Starts>,
    pub command: Option<Starts>,
    /// Kubernetes `runAsNonRoot`, with its line.
    pub run_as_non_root: Option<(String, usize)>,
    /// Compose `ports:`, each port the service publishes on the host.
    pub published: Vec<Published>,
    /// Compose `network_mode: host`, with its line: the container shares the host's network, so every port it listens
    /// on is the host's.
    pub host_network: Option<usize>,
    /// `privileged: true`, with its line: a Kubernetes container's (backlog 0849) or a compose service's (backlog
    /// 0919).
    pub privileged: Option<usize>,
    /// Each setting that hands the container more of the host than a container has by default, as the file writes
    /// it, with its line. Kubernetes (backlog 0849): `privileged: true`, the pod's `hostNetwork`, `hostPID`, or
    /// `hostIPC` set to true, and each capability added beyond the baseline level's (backlog 1083); and `hostCgroupNamespace` and
    /// `windowsOptions.hostProcess` set to true (backlog 0904). Compose (backlog 0919):
    /// `privileged: true`, `pid: host`, `ipc: host`, `network_mode: host`, and each capability `cap_add` adds beyond
    /// those Docker gives anyway (backlog 0820); and `userns_mode: host`, `cgroup: host`, and `uts: host` (backlog 0921). An ECS container
    /// (backlog 1045): `privileged` and each capability added beyond those Docker gives anyway; its task's are kept in `ecs::Task`.
    pub escalated: Vec<(String, usize)>,
    /// Each of those settings written as something that reads neither as on nor as off, as the file writes it, with
    /// its line: a template's placeholder in a manifest, a variable in a compose file. A container with one is never
    /// said to set none of them, and one whose `privileged` is so written is never credited as not running as root
    /// (23 December 2026; compose, backlog 0919).
    pub unclear: Vec<(String, usize)>,
    /// Each compose mount (`volumes:`) that hands the service the Docker socket, as the file writes it, with its line:
    /// the socket itself, or a folder of the host that holds it (backlog 0920).
    pub socket_mounts: Vec<(String, usize)>,
    /// Each compose mount whose source cv cannot read as a path, as the file writes it, with its line: one a variable
    /// fills in when compose runs, say. A service with one is never said to mount no socket (backlog 0920).
    pub mounts_unclear: Vec<(String, usize)>,
    /// Each compose mount of one of the host's own folders or files that the service may change (one not read-only),
    /// as the file writes it with what the folder holds, and its line (backlog 0928).
    pub host_writable: Vec<(String, usize)>,
    /// Each compose mount, read-only, of one of the host's own folders or files that holds what is private to the
    /// host (its passwords, its users' files, every container's files), written the same way (backlog 0928).
    pub host_readable: Vec<(String, usize)>,
    /// Each compose mount of a folder or file where keys or sign-ins are kept (`~/.ssh`, `~/.aws/credentials`), as the
    /// file writes it with what it holds, and its line, read-only or not (backlog 0929).
    pub key_mounts: Vec<(String, usize)>,
    /// Each compose mount of an SSH agent's socket, as the file writes it, with its line: the container can use the
    /// keys the agent holds while it runs, though it cannot copy them (backlog 0930).
    pub agent_sockets: Vec<(String, usize)>,
    /// Each compose mount of one of the host's own folders or files that `cv` cannot say is read-only or not, as the
    /// file writes it, with its line: a variable fills the mode in when compose runs, say (backlog 0928).
    pub host_mode_unclear: Vec<(String, usize)>,
    /// Each entry of compose `security_opt` that turns off one of the kernel's guards around the container, as the
    /// file writes it, with its line: seccomp or AppArmor `unconfined`, SELinux's `label` `disable`, and
    /// `systempaths=unconfined` (backlog 0921).
    pub unconfined: Vec<(String, usize)>,
    /// Each entry of compose `security_opt` that cv cannot say leaves a guard on, as the file writes it, with its
    /// line: a profile or a label of the person's own, which cv does not read, an entry a variable fills in, or one
    /// Docker has no such option for. A service with one is never said to turn nothing off (backlog 0921).
    pub confinement_unclear: Vec<(String, usize)>,
    /// Each compose `devices` or `device_cgroup_rules` entry that hands the service a disk of the host, the host's
    /// memory, or every device, as the file writes it with what it is, and its line (backlog 0921).
    pub host_devices: Vec<(String, usize)>,
    /// Each compose `devices` or `device_cgroup_rules` entry cv cannot read, as the file writes it, with its line: one
    /// a variable fills in when compose runs, say. A service with one is never passed over (backlog 0921).
    pub devices_unclear: Vec<(String, usize)>,
    /// What a compose service writes to have less than a container is given (backlog 0820).
    pub hardening: crate::hardening::Hardening,
    /// Each mount of an ECS container that is a part of the host as good as the whole of it, with what it is, and its
    /// line (backlog 1045).
    pub host_paths: Vec<(String, usize)>,
    /// Each that `cv` cannot say is not one.
    pub host_paths_unclear: Vec<(String, usize)>,
    /// What a Terraform file says that puts in doubt whether this container is made as written (backlog 1039).
    pub doubts: Vec<crate::terraform_source::Doubt>,
}

impl Unit {
    pub fn new(layer: Layer, file: &str, line: usize, name: String) -> Unit {
        Unit {
            layer,
            file: file.to_owned(),
            line,
            name,
            helper: false,
            image: None,
            image_line: None,
            build: None,
            env: Vec::new(),
            env_elsewhere: None,
            mounted: Vec::new(),
            working: None,
            entry: None,
            command: None,
            user: None,
            run_as_non_root: None,
            published: Vec::new(),
            host_network: None,
            privileged: None,
            escalated: Vec::new(),
            unclear: Vec::new(),
            socket_mounts: Vec::new(),
            mounts_unclear: Vec::new(),
            host_writable: Vec::new(),
            host_readable: Vec::new(),
            key_mounts: Vec::new(),
            agent_sockets: Vec::new(),
            host_mode_unclear: Vec::new(),
            unconfined: Vec::new(),
            confinement_unclear: Vec::new(),
            host_devices: Vec::new(),
            devices_unclear: Vec::new(),
            hardening: crate::hardening::Hardening::default(),
            host_paths: Vec::new(),
            host_paths_unclear: Vec::new(),
            doubts: Vec::new(),
        }
    }

    pub fn env(&self, name: &str) -> Option<&EnvVar> {
        self.env.iter().rev().find(|v| v.name == name)
    }

    /// Where its environment may hold variables that the file does not name: a file it points to, or an entry whose
    /// name is filled in later.
    pub fn env_open(&self) -> Option<&str> {
        self.env_elsewhere.as_deref().or_else(|| {
            self.env
                .iter()
                .map(|v| v.name.as_str())
                .find(|name| filled_in(name))
        })
    }

    /// How a report names it: "compose service `web` in compose.yaml".
    pub fn describe(&self) -> String {
        format!("{} in {}", self.name, self.file)
    }
}

/// An image name taken apart as far as the rules need: whether it is the official `node` image, and its major version
/// when the tag starts with one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub repository: String,
    pub tag: Option<String>,
}

impl Image {
    pub fn parse(name: &str) -> Image {
        let without_digest = name.split('@').next().unwrap_or(name);
        // A tag follows the last colon, unless that colon is a registry's port (a slash after it), or stands inside a
        // variable (`node:${TAG:-22}`, `${IMAGE:-node:22}`; backlog 1048).
        let mut depth = 0_usize;
        let mut colon = None;
        for (at, c) in without_digest.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                ':' if depth == 0 => colon = Some(at),
                '/' if depth == 0 => colon = None,
                _ => {}
            }
        }
        let (repository, tag) = match colon {
            Some(at) => (
                &without_digest[..at],
                Some(without_digest[at + 1..].to_owned()),
            ),
            None => (without_digest, None),
        };
        let repository = repository
            .strip_prefix("docker.io/")
            .or_else(|| repository.strip_prefix("index.docker.io/"))
            .unwrap_or(repository);
        let repository = repository.strip_prefix("library/").unwrap_or(repository);
        Image {
            // A variable's name keeps its letters' case, since a report quotes it.
            repository: if Image::names_variable(repository) {
                repository.to_owned()
            } else {
                repository.to_ascii_lowercase()
            },
            tag,
        }
    }

    /// Whether which image it is cannot be told from the file: a variable, or something Helm fills in, stands in its
    /// name. One in the tag alone (`node:${TAG}`) leaves the name known.
    pub fn unread(&self) -> bool {
        filled_in(&self.repository)
    }

    /// Whether it is, by its name, a program that is not a Node.js app: a database, a proxy, another language.
    pub fn is_another_program(&self) -> bool {
        let last = self.repository.rsplit('/').next().unwrap_or_default();
        NOT_NODE.contains(&last)
    }

    /// The Docker Hub official image of that name.
    pub fn is_official(&self, name: &str) -> bool {
        self.repository == name
    }

    /// The major version the tag begins with (`22` of `22.11-alpine`); `None` for `latest`, `lts`, a codename, or no
    /// tag, whose version moves.
    pub fn major(&self) -> Option<u32> {
        let tag = self.tag.as_deref()?;
        let digits: String = tag.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    }

    pub fn names_variable(name: &str) -> bool {
        name.contains('$')
    }
}

/// Whether a text holds a variable, or a mark for something Helm fills in.
pub fn filled_in(text: &str) -> bool {
    Image::names_variable(text) || crate::helm::marked(text)
}

/// The last part of the names of images that people run beside an app, or build other apps on, and that run no Node.js
/// app of theirs. It only keeps a report from saying of a database that how Express runs in it was not assessed: a name
/// that is missing here is named in a report, never passed over (backlog 1048).
const NOT_NODE: [&str; 56] = [
    "adminer",
    "alertmanager",
    "caddy",
    "cassandra",
    "clickhouse-server",
    "cockroach",
    "consul",
    "couchdb",
    "dotnet",
    "elasticsearch",
    "envoy",
    "etcd",
    "golang",
    "grafana",
    "haproxy",
    "httpd",
    "influxdb",
    "jaeger",
    "kafka",
    "keycloak",
    "keydb",
    "kibana",
    "localstack",
    "loki",
    "mailhog",
    "mailpit",
    "mariadb",
    "memcached",
    "minio",
    "mongo",
    "mongodb",
    "mssql-server",
    "mysql",
    "mysql-server",
    "nats",
    "nginx",
    "nginx-unprivileged",
    "opensearch",
    "percona",
    "pgadmin4",
    "pgbouncer",
    "pgvector",
    "php",
    "phpmyadmin",
    "postgis",
    "postgres",
    "postgresql",
    "prometheus",
    "python",
    "rabbitmq",
    "redis",
    "ruby",
    "traefik",
    "valkey",
    "vault",
    "zookeeper",
];

/// A path relative to the folder, from a path written in a file in `dir` (itself relative to the folder). `None` when
/// it leaves the folder.
pub fn join(dir: &str, written: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for part in written.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// The folder a relative path is in, `""` for the top.
pub fn dir_of(relative: &str) -> &str {
    relative.rsplit_once('/').map_or("", |(dir, _)| dir)
}
