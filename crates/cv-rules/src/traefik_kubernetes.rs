//! Traefik's objects in Kubernetes (backlog 1067): the routes an `IngressRoute`, an `IngressRouteTCP`, or a plain
//! `Ingress` gives it, and the `Middleware` and `TraefikService` objects they name. Each becomes the settings the same
//! thing has in a file of Traefik's own, so [`crate::passed_on_traefik`] follows them by one set of rules.
//!
//! How Traefik does so itself was read in the source of 2.2.0, 2.11.0, 3.0.0, and 3.8.3 (`pkg/provider/kubernetes`) and
//! tried on 3.8.3 on 31 December 2026. A route that names something Traefik cannot find is not served at all.
//!
//! An object is known here by its namespace and name (`shop/sign-in`), and by `/sign-in` where its file writes no
//! namespace: whoever applies the file then chooses one.

use crate::Folder;
use crate::passed_on::signs_in;
use crate::terraform_source::Doubt;
use crate::traefik::{From, Setting, Source, from_yaml, settled};
use crate::unit::{Image, Layer, filled_in};
use crate::{kubernetes, traefik};
use sv_yaml::Value;

/// What a plain `Ingress` or a `Service` tells Traefik starts so.
const ANNOTATION: &str = "traefik.ingress.kubernetes.io/";

/// The host an address here stands for a `Service` by: `web.shop.svc`, with `-`, which no namespace is called, for one
/// not written.
const SERVICE: &str = ".svc";

/// What Kubernetes' own objects say of where a route leads, and whose a plain `Ingress` is.
#[derive(Debug, Default)]
pub struct Cluster {
    services: Vec<Service>,
    pods: Vec<Pods>,
    /// Each `IngressClass`: its name, and the program that serves it.
    classes: Vec<(String, String)>,
    /// Each plain `Ingress`, until [`settle`] has told whether Traefik serves it.
    ingresses: Vec<Ingress>,
    /// The file and line of each that [`settle`] left out as another program's.
    pub(crate) not_traefiks: Vec<(String, usize)>,
}

#[derive(Debug)]
struct Service {
    namespace: String,
    name: String,
    /// The labels of the pods it sends to. None for one that leads out of the cluster.
    selector: Vec<(String, String)>,
    /// The middlewares it asks Traefik for, where a plain `Ingress` leads to it.
    middlewares: Vec<(Option<String>, usize)>,
}

#[derive(Debug)]
struct Pods {
    namespace: String,
    labels: Vec<(String, String)>,
    images: Vec<String>,
}

#[derive(Debug)]
struct Ingress {
    source: Source,
    class: Option<String>,
    /// It says something to Traefik by name.
    told: bool,
}

/// What a `Service` leads to, by the images of the pods it picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Behind {
    /// The one program here that is none of the well-known ones.
    App,
    /// A well-known program: a database, a dashboard, another proxy.
    Another,
    Unknown,
}

fn text(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::text)
}

/// The namespace an object's file writes, unless Helm fills it in.
fn namespace(document: &Value) -> String {
    text(document.get("metadata").and_then(|m| m.get("namespace")))
        .filter(|name| !filled_in(name))
        .unwrap_or_default()
        .to_owned()
}

fn name(document: &Value) -> &str {
    text(document.get("metadata").and_then(|m| m.get("name"))).unwrap_or("unnamed")
}

fn items(value: Option<&Value>) -> &[Value] {
    match value {
        Some(Value::Seq(items)) => items,
        _ => &[],
    }
}

fn labels(value: Option<&Value>) -> Vec<(String, String)> {
    match value {
        Some(Value::Map(pairs)) => pairs
            .iter()
            .filter_map(|(key, value)| Some((key.clone(), value.text()?.to_owned())))
            .collect(),
        _ => Vec::new(),
    }
}

/// The items of an annotation's list, which has commas between.
fn listed(value: &Value) -> Vec<(Option<String>, usize)> {
    let line = value.line().unwrap_or(1);
    match value.text().filter(|text| !filled_in(text)) {
        None => vec![(None, line)],
        Some(text) => text
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(|item| (Some(item.to_owned()), line))
            .collect(),
    }
}

/// Reads what a manifest holds of these.
pub fn read(folder: &mut Folder, relative: &str, layer: Layer, documents: &[Value]) {
    for document in documents {
        let Some(kind) = text(document.get("kind")) else {
            continue;
        };
        let group = text(document.get("apiVersion")).and_then(|v| v.split('/').next());
        match (group, kind) {
            (Some("traefik.io" | "traefik.containo.us"), _) => {
                let mut source = of_object(relative, layer, document, kind);
                if let Some(source) = &mut source {
                    finished(&folder.built, source);
                }
                folder.traefik.extend(source);
            }
            (Some("networking.k8s.io" | "extensions"), "Ingress") => {
                let mut ingress = of_ingress(relative, layer, document);
                finished(&folder.built, &mut ingress.source);
                folder.cluster.ingresses.push(ingress);
            }
            (Some("networking.k8s.io"), "IngressClass") => {
                let controller = text(document.get("spec").and_then(|s| s.get("controller")));
                folder.cluster.classes.push((
                    name(document).to_owned(),
                    controller.unwrap_or_default().to_owned(),
                ));
            }
            (Some("v1"), "Service") => folder.cluster.services.push(Service {
                namespace: namespace(document),
                name: name(document).to_owned(),
                selector: labels(document.get("spec").and_then(|s| s.get("selector"))),
                middlewares: annotation(document, "service.middlewares")
                    .map(listed)
                    .unwrap_or_default(),
            }),
            _ => {}
        }
        for workload in kubernetes::workloads(std::slice::from_ref(document)) {
            folder.cluster.pods.push(Pods {
                namespace: namespace(document),
                labels: labels(workload.metadata.and_then(|m| m.get("labels"))),
                images: workload
                    .containers()
                    .iter()
                    .filter(|w| !w.helper)
                    .map(|w| text(w.value.get("image")).unwrap_or_default().to_owned())
                    .collect(),
            });
        }
    }
}

/// A template's object with what Helm fills in as it is written, and any other's with who changes it.
fn finished(built: &crate::built::Built, source: &mut Source) {
    let Some(who) = built.finisher(&source.file) else {
        return;
    };
    let restore = |text: &str| built.restore(&source.file, text);
    source.name = restore(&source.name);
    for setting in &mut source.settings {
        setting.path = setting.path.iter().map(|part| restore(part)).collect();
        setting.value = setting.value.as_deref().map(restore);
    }
    source
        .doubts
        .push(Doubt::Open(format!("of {}, {who}", source.file)));
}

fn annotation<'a>(document: &'a Value, name: &str) -> Option<&'a Value> {
    let Some(Value::Map(pairs)) = document.get("metadata")?.get("annotations") else {
        return None;
    };
    // The part after the prefix is one of Traefik's own settings, whose letters' case it passes over.
    pairs
        .iter()
        .find(|(key, _)| {
            key.strip_prefix(ANNOTATION)
                .is_some_and(|rest| rest.eq_ignore_ascii_case(name))
        })
        .map(|(_, value)| value)
}

/// Settings of one object, in the words of a file of Traefik's own.
struct Writer {
    namespace: String,
    settings: Vec<Setting>,
    /// What was named in another namespace, as a report says it.
    crosses: Option<String>,
}

impl Writer {
    fn put(&mut self, path: &[&str], value: Option<String>, line: usize) {
        self.settings.push(Setting {
            path: path.iter().map(|part| (*part).to_owned()).collect(),
            value,
            line,
        });
    }

    /// That something was named in another namespace, if it was.
    fn crossed(&mut self, path: &[&str], line: usize) {
        if let Some(other) = self.crosses.take() {
            self.put(path, Some(other), line);
        }
    }

    fn list(&mut self, path: &[&str], items: Vec<(Option<String>, usize)>) {
        for (at, (item, line)) in items.into_iter().enumerate() {
            let place = format!("[{at}]");
            let path: Vec<&str> = path.iter().copied().chain([place.as_str()]).collect();
            self.put(&path, item, line);
        }
    }

    fn within(&mut self, named: Option<&str>) -> String {
        let within = named.filter(|n| !filled_in(n)).unwrap_or(&self.namespace);
        let within = within.to_owned();
        if within != self.namespace && !self.namespace.is_empty() {
            self.crosses = Some(format!("something in the namespace `{within}`"));
        }
        within
    }

    /// The object a route, a chain, or a service names: in its own namespace unless it says another. One of another
    /// provider's (`sign-in@file`) is in none.
    fn named(&mut self, object: &Value) -> (Option<String>, usize) {
        let line = object.line().unwrap_or(1);
        let named = text(object.get("name")).map(|name| {
            if name.contains('@') {
                // Traefik takes one of its own objects named so for one of another namespace, whichever it is in.
                if name.ends_with("@kubernetescrd") {
                    self.crosses = Some(format!("`{name}`"));
                }
                name.to_owned()
            } else {
                format!("{}/{name}", self.within(text(object.get("namespace"))))
            }
        });
        (named, line)
    }

    fn all_named(&mut self, objects: Option<&Value>) -> Vec<(Option<String>, usize)> {
        items(objects).iter().map(|o| self.named(o)).collect()
    }

    /// The address that stands for a `Service`.
    fn address(&mut self, service: &Value, port: Option<&str>) -> Option<String> {
        let name = text(service.get("name"))?;
        let within = self.within(text(service.get("namespace")));
        let within = if within.is_empty() { "-" } else { &within };
        Some(format!(
            "http://{name}.{within}{SERVICE}:{}",
            port.unwrap_or("80")
        ))
    }

    /// Everything a route or a `TraefikService` leads to, as one service that shares its requests out among them.
    fn services(&mut self, key: &str, services: &[&Value]) {
        for (at, service) in services.iter().enumerate() {
            let line = service.line().unwrap_or(1);
            let place = format!("[{at}]");
            let another = text(service.get("kind")) == Some("TraefikService")
                || text(service.get("name")).is_none_or(|name| name.contains('@'));
            let to = if another {
                self.named(service).0
            } else {
                let own = format!("{key}~{at}");
                let address = self.address(service, text(service.get("port")));
                self.put(
                    &[
                        "http",
                        "services",
                        &own,
                        "loadBalancer",
                        "servers",
                        "[0]",
                        "url",
                    ],
                    address,
                    line,
                );
                let middlewares = self.all_named(service.get("middlewares"));
                self.list(&["http", "services", &own, "middlewares"], middlewares);
                Some(own)
            };
            self.put(
                &[
                    "http", "services", key, "weighted", "services", &place, "name",
                ],
                to,
                line,
            );
        }
    }
}

/// An object of one of Traefik's own kinds that a rule speaks of. Its names count to the letter, since Kubernetes drops
/// one it does not know.
fn of_object(relative: &str, layer: Layer, document: &Value, kind: &str) -> Option<Source> {
    let line = document.line().unwrap_or(1);
    let called = name(document);
    let mut out = Writer {
        namespace: namespace(document),
        settings: Vec::new(),
        crosses: None,
    };
    let key = format!("{}/{called}", out.namespace);
    let spec = document.get("spec");
    match kind {
        "IngressRoute" => routes(&mut out, &key, line, document),
        "IngressRouteTCP" => connections(&mut out, &key, line, spec),
        "Middleware" => middleware(&mut out, &key, line, spec),
        "TraefikService" => {
            let at = |path: &[&str]| path.iter().try_fold(spec?, |at, key| at.get(key));
            let mut services: Vec<&Value> = Vec::new();
            for list in [
                &["weighted", "services"][..],
                &["highestRandomWeight", "services"],
                &["mirroring", "mirrors"],
            ] {
                services.extend(items(at(list)));
            }
            for one in [
                &["mirroring"][..],
                &["failover", "service"],
                &["failover", "fallback"],
            ] {
                services.extend(at(one));
            }
            out.services(&key, &services);
            out.crossed(&["http", "services", &key, "crosses"], line);
        }
        "ServersTransport" => out.setting(
            &["http", "serversTransports", called, "insecureSkipVerify"],
            spec,
            &["insecureSkipVerify"],
        ),
        "ServersTransportTCP" => out.setting(
            &[
                "tcp",
                "serversTransports",
                called,
                "tls",
                "insecureSkipVerify",
            ],
            spec,
            &["tls", "insecureSkipVerify"],
        ),
        "TLSOption" => {
            out.setting(
                &["tls", "options", called, "minVersion"],
                spec,
                &["minVersion"],
            );
            // One with no lowest version of its own is still an option that sites can use.
            if out.settings.is_empty() {
                out.put(&["tls", "options", called], Some(String::new()), line);
            }
        }
        _ => return None,
    }
    if out.settings.is_empty() {
        return None;
    }
    let mut doubts = Vec::new();
    if spec.and_then(|s| s.get("spiffe")).is_some() {
        doubts.push(Doubt::Replaced(
            "its `spiffe` checks the server in a way of its own".to_owned(),
        ));
    }
    Some(Source {
        from: From::Object,
        file: relative.to_owned(),
        line,
        layer,
        name: format!("{kind} `{called}` in {relative}"),
        settings: out.settings,
        doubts,
        image: None,
    })
}

impl Writer {
    /// One setting of an object's, when it is written.
    fn setting(&mut self, path: &[&str], spec: Option<&Value>, within: &[&str]) {
        let written = within
            .iter()
            .try_fold(spec, |at, key| Some(at?.get(key)))
            .flatten()
            .filter(|value| !matches!(value, Value::Null));
        if let Some(value) = written {
            let line = value.line().unwrap_or(1);
            self.put(path, value.text().and_then(settled), line);
        }
    }
}

fn routes(out: &mut Writer, key: &str, line: usize, document: &Value) {
    // That there is one, whatever can be read of it.
    out.put(&["http", "routers", key], Some(String::new()), line);
    let Some(spec) = document.get("spec") else {
        return;
    };
    // Not Traefik's own field: an `IngressRoute` has its class in the annotation, or, of late, here.
    let class = spec
        .get("ingressClassName")
        .or_else(|| class_annotation(document));
    for (at, route) in items(spec.get("routes")).iter().enumerate() {
        let route_key = format!("{key}#{at}");
        let line = route.line().unwrap_or(line);
        // Traefik makes no route of one that says nothing of which requests, or is of a kind it does not know.
        let kind = text(route.get("kind")).unwrap_or("Rule");
        if route.get("match").is_none() || !(kind == "Rule" || filled_in(kind)) {
            continue;
        }
        let of_it = |last| ["http", "routers", route_key.as_str(), last];
        let entries = items(spec.get("entryPoints"))
            .iter()
            .map(|e| (e.text().and_then(settled), e.line().unwrap_or(line)))
            .collect();
        let middlewares = out.all_named(route.get("middlewares"));
        let above = out.all_named(spec.get("parentRefs"));
        // First, as the line the route is on.
        out.put(
            &of_it("rule"),
            text(route.get("match")).map(str::to_owned),
            line,
        );
        out.list(&of_it("entryPoints"), entries);
        out.list(&of_it("middlewares"), middlewares);
        out.list(&of_it("parentRefs"), above);
        if let Some(class) = class {
            out.put(&of_it("ingressClass"), class.text().and_then(settled), line);
        }
        let services: Vec<&Value> = items(route.get("services")).iter().collect();
        if !services.is_empty() {
            out.put(&of_it("service"), Some(route_key.clone()), line);
            out.services(&route_key, &services);
        }
        out.crossed(&of_it("crosses"), line);
    }
}

fn connections(out: &mut Writer, key: &str, line: usize, spec: Option<&Value>) {
    let routes = items(spec.and_then(|s| s.get("routes"))).iter().enumerate();
    for (at, route) in routes {
        let key = format!("{key}#{at}");
        let line = route.line().unwrap_or(line);
        out.put(
            &["tcp", "routers", &key, "service"],
            Some(key.clone()),
            line,
        );
        for (at, service) in items(route.get("services")).iter().enumerate() {
            let place = format!("[{at}]");
            let address = out.address(service, text(service.get("port")));
            out.put(
                &[
                    "tcp",
                    "services",
                    &key,
                    "loadBalancer",
                    "servers",
                    &place,
                    "address",
                ],
                address,
                service.line().unwrap_or(line),
            );
        }
    }
}

/// The parts of a middleware the rules read, as Kubernetes knows them.
const KNOWN: [&str; 13] = [
    "forwardAuth",
    "address",
    "authResponseHeaders",
    "authResponseHeadersRegex",
    "tls",
    "insecureSkipVerify",
    "headers",
    "customRequestHeaders",
    "basicAuth",
    "digestAuth",
    "headerField",
    "chain",
    "plugin",
];

fn misspelled(key: &str) -> bool {
    KNOWN
        .iter()
        .any(|known| known.eq_ignore_ascii_case(key) && *known != key)
}

/// A middleware's settings without those that Kubernetes drops for being spelled otherwise.
fn to_the_letter(value: &Value) -> Value {
    let Value::Map(pairs) = value else {
        return value.clone();
    };
    Value::Map(
        pairs
            .iter()
            .filter(|(name, _)| !misspelled(name))
            .map(|(name, value)| match name.as_str() {
                "tls" => (name.clone(), to_the_letter(value)),
                _ => (name.clone(), value.clone()),
            })
            .collect(),
    )
}

fn middleware(out: &mut Writer, key: &str, line: usize, spec: Option<&Value>) {
    let mut path = ["http", "middlewares", key].map(str::to_owned).to_vec();
    // That there is one, though it does nothing the rules ask of.
    out.put(&["http", "middlewares", key], Some(String::new()), line);
    let Some(Value::Map(pairs)) = spec else {
        return;
    };
    for (kind, value) in pairs {
        if misspelled(kind) {
            continue;
        }
        if kind == "chain" {
            let chain = out.all_named(value.get("middlewares"));
            out.list(&["http", "middlewares", key, "chain", "middlewares"], chain);
            out.crossed(&["http", "middlewares", key, "crosses"], line);
            continue;
        }
        let kept = match kind.as_str() {
            "forwardAuth" | "headers" | "basicAuth" | "digestAuth" => to_the_letter(value),
            _ => value.clone(),
        };
        path.push(kind.clone());
        from_yaml(&kept, "", &mut path, &mut out.settings);
        path.pop();
    }
}

fn class_annotation(document: &Value) -> Option<&Value> {
    let Some(Value::Map(pairs)) = document.get("metadata")?.get("annotations") else {
        return None;
    };
    pairs
        .iter()
        .find(|(key, _)| key == "kubernetes.io/ingress.class")
        .map(|(_, value)| value)
}

/// A plain `Ingress`: one route, which leads to every service its paths name.
fn of_ingress(relative: &str, layer: Layer, document: &Value) -> Ingress {
    let line = document.line().unwrap_or(1);
    let called = name(document);
    let mut out = Writer {
        namespace: namespace(document),
        settings: Vec::new(),
        crosses: None,
    };
    let key = format!("{}/{called}#", out.namespace);
    let spec = document.get("spec");
    let at = |path: &[&str]| path.iter().try_fold(spec?, |at, key| at.get(key));
    let of_it = |last| ["http", "routers", key.as_str(), last];
    out.put(&of_it("plainIngress"), Some("true".to_owned()), line);
    if let Some(entries) = annotation(document, "router.entrypoints") {
        out.list(&of_it("entryPoints"), listed(entries));
    }
    if let Some(middlewares) = annotation(document, "router.middlewares") {
        out.list(&of_it("middlewares"), listed(middlewares));
    }
    let mut backends: Vec<&Value> = Vec::new();
    // `backend` and `serviceName` are how it was written before Kubernetes 1.19.
    backends.extend(at(&["defaultBackend"]).or_else(|| at(&["backend"])));
    for rule in items(at(&["rules"])) {
        let paths = rule.get("http").and_then(|h| h.get("paths"));
        backends.extend(items(paths).iter().filter_map(|path| path.get("backend")));
    }
    for (at, backend) in backends.iter().enumerate() {
        let line = backend.line().unwrap_or(line);
        let place = format!("[{at}]");
        let own = format!("{key}~{at}");
        let service = backend.get("service");
        let named = text(service.and_then(|s| s.get("name"))).or(text(backend.get("serviceName")));
        let port = service.and_then(|s| s.get("port"));
        let port = text(port.and_then(|p| p.get("number")))
            .or(text(port.and_then(|p| p.get("name"))))
            .or(text(backend.get("servicePort")));
        let object = named.map(|name| {
            Value::Map(vec![(
                "name".to_owned(),
                Value::Scalar(name.to_owned(), line),
            )])
        });
        let address = object.and_then(|object| out.address(&object, port));
        out.put(
            &[
                "http",
                "services",
                &own,
                "loadBalancer",
                "servers",
                "[0]",
                "url",
            ],
            address,
            line,
        );
        out.put(
            &[
                "http", "services", &key, "weighted", "services", &place, "name",
            ],
            Some(own),
            line,
        );
    }
    if !backends.is_empty() {
        out.put(&of_it("service"), Some(key.clone()), line);
    }
    let told = matches!(
        document.get("metadata").and_then(|m| m.get("annotations")),
        Some(Value::Map(pairs)) if pairs.iter().any(|(key, _)| key.starts_with(ANNOTATION))
    );
    let class = at(&["ingressClassName"]).or_else(|| class_annotation(document));
    Ingress {
        source: Source {
            from: From::Object,
            file: relative.to_owned(),
            line,
            layer,
            name: format!("Ingress `{called}` in {relative}"),
            settings: out.settings,
            doubts: Vec::new(),
            image: None,
        },
        class: class.map(|c| c.text().unwrap_or("$").to_owned()),
        told,
    }
}

/// Which plain `Ingress`es are Traefik's, once every file is read. One of another program's is left out, and one that
/// may be either is kept with its doubt, where the folder has anything else of Traefik's.
pub fn settle(folder: &mut Folder) {
    let here = !folder.traefik.is_empty();
    let serves_all = folder.traefik.iter().any(|s| {
        s.starts_traefik()
            && s.has(&["providers", "kubernetesIngress"])
            && !s.has(&["providers", "kubernetesIngress", "ingressClass"])
    });
    for mut ingress in std::mem::take(&mut folder.cluster.ingresses) {
        let by_class = ingress.class.as_deref().map(|class| {
            if filled_in(class) {
                return None;
            }
            let program = folder
                .cluster
                .classes
                .iter()
                .find(|(name, _)| name == class);
            Some(match program {
                Some((_, program)) => program == "traefik.io/ingress-controller",
                None => class.to_ascii_lowercase().contains("traefik"),
            })
        });
        let whose = match by_class {
            Some(Some(whose)) => Some(whose),
            Some(None) if ingress.told => Some(true),
            None if ingress.told || serves_all => Some(true),
            // Another program's, or one nothing here speaks of.
            _ if !here => Some(false),
            _ => None,
        };
        match whose {
            Some(true) => {}
            Some(false) => {
                let left_out = (ingress.source.file, ingress.source.line);
                folder.cluster.not_traefiks.push(left_out);
                continue;
            }
            None => ingress.source.doubts.push(Doubt::Open(format!(
                "{} does not say which program serves it",
                ingress.source.name
            ))),
        }
        folder.traefik.push(ingress.source);
    }
}

/// An object's name as Traefik writes it in one word, before `@kubernetescrd`.
fn flattened(namespace: &str, name: &str) -> String {
    format!("{namespace}-{name}")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Whether what is named (`shop/sign-in`, or `shop-sign-in` from `shop-sign-in@kubernetescrd`) can be this object. A
/// namespace that is not written may be any: a route that names one Traefik does not find there is not served.
pub fn is_named(object: &str, named: &str) -> bool {
    let Some((own, name)) = object.split_once('/') else {
        return false;
    };
    if let Some((within, other)) = named.split_once('/') {
        return name == other && (own == within || own.is_empty() || within.is_empty());
    }
    if own.is_empty() {
        return named.ends_with(&format!("-{}", flattened("", name)))
            || named.ends_with(&format!("_{name}"));
    }
    named == flattened(own, name) || named == format!("{own}_{name}")
}

/// An object's name as a person reads it, where its file writes no namespace.
pub fn shown(key: &str) -> &str {
    key.strip_prefix('/').unwrap_or(key)
}

/// The `Service` an address stands for: its name, and its namespace when that is written.
pub fn service(host: &str) -> Option<(&str, Option<&str>)> {
    let host = host.strip_suffix(".cluster.local").unwrap_or(host);
    let (name, within) = host.strip_suffix(SERVICE)?.split_once('.')?;
    Some((name, (within != "-").then_some(within)))
}

/// Whether two addresses can be of one `Service`: `oauth2-proxy`, `oauth2-proxy.auth`, or the whole of its name.
pub fn same_service(host: &str, other: &str) -> bool {
    let parts = |host: &str| -> (String, Option<String>) {
        let bare = host.strip_suffix(".cluster.local").unwrap_or(host);
        let bare = bare.strip_suffix(SERVICE).unwrap_or(bare);
        match bare.split_once('.') {
            Some((name, within)) => (name.to_owned(), (within != "-").then(|| within.to_owned())),
            None => (bare.to_owned(), None),
        }
    };
    let ((name, within), (other, elsewhere)) = (parts(host), parts(other));
    name == other
        && match (within, elsewhere) {
            (Some(one), Some(two)) => one == two,
            _ => true,
        }
}

fn may_be(own: &str, within: Option<&str>) -> bool {
    own.is_empty() || within.is_none_or(|within| within == own)
}

impl Cluster {
    fn service(&self, name: &str, within: Option<&str>) -> Option<&Service> {
        self.services
            .iter()
            .find(|s| s.name == name && may_be(&s.namespace, within))
    }

    /// The middlewares a `Service` asks for, where a plain `Ingress` leads to it.
    pub fn asks_for(&self, name: &str, within: Option<&str>) -> &[(Option<String>, usize)] {
        self.service(name, within)
            .map_or(&[], |s| s.middlewares.as_slice())
    }

    /// What runs behind a `Service`.
    pub fn behind(&self, name: &str, within: Option<&str>) -> Behind {
        let Some(service) = self
            .service(name, within)
            .filter(|s| !s.selector.is_empty())
        else {
            return Behind::Unknown;
        };
        let known = |pods: &Pods| {
            !pods.images.is_empty()
                && pods.images.iter().all(|name| {
                    let image = Image::parse(name);
                    !image.unread()
                        && (image.is_another_program()
                            || traefik::is_image(name)
                            || signs_in(&image.repository))
                })
        };
        let picked = |pods: &&Pods| {
            may_be(&pods.namespace, within)
                && service
                    .selector
                    .iter()
                    .all(|label| pods.labels.contains(label))
        };
        let mut found = self.pods.iter().filter(picked).peekable();
        if found.peek().is_none() {
            return Behind::Unknown;
        }
        if found.clone().all(known) {
            return Behind::Another;
        }
        let own: std::collections::BTreeSet<Vec<String>> = self
            .pods
            .iter()
            .filter(|pods| !known(pods))
            .map(|pods| {
                let images = pods.images.iter();
                images.map(|name| Image::parse(name).repository).collect()
            })
            .collect();
        if own.len() == 1 && found.any(|pods| !known(pods)) {
            Behind::App
        } else {
            Behind::Unknown
        }
    }
}
