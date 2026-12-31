//! The clean files, and each unsafe setting put into one (see `one_unsafe_setting.rs`).

use super::{Found, NotAssessed, Sample, row};

pub const SAMPLES: &[Sample] = &[
    Sample {
        name: "dockerfile",
        files: &[(
            "Dockerfile",
            r#"FROM python:3.13.1-slim@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
WORKDIR /app
COPY app.py .
USER 1000
EXPOSE 8000
CMD ["python", "app.py"]
"#,
        )],
        rows: &[
            row(
                "Dockerfile",
                Found("cv.container-root"),
                &[
                    ("USER 1000", "USER root"),
                    ("USER 1000", "USER 0:1000"),
                    ("EXPOSE 8000", "USER root"),
                ],
            ),
            row(
                "Dockerfile",
                NotAssessed("cv.container-root"),
                &[
                    ("USER 1000\n", ""),
                    ("USER 1000", "ARG WHO=root\nUSER $WHO"),
                ],
            ),
            row(
                "Dockerfile",
                Found("cv.image-no-digest"),
                &[
                    (
                        "@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                        "",
                    ),
                    ("COPY app.py .", "COPY --from=busybox:1.38 /bin/sh /sh"),
                ],
            ),
        ],
    },
    Sample {
        name: "compose",
        files: &[(
            "compose.yaml",
            r#"services:
  web:
    image: shop/web:1.4@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
    user: "1000"
    cap_drop: [ALL]
    read_only: true
    security_opt: ["no-new-privileges:true", "label:level:s0"]
    ports: ["127.0.0.1:8000:8000"]
    volumes: ["data:/data"]
    pids_limit: 100
volumes:
  data:
"#,
        )],
        rows: &[
            row(
                "compose.yaml",
                Found("cv.container-root"),
                &[(r#""1000""#, "root"), (r#""1000""#, r#""0:0""#)],
            ),
            row(
                "compose.yaml",
                NotAssessed("cv.container-root"),
                &[("    user: \"1000\"\n", "")],
            ),
            row(
                "compose.yaml",
                Found("cv.compose-privileged"),
                &[
                    ("pids_limit: 100", "privileged: true"),
                    ("pids_limit: 100", "pid: host"),
                    ("pids_limit: 100", "network_mode: host"),
                    ("pids_limit: 100", "ipc: host"),
                    ("pids_limit: 100", "userns_mode: host"),
                    ("pids_limit: 100", "uts: host"),
                    ("pids_limit: 100", "cgroup: host"),
                    ("pids_limit: 100", "cap_add: [ALL]"),
                    ("pids_limit: 100", "cap_add: [CAP_SYS_PTRACE]"),
                    ("pids_limit: 100", "cap_add: [NET_ADMIN]"),
                ],
            ),
            row(
                "compose.yaml",
                Found("cv.compose-capabilities-kept"),
                &[
                    ("    cap_drop: [ALL]\n", ""),
                    ("cap_drop: [ALL]", "cap_drop: [NET_RAW]"),
                ],
            ),
            // Docker gives every container this one, so adding it back is no finding; it is no longer all dropped.
            row(
                "compose.yaml",
                NotAssessed("cv.compose-capabilities-kept"),
                &[("pids_limit: 100", "cap_add: [NET_RAW]")],
            ),
            row(
                "compose.yaml",
                Found("cv.compose-privilege-escalation"),
                &[
                    ("\"no-new-privileges:true\", ", ""),
                    ("no-new-privileges:true", "no-new-privileges:false"),
                    ("label:level:s0", "no-new-privileges=false"),
                ],
            ),
            // Left out, or off, it is not a finding (ADR-157, Later, 31 December 2026).
            row(
                "compose.yaml",
                NotAssessed("cv.compose-read-only"),
                &[("read_only: true", "read_only: ${READ_ONLY}")],
            ),
            row(
                "compose.yaml",
                Found("cv.image-no-digest"),
                &[(
                    "@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                    "",
                )],
            ),
            row(
                "compose.yaml",
                Found("cv.compose-docker-socket"),
                &[
                    ("data:/data", "/var/run/docker.sock:/var/run/docker.sock"),
                    ("data:/data", "/var/run/docker.sock:/var/run/docker.sock:ro"),
                    ("data:/data", "/run/podman/podman.sock:/s"),
                    ("data:/data", "/:/host"),
                ],
            ),
            row(
                "compose.yaml",
                Found("cv.compose-host-folder-writable"),
                &[
                    ("data:/data", "/etc:/host-etc"),
                    ("data:/data", "/proc:/host-proc"),
                    ("data:/data", "~/:/home"),
                ],
            ),
            row(
                "compose.yaml",
                Found("cv.compose-host-folder-readable"),
                &[("data:/data", "/etc:/host-etc:ro")],
            ),
            row(
                "compose.yaml",
                Found("cv.compose-keys-mounted"),
                &[
                    ("data:/data", "~/.ssh:/keys:ro"),
                    ("data:/data", "~/.aws:/keys"),
                ],
            ),
            row(
                "compose.yaml",
                Found("cv.compose-ssh-agent"),
                &[("data:/data", "${SSH_AUTH_SOCK}:/agent")],
            ),
            row(
                "compose.yaml",
                Found("cv.compose-unconfined"),
                &[
                    ("label:level:s0", "seccomp:unconfined"),
                    ("label:level:s0", "seccomp=unconfined"),
                    ("label:level:s0", "apparmor:unconfined"),
                    ("label:level:s0", "label:disable"),
                    ("label:level:s0", "systempaths=unconfined"),
                ],
            ),
            row(
                "compose.yaml",
                Found("cv.compose-host-devices"),
                &[
                    ("pids_limit: 100", r#"devices: ["/dev/sda:/dev/sda"]"#),
                    ("pids_limit: 100", r#"devices: ["/dev/mem"]"#),
                    ("pids_limit: 100", "device_cgroup_rules: ['a *:* rwm']"),
                ],
            ),
        ],
    },
    Sample {
        name: "kubernetes",
        files: &[(
            "deploy.yaml",
            r#"apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  selector:
    matchLabels: {app: web}
  template:
    metadata:
      labels: {app: web}
    spec:
      automountServiceAccountToken: false
      volumes: [{name: data, emptyDir: {}}]
      securityContext:
        runAsUser: 1000
        seccompProfile: {type: RuntimeDefault}
      containers:
        - name: web
          image: shop/web:1.4
          volumeMounts: [{name: data, mountPath: /data}]
          livenessProbe: {httpGet: {path: /health, port: 8000}}
          ports: [{containerPort: 8000}]
          securityContext:
            allowPrivilegeEscalation: false
            capabilities: {drop: [ALL]}
"#,
        )],
        rows: &[
            row(
                "deploy.yaml",
                Found("cv.container-root"),
                &[
                    ("runAsUser: 1000", "runAsUser: 0"),
                    (
                        "            allowPrivilegeEscalation: false\n",
                        "            allowPrivilegeEscalation: false\n            runAsUser: 0\n",
                    ),
                ],
            ),
            row(
                "deploy.yaml",
                NotAssessed("cv.container-root"),
                &[("        runAsUser: 1000\n", "")],
            ),
            row(
                "deploy.yaml",
                Found("cv.kubernetes-privileged"),
                &[
                    (
                        "            allowPrivilegeEscalation: false\n",
                        "            allowPrivilegeEscalation: false\n            privileged: true\n",
                    ),
                    (
                        "            allowPrivilegeEscalation: false\n",
                        "            allowPrivilegeEscalation: false\n            windowsOptions: {hostProcess: true}\n",
                    ),
                    (
                        "      automountServiceAccountToken: false\n",
                        "      automountServiceAccountToken: false\n      hostPID: true\n",
                    ),
                    (
                        "      automountServiceAccountToken: false\n",
                        "      automountServiceAccountToken: false\n      hostIPC: true\n",
                    ),
                    (
                        "      automountServiceAccountToken: false\n",
                        "      automountServiceAccountToken: false\n      hostNetwork: true\n",
                    ),
                    ("{drop: [ALL]}", "{drop: [ALL], add: [SYS_ADMIN]}"),
                    ("{drop: [ALL]}", "{drop: [ALL], add: [NET_RAW]}"),
                    (
                        "      automountServiceAccountToken: false\n",
                        "      automountServiceAccountToken: false\n      initContainers: [{name: first, image: \"x/first:1\", securityContext: {privileged: true, runAsUser: 1000, allowPrivilegeEscalation: true, capabilities: {drop: [ALL]}}}]\n",
                    ),
                ],
            ),
            row(
                "deploy.yaml",
                Found("cv.kubernetes-host-path"),
                &[
                    ("emptyDir: {}", "hostPath: {path: /var/run/docker.sock}"),
                    ("emptyDir: {}", "hostPath: {path: /}"),
                ],
            ),
            row(
                "deploy.yaml",
                Found("cv.kubernetes-node-folder"),
                &[("emptyDir: {}", "hostPath: {path: /srv/data}")],
            ),
            row(
                "deploy.yaml",
                Found("cv.kubernetes-not-restricted"),
                &[("emptyDir: {}", "nfs: {server: files, path: /}")],
            ),
            row(
                "deploy.yaml",
                Found("cv.kubernetes-host-port"),
                &[(
                    "{containerPort: 8000}",
                    "{containerPort: 8000, hostPort: 8000}",
                )],
            ),
            row(
                "deploy.yaml",
                Found("cv.kubernetes-probe-host"),
                &[(
                    "{path: /health, port: 8000}",
                    "{path: /health, port: 8000, host: 169.254.169.254}",
                )],
            ),
            row(
                "deploy.yaml",
                Found("cv.kubernetes-sysctls"),
                &[(
                    "seccompProfile: {type: RuntimeDefault}",
                    "seccompProfile: {type: RuntimeDefault}\n        sysctls: [{name: kernel.msgmax, value: \"65536\"}]",
                )],
            ),
            row(
                "deploy.yaml",
                Found("cv.kubernetes-privilege-escalation"),
                &[
                    (
                        "allowPrivilegeEscalation: false",
                        "allowPrivilegeEscalation: true",
                    ),
                    ("            allowPrivilegeEscalation: false\n", ""),
                ],
            ),
            row(
                "deploy.yaml",
                Found("cv.kubernetes-no-seccomp"),
                &[("        seccompProfile: {type: RuntimeDefault}\n", "")],
            ),
            row(
                "deploy.yaml",
                Found("cv.kubernetes-capabilities-kept"),
                &[
                    ("{drop: [ALL]}", "{}"),
                    ("{drop: [ALL]}", "{drop: [NET_RAW]}"),
                    ("{drop: [ALL]}", "{drop: [ALL], add: [CHOWN, SETUID]}"),
                ],
            ),
            row(
                "deploy.yaml",
                Found("cv.kubernetes-unconfined"),
                &[
                    (
                        "seccompProfile: {type: RuntimeDefault}",
                        "seccompProfile: {type: Unconfined}",
                    ),
                    (
                        "            allowPrivilegeEscalation: false\n",
                        "            allowPrivilegeEscalation: false\n            appArmorProfile: {type: Unconfined}\n",
                    ),
                    (
                        "            allowPrivilegeEscalation: false\n",
                        "            allowPrivilegeEscalation: false\n            procMount: Unmasked\n",
                    ),
                    (
                        "            allowPrivilegeEscalation: false\n",
                        "            allowPrivilegeEscalation: false\n            seLinuxOptions: {type: spc_t}\n",
                    ),
                ],
            ),
        ],
    },
    Sample {
        name: "terraform-ecs",
        files: &[(
            "main.tf",
            r#"resource "aws_ecs_task_definition" "web" {
  family       = "web"
  network_mode = "awsvpc"
  volume {
    name = "data"
  }
  container_definitions = jsonencode([{
    name        = "web"
    image       = "shop/web:1.4"
    user        = "1000"
    privileged  = false
    mountPoints = [{ sourceVolume = "data", containerPath = "/data" }]
  }])
}
"#,
        )],
        rows: &[
            row(
                "main.tf",
                Found("cv.container-root"),
                &[(r#""1000""#, r#""root""#)],
            ),
            row(
                "main.tf",
                NotAssessed("cv.container-root"),
                &[("    user        = \"1000\"\n", "")],
            ),
            row(
                "main.tf",
                Found("cv.ecs-privileged"),
                &[
                    ("= false", "= true"),
                    (
                        "    privileged  = false\n",
                        "    linuxParameters = { capabilities = { add = [\"SYS_ADMIN\"] } }\n",
                    ),
                    (
                        "  family       = \"web\"\n",
                        "  family       = \"web\"\n  pid_mode = \"host\"\n",
                    ),
                    (
                        "  family       = \"web\"\n",
                        "  family       = \"web\"\n  ipc_mode = \"host\"\n",
                    ),
                    ("awsvpc", "host"),
                ],
            ),
            row(
                "main.tf",
                Found("cv.ecs-host-path"),
                &[(
                    "    name = \"data\"\n",
                    "    name = \"data\"\n    host_path = \"/var/run/docker.sock\"\n",
                )],
            ),
        ],
    },
    Sample {
        name: "cloudformation-ecs",
        files: &[(
            "template.yaml",
            r#"Resources:
  Web:
    Type: AWS::ECS::TaskDefinition
    Properties:
      NetworkMode: awsvpc
      Volumes: [{Name: data}]
      ContainerDefinitions:
        - Name: web
          Image: shop/web:1.4
          User: "1000"
          Privileged: false
          MountPoints: [{SourceVolume: data, ContainerPath: /data}]
"#,
        )],
        rows: &[
            row(
                "template.yaml",
                Found("cv.container-root"),
                &[(r#""1000""#, "root")],
            ),
            row(
                "template.yaml",
                Found("cv.ecs-privileged"),
                &[
                    ("Privileged: false", "Privileged: true"),
                    ("NetworkMode: awsvpc", "PidMode: host"),
                    ("awsvpc", "host"),
                ],
            ),
            row(
                "template.yaml",
                Found("cv.ecs-host-path"),
                &[("{Name: data}", "{Name: data, Host: {SourcePath: /}}")],
            ),
        ],
    },
    Sample {
        name: "nginx",
        files: &[(
            "nginx.conf",
            r#"events {}
http {
  server_tokens off;
  server {
    listen 443 ssl;
    server_name shop.example.com;
    ssl_protocols TLSv1.2 TLSv1.3;
    location / { proxy_pass http://web:8000; }
  }
}
"#,
        )],
        rows: &[
            row(
                "nginx.conf",
                Found("cv.nginx-tls-protocols"),
                &[
                    ("TLSv1.2 TLSv1.3", "TLSv1 TLSv1.2"),
                    ("TLSv1.2 TLSv1.3", "TLSv1.1"),
                    ("TLSv1.2 TLSv1.3", "SSLv3 TLSv1.2"),
                ],
            ),
            row(
                "nginx.conf",
                Found("cv.nginx-server-tokens"),
                &[
                    ("server_tokens off", "server_tokens on"),
                    ("  server_tokens off;\n", ""),
                    (
                        "    listen 443 ssl;\n",
                        "    listen 443 ssl;\n    server_tokens on;\n",
                    ),
                ],
            ),
        ],
    },
    Sample {
        name: "caddy",
        files: &[(
            "Caddyfile",
            r#"shop.example.com {
	tls {
		protocols tls1.2 tls1.3
	}
	reverse_proxy web:8000
}
"#,
        )],
        rows: &[row(
            "Caddyfile",
            Found("cv.caddy-tls-protocols"),
            &[
                ("tls1.2 tls1.3", "tls1.0 tls1.3"),
                ("tls1.2 tls1.3", "tls1.1"),
            ],
        )],
    },
    Sample {
        name: "systemd",
        files: &[(
            "shop.service",
            r#"[Service]
User=shop
ExecStart=/usr/bin/python3 /srv/shop/app.py
"#,
        )],
        rows: &[
            row(
                "shop.service",
                Found("cv.service-root"),
                &[
                    ("User=shop\n", "User=root\n"),
                    ("User=shop\n", "User=0\n"),
                    ("User=shop\n", ""),
                    ("User=shop\n", "User=shop\nUser=\n"),
                    ("ExecStart=/", "ExecStart=+/"),
                ],
            ),
            row(
                "shop.service",
                NotAssessed("cv.service-root"),
                &[
                    (
                        "User=shop\n",
                        "User=shop\nAmbientCapabilities=CAP_SYS_ADMIN\n",
                    ),
                    ("User=shop\n", "User=shop\nSupplementaryGroups=docker\n"),
                ],
            ),
        ],
    },
    Sample {
        name: "traefik",
        files: &[(
            "traefik.yml",
            r#"entryPoints:
  websecure:
    address: ":443"
providers:
  file: {directory: /routes}
api:
  dashboard: false
serversTransport:
  insecureSkipVerify: false
tls:
  options:
    default: {minVersion: VersionTLS12}
"#,
        )],
        rows: &[
            row(
                "traefik.yml",
                Found("cv.traefik-api-open"),
                &[("dashboard: false", "insecure: true")],
            ),
            row(
                "traefik.yml",
                Found("cv.traefik-tls-versions"),
                &[
                    ("VersionTLS12", "VersionTLS10"),
                    ("VersionTLS12", "VersionTLS11"),
                ],
            ),
            row(
                "traefik.yml",
                Found("cv.traefik-certificate-unchecked"),
                &[("insecureSkipVerify: false", "insecureSkipVerify: true")],
            ),
            row(
                "traefik.yml",
                Found("cv.traefik-forwarded-headers"),
                &[
                    (
                        "    address: \":443\"\n",
                        "    address: \":443\"\n    forwardedHeaders: {insecure: true}\n",
                    ),
                    (
                        "    address: \":443\"\n",
                        "    address: \":443\"\n    forwardedHeaders: {trustedIPs: [\"0.0.0.0/0\"]}\n",
                    ),
                ],
            ),
            row(
                "traefik.yml",
                Found("cv.traefik-proxy-protocol"),
                &[
                    (
                        "    address: \":443\"\n",
                        "    address: \":443\"\n    proxyProtocol: {insecure: true}\n",
                    ),
                    (
                        "    address: \":443\"\n",
                        "    address: \":443\"\n    proxyProtocol: {trustedIPs: [\"0.0.0.0/0\"]}\n",
                    ),
                ],
            ),
        ],
    },
    Sample {
        name: "fly",
        files: &[(
            "fly.toml",
            r#"app = "shop"
[http_service]
  internal_port = 8000
  force_https = true
  [http_service.tls_options]
    versions = ["TLSv1.2", "TLSv1.3"]
"#,
        )],
        rows: &[
            row(
                "fly.toml",
                Found("cv.fly-https-not-forced"),
                &[("force_https = true", "force_https = false")],
            ),
            row(
                "fly.toml",
                NotAssessed("cv.fly-https-not-forced"),
                &[("  force_https = true\n", "")],
            ),
            row(
                "fly.toml",
                Found("cv.fly-old-tls"),
                &[
                    (r#""TLSv1.2", "TLSv1.3""#, r#""TLSv1.0", "TLSv1.2""#),
                    (r#""TLSv1.2", "TLSv1.3""#, r#""TLSv1.1""#),
                ],
            ),
        ],
    },
    Sample {
        name: "render",
        files: &[(
            "render.yaml",
            r#"services:
  - type: web
    name: shop
    runtime: python
databases:
  - name: db
    ipAllowList: []
"#,
        )],
        rows: &[row(
            "render.yaml",
            Found("cv.render-datastore-open"),
            &[
                ("ipAllowList: []", "ipAllowList: [{source: 0.0.0.0/0}]"),
                ("    ipAllowList: []\n", ""),
            ],
        )],
    },
    Sample {
        name: "vercel",
        files: &[(
            "vercel.json",
            r#"{
  "headers": [{ "source": "/(.*)", "headers": [
    { "key": "Strict-Transport-Security", "value": "max-age=63072000; includeSubDomains" }] }],
  "images": { "dangerouslyAllowSVG": false }
}
"#,
        )],
        rows: &[
            row(
                "vercel.json",
                Found("cv.platform-hsts-weak"),
                &[
                    ("max-age=63072000", "max-age=60"),
                    ("max-age=63072000", "max-age=0"),
                ],
            ),
            row(
                "vercel.json",
                Found("cv.vercel-svg-images"),
                &[(
                    r#""dangerouslyAllowSVG": false"#,
                    r#""dangerouslyAllowSVG": true"#,
                )],
            ),
        ],
    },
    Sample {
        name: "django",
        files: &[
            (
                "requirements.txt",
                r#"Django==5.2.1
"#,
            ),
            (
                "Dockerfile",
                r#"FROM python:3.13-slim@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
USER 1000
CMD ["gunicorn", "shop.wsgi"]
"#,
            ),
            (
                "compose.yaml",
                r#"services:
  web:
    build: .
    cap_drop: [ALL]
    security_opt: ["no-new-privileges:true"]
    ports: ["127.0.0.1:8000:8000"]
"#,
            ),
            (
                "manage.py",
                r#"import os
os.environ.setdefault("DJANGO_SETTINGS_MODULE", "shop.settings")
"#,
            ),
            (
                "shop/settings.py",
                r#"import os
SECRET_KEY = os.environ["SECRET_KEY"]
DEBUG = False
SECURE_PROXY_SSL_HEADER = ("HTTP_X_FORWARDED_PROTO", "https")
SESSION_COOKIE_SECURE = True
CSRF_COOKIE_SECURE = True
MIDDLEWARE = ["django.middleware.security.SecurityMiddleware"]
ROOT_URLCONF = "shop.urls"
"#,
            ),
        ],
        rows: &[
            row(
                "shop/settings.py",
                Found("cv.django-session-cookie-secure"),
                &[
                    (
                        "SESSION_COOKIE_SECURE = True",
                        "SESSION_COOKIE_SECURE = False",
                    ),
                    ("SESSION_COOKIE_SECURE = True\n", ""),
                ],
            ),
            row(
                "shop/settings.py",
                Found("cv.django-csrf-cookie-secure"),
                &[
                    ("CSRF_COOKIE_SECURE = True", "CSRF_COOKIE_SECURE = False"),
                    ("CSRF_COOKIE_SECURE = True\n", ""),
                ],
            ),
            row(
                "shop/settings.py",
                Found("cv.django-secret-key-fallback"),
                &[(
                    r#"os.environ["SECRET_KEY"]"#,
                    r#"os.environ.get("SECRET_KEY", "change-me")"#,
                )],
            ),
            row(
                "compose.yaml",
                Found("cv.django-proxy-header-open-port"),
                &[("127.0.0.1:8000:8000", "8000:8000")],
            ),
        ],
    },
    Sample {
        name: "flask",
        files: &[
            ("requirements.txt", "Flask==3.1.2\ngunicorn==23.0.0\n"),
            (
                "shop/app.py",
                r#"import os
from flask import Flask, session

def create_app():
    app = Flask(__name__)
    app.config.update(
        SECRET_KEY=os.environ["SECRET_KEY"],
        SESSION_COOKIE_SECURE=True,
    )
    return app
"#,
            ),
        ],
        rows: &[row(
            "shop/app.py",
            Found("cv.flask-session-cookie-secure"),
            &[
                ("SESSION_COOKIE_SECURE=True", "SESSION_COOKIE_SECURE=False"),
                ("        SESSION_COOKIE_SECURE=True,\n", ""),
                ("SESSION_COOKIE_SECURE=True", "# SESSION_COOKIE_SECURE=True"),
            ],
        )],
    },
    Sample {
        name: "rails",
        files: &[
            (
                "Gemfile.lock",
                "GEM\n  specs:\n    rails (8.0.1)\n      railties (= 8.0.1)\n",
            ),
            (
                "config/application.rb",
                r#"require_relative "boot"
require "rails/all"
module Shop
  class Application < Rails::Application
    config.load_defaults 8.0
  end
end
"#,
            ),
            (
                "config/environments/production.rb",
                r#"Rails.application.configure do
  config.eager_load = true
  config.assume_ssl = true
  config.force_ssl = true
end
"#,
            ),
        ],
        rows: &[row(
            "config/environments/production.rb",
            Found("cv.rails-force-ssl"),
            &[
                ("config.force_ssl = true", "config.force_ssl = false"),
                ("  config.force_ssl = true\n", ""),
                ("config.force_ssl = true", "# config.force_ssl = true"),
            ],
        )],
    },
    Sample {
        name: "laravel",
        files: &[
            (
                "composer.json",
                r#"{"require": {"php": "^8.2", "laravel/framework": "^12.0"}}"#,
            ),
            (
                "config/app.php",
                r#"<?php

return [
    'name' => env('APP_NAME', 'Laravel'),
    'debug' => (bool) env('APP_DEBUG', false),
];
"#,
            ),
            (
                "compose.yaml",
                r#"services:
  web:
    image: shop/web:1@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
    user: "1000"
    read_only: true
    cap_drop: [ALL]
    security_opt: [no-new-privileges]
    environment:
      APP_DEBUG: "false"
"#,
            ),
        ],
        rows: &[
            row(
                "compose.yaml",
                Found("cv.laravel-app-debug"),
                &[(r#"APP_DEBUG: "false""#, r#"APP_DEBUG: "true""#)],
            ),
            row(
                "compose.yaml",
                NotAssessed("cv.laravel-app-debug"),
                &[(r#"APP_DEBUG: "false""#, "APP_NAME: shop")],
            ),
            row(
                "config/app.php",
                Found("cv.laravel-app-debug"),
                &[("(bool) env('APP_DEBUG', false)", "true")],
            ),
        ],
    },
    Sample {
        name: "next",
        files: &[
            (
                "package.json",
                r#"{"dependencies": {"next": "16.0.1", "react": "19.2.0"}}"#,
            ),
            (
                "next.config.mjs",
                r#"/** @type {import('next').NextConfig} */
const nextConfig = {
  reactStrictMode: true,
  images: {
    remotePatterns: [{ protocol: 'https', hostname: 'images.shop.example' }],
  },
};

export default nextConfig;
"#,
            ),
        ],
        rows: &[row(
            "next.config.mjs",
            Found("cv.next-image-hosts"),
            &[("'images.shop.example'", "'**'")],
        )],
    },
    Sample {
        name: "express",
        files: &[
            (
                "package.json",
                r#"{ "name": "shop", "dependencies": { "express": "4.19.2" } }
"#,
            ),
            (
                "app.js",
                r#"const express = require("express");
express().listen(3000);
"#,
            ),
            (
                "Dockerfile",
                r#"FROM node:22-alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
USER node
CMD ["node", "app.js"]
"#,
            ),
            (
                "compose.yaml",
                r#"services:
  web:
    build: .
    cap_drop: [ALL]
    security_opt: ["no-new-privileges:true"]
    environment:
      NODE_ENV: production
"#,
            ),
        ],
        rows: &[row(
            "compose.yaml",
            Found("cv.express-node-env"),
            &[
                ("production", "development"),
                ("production", "Production"),
                ("    environment:\n      NODE_ENV: production\n", ""),
                (
                    "production\n",
                    "production\n    command: [\"sh\", \"-c\", \"NODE_ENV=development node app.js\"]\n",
                ),
            ],
        )],
    },
    Sample {
        name: "signed-in-by-a-proxy",
        files: &[
            (
                "stackvet.toml",
                r#"[capabilities]
auth = true

[stack.auth]
via = "proxy-header"
header = "X-User"
"#,
            ),
            (
                "Dockerfile",
                r#"FROM python:3.13-slim@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
USER app
CMD ["python", "app.py"]
"#,
            ),
            (
                "compose.yaml",
                r#"services:
  web:
    build: .
    cap_drop: [ALL]
    security_opt: ["no-new-privileges:true"]
    ports: ["127.0.0.1:8770:8770"]
"#,
            ),
            (
                "Caddyfile",
                r#"example.com {
	request_header -X-User
	reverse_proxy web:8770
}
"#,
            ),
        ],
        rows: &[
            row(
                "compose.yaml",
                Found("cv.identity-header-open-port"),
                &[("127.0.0.1:8770:8770", "8770:8770")],
            ),
            row(
                "Caddyfile",
                Found("cv.identity-header-passed-on"),
                &[("\trequest_header -X-User\n", "")],
            ),
        ],
    },
];
