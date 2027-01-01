//! Files that stop in the middle, as one being written does (backlog 0883). Each way of reading is given a file whole, and
//! then the same file cut short after every letter, and begun at every letter. What `cv` says of such a file is its
//! own affair; that it says something, and does not end, is what is held here.

use sv_frameworks::scratch::Scratch;

/// The files beside one, its name, and its text.
type Sample = (
    &'static [(&'static str, &'static str)],
    &'static str,
    &'static str,
);

/// Each is a file that `cv` has something to say of when it is whole.
const FILES: [Sample; 12] = [
    (
        &[(
            "composer.json",
            r#"{"require": {"laravel/framework": "^11.0"}}"#,
        )],
        "config/app.php",
        "<?php\nreturn [\n    'name' => \"é {$a['b']}\", /* c */\n    'debug' => (bool) env('APP_DEBUG', true),\n];\n",
    ),
    (
        &[("requirements.txt", "flask==3.0\n")],
        "shop/settings.py",
        "from flask import (Flask, session)\nclass Base(object):\n    SESSION_COOKIE_SECURE: bool = False\nclass Live(Base):\n    X = f\"é{1}\"\napp = Flask(__name__)\napp.config.from_object(Live())\napp.config[\"SESSION_COOKIE_SECURE\"] = True\n",
    ),
    (
        &[("package.json", r#"{"dependencies": {"next": "15.0.0"}}"#)],
        "next.config.js",
        "module.exports = {\n  images: {\n    remotePatterns: [{ hostname: '**' }, new URL('https://é.example/a')],\n    domains: ['a.example'],\n  },\n  x: /[/]a/,\n}\n",
    ),
    (
        &[
            ("Gemfile", "gem 'rails', '~> 7.1', '>= 7.1.2'\n"),
            (
                "config/environments/production.rb",
                "Rails.application.configure do\nend\n",
            ),
        ],
        "config/application.rb",
        "class A < Rails::Application\n  if ENV[\"é#{1}\"]\n    config.ssl_options = { redirect: { exclude: ->(r) { r.a } } }\n  end\n  config.force_ssl = true\nend\n",
    ),
    (
        &[],
        "main.tf",
        "resource \"aws_ecs_task_definition\" \"é\" {\n  container_definitions = jsonencode([{ name = \"a\", image = \"b:1\", privileged = true }])\n  tags = { (a.b) = 1, c[\"d\"] = f(1), e = \"${g(\"}\")}\\n\" }\n  x = <<-E\n  é\n  E\n}\n",
    ),
    (
        &[],
        "nginx.conf",
        "http {\n  server {\n    listen 443 ssl;\n    ssl_protocols TLSv1 TLSv1.2; # é\n    location ~ \"a{1}\" { proxy_set_header X-User ${http_x}y$z; proxy_pass http://app:80; }\n  }\n}\n",
    ),
    (
        &[],
        "Caddyfile",
        "(one) {\n\theader X \"é\"\n}\nshop.example {\n\timport one\n\ttls {\n\t\tprotocols tls1.2\n\t}\n\treverse_proxy app:8000\n}\n",
    ),
    (
        &[],
        "compose.yaml",
        "services:\n  web:\n    image: reg.example:5000/é/web:${TAG:-1}@sha256:ab\n    privileged: true\n    volumes:\n      - /var/run/docker.sock:/var/run/docker.sock:ro\n      - ${HOME:-/root}/.ssh/id_rsa:/k\n",
    ),
    (
        &[(".env", "A=1\n"), (".dockerignore", "!**/a?\n\\*.b\n")],
        "Dockerfile",
        "FROM node:22 AS é\nENV NODE_ENV=development\nFROM é\nCOPY --from=0 . /app/\nRUN --mount=from=é sh -c \"cd /app && npm run start -- x\"\nCMD [\"npm\", \"start\"]\n",
    ),
    (
        &[("Chart.yaml", "apiVersion: v2\nname: a\nversion: 1.0.0\n")],
        "templates/web.yaml",
        "apiVersion: v1\nkind: Pod\nmetadata:\n  name: {{ .Values.é | quote }}\nspec:\n  containers:\n    - name: web\n      image: {{- \"a}}\" }}:1\n      {{- if .x }}\n      resources: {{/* c */}}\n      {{- end }}\n      securityContext:\n        privileged: true\n",
    ),
    (
        &[("a-b.service.d/x.conf", "[Service]\nUser=root\n")],
        "a-b-c@.service",
        "[Service]\nEnvironment=\"NODE_ENV=development\" A=é\nExecStart=+/usr/bin/env -u B node \\\n  /app/a.js $C\nUser=root\n",
    ),
    (
        &[],
        "traefik/dynamic.toml",
        "[http.middlewares.\"é\".basicAuth]\nusers = [\"a:$apr1$b$c\"]\n[tls.options.default]\nminVersion = \"VersionTLS10\"\n[http.serversTransports.x]\ninsecureSkipVerify = true\n",
    ),
];

#[test]
fn a_file_that_stops_or_begins_anywhere_never_ends_cv() {
    let table = crate::defaults::Table::load().unwrap();
    for (beside, name, text) in FILES {
        let app = Scratch::new("cv-cut-short");
        let write = |name: &str, text: &str| {
            let path = app.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        for (name, text) in beside {
            write(name, text);
        }
        let without = format!("{:?}", crate::check(&app, &table).assessed);
        write(name, text);
        let whole = format!("{:?}", crate::check(&app, &table).assessed);
        assert!(whole != without, "the setup: whole, `{name}` is not read");
        for (at, _) in text.char_indices() {
            write(name, &text[..at]);
            let _ = crate::check(&app, &table);
            write(name, &text[at..]);
            let _ = crate::check(&app, &table);
        }
    }
}
