//! What a file sets that no rule speaks of is named, once and without its value, and what a rule reads is not
//! (backlog 1082).

use crate::traefik_tests::checked;

/// Each part of a file with something named in it, and the names.
fn named(files: &[(&str, &str)]) -> Vec<(String, String)> {
    let checked = checked(files);
    assert!(checked.unread.is_empty(), "{:?}", checked.unread);
    assert!(!checked.read.is_empty(), "the setup: nothing was read");
    checked
        .read_past
        .iter()
        .map(|p| (p.part.clone(), p.settings.join(", ")))
        .collect()
}

fn one(file: &str, text: &str) -> (String, String) {
    let all = named(&[(file, text)]);
    assert_eq!(all.len(), 1, "{all:?}");
    all[0].clone()
}

fn says(file: &str, text: &str, part: &str, names: &str) {
    assert_eq!(one(file, text), (part.to_owned(), names.to_owned()));
}

// ---- nginx ------------------------------------------------------------------------------------------------------

const NGINX: &str = "\
user nginx;
events { worker_connections 1024; }
http {
  include /etc/nginx/mime.types;
  server_tokens off;
  map $http_upgrade $connection_upgrade { default upgrade; '' close; }
  types { text/html html; }
  upstream app { server app:3000; keepalive 8; }
  server {
    listen 443 ssl;
    server_name shop.example;
    ssl_protocols TLSv1.2 TLSv1.3;
    add_header X-Note never-said;
    location / { proxy_pass https://app; proxy_ssl_verify off; proxy_set_header Host $host; }
    location /files { autoindex on; add_header X-Other never-said; }
    location /sum { content_by_lua_block { local secret = 1; } }
    if ($bad) { return 403; }
  }
}
";

#[test]
fn nginx_names_each_directive_once_and_not_what_is_read_or_only_routes() {
    says(
        "nginx.conf",
        NGINX,
        "the nginx configuration",
        "user, worker_connections, add_header, proxy_ssl_verify, autoindex, content_by_lua_block",
    );
    let checked = checked(&[("nginx.conf", NGINX)]);
    assert_eq!(checked.read_past[0].line, 1);
    assert_eq!(checked.read_past[0].file, "nginx.conf");
}

#[test]
fn an_nginx_file_that_sets_only_what_is_read_has_nothing_named() {
    let text = "http {\n  server_tokens off;\n  ssl_protocols TLSv1.3;\n  server {\n    listen 443 ssl;\n    \
                location / { proxy_pass http://app; proxy_set_header X-User \"\"; }\n  }\n}\n";
    assert_eq!(named(&[("nginx.conf", text)]), []);
}

#[test]
fn an_included_file_is_named_for_itself_when_it_is_here_and_by_its_place_when_it_is_not() {
    let main = "http {\n  include conf.d/*.conf;\n  include /etc/elsewhere/*.inc;\n  include fastcgi_params;\n}\n";
    let site = "server {\n  listen 80;\n  autoindex on;\n}\n";
    let mut all = named(&[("nginx/nginx.conf", main), ("nginx/conf.d/site.conf", site)]);
    all.sort();
    let of_nginx = |names: &str| ("the nginx configuration".to_owned(), names.to_owned());
    assert_eq!(
        all,
        [
            of_nginx("autoindex"),
            of_nginx("include /etc/elsewhere/*.inc")
        ]
    );
    // With the file gone, its include is no longer answered for.
    says(
        "nginx/nginx.conf",
        main,
        "the nginx configuration",
        "include conf.d/*.conf, include /etc/elsewhere/*.inc",
    );
}

// ---- Caddy ------------------------------------------------------------------------------------------------------

#[test]
fn caddy_names_what_is_inside_the_directives_it_knows_and_no_word_of_the_person_s() {
    let text = "\
{
	admin 0.0.0.0:2019
	auto_https off
	servers {
		trusted_proxies static private_ranges
	}
}
(common) {
	header -Server
}
shop.example, www.shop.example {
	import common
	import sites/*
	@api path /api/*
	tls internal {
		protocols tls1.2
		ciphers TLS_RSA_WITH_AES_128_CBC_SHA
	}
	handle @api {
		reverse_proxy app:3000 {
			header_up Host {host}
			lb_policy first
			transport http {
				tls_insecure_skip_verify
			}
		}
	}
	basic_auth {
		bob never-said
	}
	redir /old /new
	file_server browse
}
";
    says(
        "Caddyfile",
        text,
        "the Caddyfile",
        "admin, servers.trusted_proxies, header, import sites/*, tls, tls.ciphers, \
         reverse_proxy.transport.tls_insecure_skip_verify, basic_auth, file_server",
    );
}

#[test]
fn a_caddyfile_that_sets_only_what_is_read_has_nothing_named() {
    let text = "shop.example {\n\ttls {\n\t\tprotocols tls1.2\n\t}\n\treverse_proxy app:3000 {\n\t\theader_up -X-User\n\t}\n}\n";
    assert_eq!(named(&[("Caddyfile", text)]), []);
    // One site with no braces of its own.
    says(
        "Caddyfile",
        "shop.example\nreverse_proxy app:3000\nbasic_auth\n",
        "the Caddyfile",
        "basic_auth",
    );
}

// ---- The hosting platforms --------------------------------------------------------------------------------------

#[test]
fn fly_s_settings_are_named() {
    let text = "\
app = \"shop\"
[env]
SECRET = \"never-said\"
[http_service]
internal_port = 8080
force_https = true
auto_stop_machines = \"stop\"
[http_service.tls_options]
versions = [\"TLSv1.2\"]
alpn = [\"h2\"]
[[services]]
protocol = \"tcp\"
[[services.ports]]
port = 443
handlers = [\"tls\"]
proxy_proto_options = {}
";
    says(
        "fly.toml",
        text,
        "the Fly.io configuration",
        "env, http_service.auto_stop_machines, http_service.tls_options.alpn, services.ports.proxy_proto_options",
    );
    let line = checked(&[("fly.toml", text)]).read_past[0].line;
    assert_eq!(line, 2);
    let read = "app = \"shop\"\n[http_service]\nforce_https = true\ntls_options = { versions = [\"TLSv1.2\"] }\n";
    assert_eq!(named(&[("fly.toml", read)]), []);
}

#[test]
fn render_s_settings_are_named_and_who_may_reach_an_app_is_one() {
    let text = "\
services:
  - type: web
    name: shop
    plan: free
    ipAllowList:
      - source: 0.0.0.0/0
    headers:
      - path: /*
        name: X-Frame-Options
        value: never-said
      - path: /*
        name: Strict-Transport-Security
        value: max-age=63072000
  - type: keyvalue
    name: cache
    ipAllowList: []
databases:
  - name: db
    ipAllowList: []
    user: shop
";
    says(
        "render.yaml",
        text,
        "the Render configuration",
        "services.plan, services.ipAllowList, headers: X-Frame-Options, databases.user",
    );
    let read = "services:\n  - type: keyvalue\n    name: cache\n    ipAllowList: []\ndatabases:\n  - name: db\n    ipAllowList: []\n";
    assert_eq!(named(&[("render.yaml", read)]), []);
}

#[test]
fn vercel_s_and_netlify_s_settings_are_named() {
    let vercel = "\
{
  \"rewrites\": [],
  \"public\": true,
  \"routes\": [{\"src\": \"/\", \"headers\": {\"X-A\": \"never-said\"}}],
  \"images\": {\"dangerouslyAllowSVG\": false, \"domains\": []},
  \"headers\": [{\"source\": \"/\", \"headers\": [{\"key\": \"X-Frame-Options\", \"value\": \"never-said\"}]}]
}
";
    says(
        "vercel.json",
        vercel,
        "the Vercel configuration",
        "public, routes.headers, images.domains, headers: X-Frame-Options",
    );
    assert_eq!(
        named(&[(
            "vercel.json",
            "{\"rewrites\": [], \"images\": {\"dangerouslyAllowSVG\": false}}"
        )]),
        []
    );
    let netlify = "[build]\npublish = \"dist\"\n[build.environment]\nKEY = \"never-said\"\n[[redirects]]\nfrom = \"/a\"\nto = \"/b\"\n";
    says(
        "netlify.toml",
        netlify,
        "the Netlify configuration",
        "build.publish, build.environment",
    );
}

// ---- Traefik ----------------------------------------------------------------------------------------------------

#[test]
fn a_file_of_traefik_s_has_its_settings_named_with_a_star_for_a_name_the_person_chose() {
    let start = "\
log: {level: DEBUG}
api: {insecure: false, dashboard: true}
providers:
  docker: {exposedByDefault: false, endpoint: never-said}
  file: {filename: /routes.yml, watch: true}
entryPoints:
  mine:
    address: ':443'
    forwardedHeaders: {insecure: false, connection: [X-A]}
    http: {tls: {certResolver: mine}}
    transport: {respondingTimeouts: {readTimeout: 0}}
certificatesResolvers:
  mine: {acme: {email: never-said, storage: acme.json}}
";
    says(
        "traefik.yml",
        start,
        "the Traefik configuration",
        "log.level, api.dashboard, providers.docker.endpoint, entryPoints.*.forwardedHeaders.connection, \
         entryPoints.*.transport, certificatesResolvers.*.acme",
    );
    let routes = "\
http:
  routers:
    mine: {rule: 'Host(`a`)', service: mine, middlewares: [mine]}
  middlewares:
    mine: {rateLimit: {average: 10}}
    users: {basicAuth: {users: ['never-said']}}
    both: {headers: {customResponseHeaders: {X-Mine: never-said}, customRequestHeaders: {X-User: ''}}}
    check: {forwardAuth: {address: 'http://auth', trustForwardHeader: true, tls: {insecureSkipVerify: false}}}
    path: {stripPrefix: {prefixes: [/a]}}
  services:
    mine: {loadBalancer: {servers: [{url: 'http://shop:80'}], sticky: {cookie: {secure: false}}}}
tls:
  options:
    mine: {minVersion: VersionTLS12, cipherSuites: [never-said]}
";
    says(
        "routes.yml",
        routes,
        "the Traefik configuration",
        "http.middlewares.*.rateLimit, http.middlewares.*.basicAuth, http.middlewares.*.headers.customResponseHeaders, \
         http.middlewares.*.forwardAuth.trustForwardHeader, http.services.*.loadBalancer.sticky, \
         tls.options.*.cipherSuites",
    );
}

#[test]
fn a_traefik_file_that_sets_only_what_is_read_has_nothing_named() {
    let start = "\
api: {insecure: false}
providers: {docker: {}, kubernetesCRD: {allowCrossNamespace: true, ingressClass: a}}
entryPoints:
  web:
    address: ':80'
    asDefault: true
    forwardedHeaders: {insecure: false, trustedIPs: [10.0.0.1]}
    proxyProtocol: {insecure: false, trustedIPs: [10.0.0.1]}
    http: {tls: {}, middlewares: [a], aliasHeadersStrategy: delete}
serversTransport: {insecureSkipVerify: false}
";
    assert_eq!(named(&[("traefik.yml", start)]), []);
    let routes = "\
http:
  routers: {a: {rule: x, service: a, middlewares: [a], entryPoints: [web], tls: {}}}
  middlewares:
    a: {chain: {middlewares: [b]}}
    b: {forwardAuth: {address: x, authResponseHeaders: [X-User], authResponseHeadersRegex: x}}
    c: {headers: {customRequestHeaders: {X-User: ''}}}
  services: {a: {loadBalancer: {servers: [{url: 'http://a'}]}}}
  serversTransports: {a: {insecureSkipVerify: false}}
tls: {options: {default: {minVersion: VersionTLS12}}}
";
    assert_eq!(named(&[("routes.yml", routes)]), []);
}

#[test]
fn traefik_s_flags_and_labels_are_named_with_the_service_they_are_on() {
    let text = "\
services:
  shop:
    image: shop
    restart: always
    labels:
      - traefik.http.routers.mine.rule=Host(`a`)
      - traefik.http.middlewares.mine.ipallowlist.sourcerange=never-said
  edge:
    image: traefik:v3.8
    command: [--api.dashboard=true, --providers.docker=true, --providers.docker.exposedbydefault=false]
";
    let service = |name: &str| format!("compose service `{name}`");
    assert_eq!(
        named(&[("compose.yaml", text)]),
        [
            (
                service("shop"),
                "restart, labels: traefik.http.middlewares.*.ipallowlist".to_owned()
            ),
            (
                format!("Traefik in {}", service("edge")),
                "api.dashboard".to_owned()
            ),
        ]
    );
}

// ---- Kubernetes -------------------------------------------------------------------------------------------------

fn object(api: &str, kind: &str, name: &str, spec: &str) -> String {
    format!("---\napiVersion: {api}\nkind: {kind}\nmetadata: {{name: {name}}}\n{spec}")
}

#[test]
fn a_pod_s_own_settings_are_named_beside_its_security_settings() {
    let text = object(
        "apps/v1",
        "Deployment",
        "web",
        "spec:\n  template:\n    spec:\n      automountServiceAccountToken: true\n      hostUsers: false\n      \
         hostNetwork: false\n      securityContext: {runAsNonRoot: true, fsGroup: 1000}\n      volumes: [{name: a, emptyDir: {}}]\n      \
         containers: [{name: web, image: 'shop:1'}]\n",
    );
    says(
        "web.yaml",
        &text,
        "the pod of Deployment `web`",
        "automountServiceAccountToken, hostUsers, securityContext.fsGroup",
    );
    assert_eq!(checked(&[("web.yaml", &text)]).read_past[0].line, 8);
}

#[test]
fn an_object_that_runs_nothing_is_named_by_its_kind_once() {
    let rbac = "rbac.authorization.k8s.io/v1";
    let text = [
        object("v1", "Secret", "a", "data: {k: never-said}\n"),
        object("v1", "Secret", "b", ""),
        object(rbac, "ClusterRoleBinding", "a", ""),
        object("v1", "Service", "a", "spec: {type: LoadBalancer}\n"),
        object(
            "networking.k8s.io/v1",
            "IngressClass",
            "a",
            "spec: {controller: x}\n",
        ),
    ]
    .concat();
    says(
        "all.yaml",
        &text,
        "the Kubernetes file",
        "Secret, ClusterRoleBinding, Service",
    );
}

#[test]
fn an_ingress_is_named_unless_it_is_read_as_traefik_s() {
    let ingress = |name: &str, class: &str| {
        object(
            "networking.k8s.io/v1",
            "Ingress",
            name,
            &format!("spec: {{ingressClassName: {class}, rules: []}}\n"),
        )
    };
    let secret = object("v1", "Secret", "a", "");
    assert_eq!(named(&[("a.yaml", &ingress("a", "traefik"))]), []);
    says(
        "a.yaml",
        &ingress("a", "nginx"),
        "the Kubernetes file",
        "Ingress",
    );
    // One of each in a file, after an object of another kind.
    let all = [secret, ingress("a", "traefik"), ingress("b", "nginx")].concat();
    says("a.yaml", &all, "the Kubernetes file", "Secret, Ingress");
}

#[test]
fn traefik_s_own_objects_are_named_by_what_they_set_or_by_their_kind() {
    let traefik = "traefik.io/v1alpha1";
    let of = |kind: &str, spec: &str| object(traefik, kind, "a", &format!("spec: {spec}\n"));
    let part = |kind: &str| format!("{kind} `a`");
    let is = |kind: &str, spec: &str, part: &str, names: &str| {
        says("a.yaml", &of(kind, spec), part, names);
    };
    is(
        "TLSOption",
        "{minVersion: VersionTLS12, cipherSuites: [x]}",
        &part("TLSOption"),
        "cipherSuites",
    );
    is(
        "Middleware",
        "{ipAllowList: {sourceRange: [never-said]}, stripPrefix: {prefixes: [/a]}}",
        &part("Middleware"),
        "http.middlewares.*.ipAllowList",
    );
    is(
        "IngressRoute",
        "{routes: [{match: x, kind: Rule, services: [{name: a, port: 80, sticky: {cookie: {}}}]}]}",
        &part("IngressRoute"),
        "routes.services.sticky",
    );
    is("TLSStore", "{}", "the Kubernetes file", "TLSStore");
    // The same word in another program's object is that program's.
    says(
        "a.yaml",
        &object("example.com/v1", "Middleware", "a", "spec: {chain: {}}\n"),
        "the Kubernetes file",
        "Middleware",
    );
    for (kind, spec) in [
        ("TLSOption", "{minVersion: VersionTLS12}"),
        ("ServersTransport", "{insecureSkipVerify: false}"),
        ("ServersTransportTCP", "{tls: {insecureSkipVerify: false}}"),
        (
            "Middleware",
            "{headers: {customRequestHeaders: {X-User: ''}}}",
        ),
        ("TraefikService", "{weighted: {services: []}}"),
    ] {
        assert_eq!(named(&[("a.yaml", &of(kind, spec))]), [], "{kind}");
    }
}

// ---- Compose ----------------------------------------------------------------------------------------------------

#[test]
fn how_a_compose_service_is_built_is_named_beside_which_dockerfile() {
    let service = |build: &str| {
        format!("services:\n  web:\n    image: shop\n    user: '1000'\n    build: {build}\n")
    };
    says(
        "compose.yaml",
        &service(
            "{context: ., dockerfile: Dockerfile, privileged: true, entitlements: [x], args: {A: never-said}}",
        ),
        "compose service `web`",
        "build.privileged, build.entitlements, build.args",
    );
    for build in [
        ".",
        "{context: ., dockerfile: Dockerfile}",
        "{dockerfile_inline: FROM a}",
    ] {
        assert_eq!(named(&[("compose.yaml", &service(build))]), [], "{build}");
    }
}
