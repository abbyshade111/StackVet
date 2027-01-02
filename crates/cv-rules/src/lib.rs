//! ConfigVet's rules over the files that say how an app is deployed (ADR-157; backlog 0687, part 2 of the design
//! entry's build order). Files only: nothing in this crate opens a network connection.
//!
//! A run reads the folder once (`sv_scan::files::Listing`, the walk `sv` uses), turns each deployment layer into
//! [`unit::Unit`]s (a Dockerfile, a compose file, Kubernetes manifests, a Terraform plan as JSON or its source), and asks each rule
//! of [`rules`] about every unit. Each answer is one of five outcomes ([`outcome::Outcome`]), and each outcome becomes
//! evidence in `sv`'s own types (`sv_core::Finding`, `sv_core::Verified`) or a line saying what was not assessed.
//!
//! One rule has one home (ADR-157, decision 1): a check `sv` already has stays in `sv`. Where a rule here meets a
//! value `sv` reports (a Dockerfile's final stage setting `NODE_ENV=development`, `sv`'s
//! `config.development-server-started`), it lists the value and leaves the finding to `sv`.

// No `unwrap()`, `dbg!`, `todo!`, or `unimplemented!` outside tests: what can fail says why with `expect`, or is
// handled (the review of 23 December 2026; `lints_tests.rs` in `sv-frameworks` holds that every crate says this).
#![cfg_attr(
    not(test),
    deny(
        clippy::indexing_slicing,
        clippy::string_slice,
        clippy::unwrap_used,
        clippy::dbg_macro,
        // A library prints nothing: what it has to say goes back to the program, which says it (backlog 1101).
        clippy::print_stderr,
        clippy::print_stdout,
        clippy::todo,
        clippy::unimplemented
    )
)]
// Nothing is taken by its position either (`words[n]`, `text[a..b]`): every line here reads text somebody else wrote, and
// a place past its end stops the whole run (backlog 0883). `get` says what to do when it is not there.
// No `unsafe` in this crate, and none can be added without taking this line out (backlog 0925).
#![forbid(unsafe_code)]

pub mod built;
pub mod caddy;
pub mod cloudformation;
pub mod compose;
#[cfg(test)]
mod cut_short_tests;
pub mod defaults;
pub mod dockerfile;
pub mod ecs;
mod env_file;
mod flask;
pub mod hardening;
pub mod hcl;
pub mod helm;
pub mod images;
pub mod joins;
pub mod kubernetes;
mod laravel;
mod lexed;
mod next_js;
pub mod nginx;
pub mod no_reader;
pub mod outcome;
pub mod passed_on;
pub mod passed_on_caddy;
pub mod passed_on_nginx;
pub mod passed_on_traefik;
pub mod patches;
pub mod platforms;
pub mod pods;
pub mod proxies;
mod rails;
pub mod rules;
mod skipped;
mod started;
pub mod systemd;
pub mod systemd_env;
pub mod terraform;
pub mod terraform_follow;
pub mod terraform_source;
pub mod traefik;
pub mod traefik_kubernetes;
pub mod traefik_rules;
pub mod traefik_started;
pub mod traefik_trust;
pub mod unit;

use serde::Serialize;
use std::path::Path;
use sv_scan::dockerfiles::{self, may_be_dockerfile};
use sv_scan::files::{Entry, Listing};
use unit::Unit;

/// One directive of a proxy's configuration (nginx's or a Caddyfile's, backlog 0737): its name, its words, the line it
/// starts on, and the directives of its block, when it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directive {
    pub name: String,
    pub args: Vec<String>,
    pub line: usize,
    pub block: Option<Vec<Directive>>,
}

/// A Dockerfile, read.
#[derive(Debug, Clone)]
pub struct Dockerfile {
    pub file: String,
    pub stages: Vec<dockerfile::Stage>,
}

/// A part of a file the rules read that they could not read, and why: a compose service holding an alias, say
/// (backlog 0750). The rest of the file was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InPart {
    pub file: String,
    pub part: String,
    pub line: usize,
    pub why: String,
}

/// Settings a file sets that `cv` read past and has no rule for, so they were not assessed (backlog 0820). Said with what
/// was not examined, never counted as safe. Each is named without its value, but for a mount, a device, or a file
/// included, which says nothing without it:
///
/// - a compose service's settings other than those `compose::READ` names; each mount no rule speaks of, as
///   `volumes: SOURCE:TARGET` (backlogs 0920, 0928, and 0929), and each device, as `devices: SOURCE:TARGET` or
///   `device_cgroup_rules: RULE` (backlog 0921); and what `build:` holds beside which Dockerfile (backlog 1082);
/// - a Dockerfile's instructions other than `FROM`, `ENV`, and `USER`, and those that start an app (backlog 1061);
/// - a Kubernetes container's settings, its pod's, and the kinds of object that run nothing (backlogs 0849 and 1082);
/// - of Terraform and CloudFormation, the kinds of resource, and of systemd, a service's settings; and
/// - what nginx, Caddy, Traefik, and a hosting platform's file set ([`skipped`], backlog 1082).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReadPast {
    pub file: String,
    /// The part of the file, such as "compose service `web`", or "the Dockerfile".
    pub part: String,
    pub line: usize,
    pub settings: Vec<String>,
}

/// A file the rules wanted and could not read, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unread {
    pub file: String,
    pub why: String,
}

/// A deployment file that was not read because of where it is: in a folder named like test code (`tests`, `fixtures`,
/// `examples`, and the like), or under a test file's name (backlog 1005). It may be the app's real one, kept under
/// `examples/`, so it is named and never passed over in silence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeftOut {
    pub file: String,
    /// The kind of deployment file it is, in the words the files read are listed in.
    pub kind: &'static str,
    pub why: String,
    /// `stackvet.toml` names the folder as not the app, so the owner has said the same: said, and no gap.
    pub named_not_the_app: bool,
}

/// What `stackvet.toml` says of the app that a rule here joins to a deployment file. Whoever calls reads the file, as
/// `sv` reads it (`cv-cli` does, through `sv-manifest`), so this crate holds no second reader of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Declared {
    /// `[stack.auth]` says a proxy in front of the app signs people in and names them in a header (ADR-171).
    pub identity_header: Option<IdentityHeader>,
}

/// The header a proxy names who is signed in with, and the file that says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityHeader {
    /// The file it was read from, relative to the folder: `stackvet.toml`.
    pub file: String,
    pub header: String,
}

/// What the folder holds that the rules read.
#[derive(Debug, Default)]
pub struct Folder {
    /// What `stackvet.toml` says, when the caller read it (backlog 0821). Empty otherwise.
    pub declared: Declared,
    pub dockerfiles: Vec<Dockerfile>,
    /// Compose services, Kubernetes containers, and ECS containers.
    pub units: Vec<Unit>,
    /// Kubernetes pods, with the security settings the Pod Security Standards speak of (backlog 0904).
    pub pods: Vec<pods::Pod>,
    /// Amazon ECS tasks, with what they set for all their containers (backlog 1045).
    pub ecs_tasks: Vec<ecs::Task>,
    /// `package.json` files, with their text.
    pub package_jsons: Vec<(String, String)>,
    /// What each `.dockerignore` says, or one named for a Dockerfile (`web.Dockerfile.dockerignore`): what is left out of the
    /// images built here (backlog 1058).
    pub ignores: Vec<(String, String)>,
    /// Every folder below this one that holds a file, for telling what a Dockerfile copies.
    pub folders: std::collections::BTreeSet<String>,
    /// Python dependency files (`requirements*.txt`, `pyproject.toml`, `Pipfile`), with their text.
    pub python_deps: Vec<(String, String)>,
    /// Django settings modules (`settings.py`, or a `.py` file in a `settings` folder), with their text.
    pub django_settings: Vec<(String, String)>,
    /// What the app's Python says of Flask's settings (backlog 0899).
    pub python: flask::Python,
    /// What is in a Rails app's `config/`, and its `Gemfile`s (backlog 0899).
    pub rails: Vec<rails::RailsFile>,
    /// `composer.json` files, with their text, and Laravel's `config/app.php` (backlog 0899).
    pub composer_jsons: Vec<(String, String)>,
    pub app_phps: Vec<(String, String)>,
    /// `next.config.js`, by any of its names, with its text (backlog 0899).
    pub next_configs: Vec<(String, String)>,
    /// nginx's configuration files, read (backlog 0737).
    pub nginx: Vec<(String, Vec<Directive>)>,
    /// Caddyfiles, read (backlog 0737).
    pub caddyfiles: Vec<(String, Vec<Directive>)>,
    /// Terraform plans as JSON, with their text, for drift against a live account (backlog 0733).
    pub plans: Vec<(String, String)>,
    /// Terraform's own files, until `terraform_source::judge` has made units of them (backlog 1039).
    pub sources: Vec<terraform_source::Source>,
    /// The hosting platforms' own files, read (backlog 0776).
    pub platforms: Vec<platforms::PlatformFile>,
    /// The deployment files read, by layer.
    pub read: Vec<(unit::Layer, String)>,
    pub unread: Vec<Unread>,
    /// The parts of files read that could not be read.
    pub in_part: Vec<InPart>,
    /// The settings read past, with no rule for them (backlog 0820).
    pub read_past: Vec<ReadPast>,
    /// The deployment files of a kind `cv` has no reader for (backlog 1036).
    pub no_reader: Vec<no_reader::NoReader>,
    /// systemd's services, and the drop-ins that change them (backlog 1053).
    pub services: Vec<systemd::Unit>,
    pub drop_ins: Vec<systemd::Unit>,
    /// What gives Traefik its settings (backlog 1051).
    pub traefik: Vec<traefik::Source>,
    /// What Kubernetes' own objects say of where a route leads (backlog 1067).
    pub cluster: traefik_kubernetes::Cluster,
    /// The charts and overlays that finish a manifest before it is deployed (backlog 0905).
    pub built: built::Built,
}

fn is_python_deps(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    (lower.starts_with("requirements") && lower.ends_with(".txt"))
        || lower == "pyproject.toml"
        || lower == "pipfile"
}

fn is_django_settings(relative: &str) -> bool {
    relative.ends_with(".py")
        && (relative == "settings.py"
            || relative.ends_with("/settings.py")
            || relative.starts_with("settings/")
            || relative.contains("/settings/"))
}

/// What a file's name alone says it is, of the files the rules need: only such a file is worth naming when it was not
/// read.
fn named_as(relative: &str) -> Option<&'static str> {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    [
        ("Dockerfile", may_be_dockerfile(name)),
        ("compose", compose::is_compose(name)),
        ("package.json", name.eq_ignore_ascii_case("package.json")),
        ("Next.js configuration", next_js::is_one(name)),
        ("Rails settings", rails::is_production(relative)),
        ("Laravel settings", laravel::is_settings(relative)),
        (
            "nginx",
            nginx::named_nginx(relative) || nginx::is_site(relative),
        ),
        ("Caddyfile", caddy::is_caddyfile(name)),
        ("platform", platforms::Kind::of(name).is_some()),
        ("Kustomize", built::is_kustomization(name)),
        ("Terraform", terraform_source::is_source(name)),
        ("systemd service", systemd::is_service(name)),
        ("systemd drop-in", systemd::is_drop_in(relative)),
        ("Terraform JSON", terraform_source::is_json(name)),
    ]
    .into_iter()
    .find_map(|(what, is)| is.then_some(what))
}

/// Whether a link leads to a file of the folder's own that is read there as what the link's name says it is: then
/// nothing was left unread.
fn read_under_its_own_name(listing: &Listing, link: &str) -> bool {
    if leads_to_a_site_here(listing, link) {
        return true;
    }
    let Ok(root) = sv_frameworks::paths::canonical(&listing.root) else {
        return false;
    };
    let Ok(to) = sv_frameworks::paths::canonical(listing.root.join(link)) else {
        return false;
    };
    let Ok(inside) = to.strip_prefix(&root) else {
        return false;
    };
    listing.app_files().any(|entry| {
        Path::new(&entry.relative) == inside
            && !listing.is_test_code(&entry.relative)
            && named_as(&entry.relative) == named_as(link)
    })
}

/// Whether a link in `sites-enabled/` leads to a site this folder holds beside it. Such a link is often written as the
/// server has it, `/etc/nginx/sites-available/shop`, which leads nowhere in a copy of those folders.
fn leads_to_a_site_here(listing: &Listing, link: &str) -> bool {
    let Ok(to) = std::fs::read_link(listing.root.join(link)) else {
        return false;
    };
    let mut to = to.iter().rev().filter_map(|part| part.to_str());
    let (Some(name), Some("sites-available")) = (to.next(), to.next()) else {
        return false;
    };
    let Some(before) = link
        .rsplit_once('/')
        .and_then(|(folder, _)| folder.strip_suffix("sites-enabled"))
    else {
        return false;
    };
    let site = format!("{before}sites-available/{name}");
    nginx::is_site(&site)
        && listing
            .app_files()
            .any(|entry| entry.relative == site && !listing.is_test_code(&site))
}

/// The deployment files `Folder::of` left out for being where test code is kept. Read by the same reader, since a
/// Kubernetes manifest and a Terraform plan are known by what they hold and not by their names, and nothing read here
/// is judged or credited: only the file's name and kind are kept.
fn left_out(listing: &Listing) -> Vec<LeftOut> {
    let mut aside = Folder::default();
    for entry in listing.app_files() {
        if listing.is_test_code(&entry.relative) {
            aside.take(entry);
        }
    }
    let one = |file: String, kind: &'static str| LeftOut {
        why: where_test_code_is(&file),
        file,
        kind,
        named_not_the_app: false,
    };
    let mut out: Vec<LeftOut> = aside
        .read
        .into_iter()
        .map(|(layer, file)| one(file, layer.name()))
        .collect();
    out.extend(aside.unread.into_iter().map(|u| {
        let kind = named_as(&u.file).unwrap_or("a deployment file, by its name or what it holds");
        one(u.file, kind)
    }));
    out.extend(aside.no_reader.into_iter().map(|n| one(n.file, n.kind)));
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

/// The first of these files, to point at where no one of them is meant.
pub(crate) fn first_file<T>(files: &[(String, T)]) -> String {
    files
        .first()
        .map(|(file, _)| file.clone())
        .unwrap_or_default()
}

/// Why `file` was taken for test code: the first folder on the way to it that is named like it, or its own name.
fn where_test_code_is(file: &str) -> String {
    let folder = file
        .match_indices('/')
        .filter_map(|(at, _)| file.get(..at))
        .find(|folder| sv_scan::files::is_test_path(&format!("{folder}/x")));
    match folder {
        Some(folder) => {
            format!("it is in a folder named like test code (`{folder}`), which cv leaves out")
        }
        None => "it is named like a test file, which cv leaves out".to_owned(),
    }
}

impl Folder {
    /// Reads every file of the folder the rules use. Test code is left out, as `sv` leaves it out, and a deployment file
    /// among it is named by `left_out`.
    pub fn read(root: &Path) -> Folder {
        Folder::of(&Listing::of(root))
    }

    fn of(listing: &Listing) -> Folder {
        let mut folder = Folder {
            built: built::Built::of(listing),
            ..Folder::default()
        };
        for entry in listing.app_files() {
            let mut inside = entry.relative.as_str();
            while let Some((dir, _)) = inside.rsplit_once('/') {
                if !folder.folders.insert(dir.to_owned()) {
                    break;
                }
                inside = dir;
            }
            if listing.is_test_code(&entry.relative) {
                continue;
            }
            folder.take(entry);
        }
        for list in std::mem::take(&mut folder.built.lists).into_keys() {
            folder.read.push((unit::Layer::KustomizePatch, list));
        }
        for (file, pieces) in std::mem::take(&mut folder.built.pieces) {
            folder.manifest(&file, unit::Layer::KustomizePatch, pieces);
        }
        folder.unread.append(&mut folder.built.unread);
        folder.in_part.append(&mut folder.built.in_part);
        folder.in_part.extend(folder.built.charts_read());
        // What the walk met and did not open is said too: without it a `Dockerfile` that is a link read as no
        // `Dockerfile` at all (backlog 0879).
        for (paths, why) in [
            (
                &listing.links,
                "it is a link to another place, and cv follows none",
            ),
            (
                &listing.special,
                "it is not a plain file (a named pipe, a socket, or a device)",
            ),
        ] {
            for path in paths {
                if named_as(path).is_some()
                    && !path.starts_with(".github/")
                    && !listing.is_test_code(path)
                    && !read_under_its_own_name(listing, path)
                    && !systemd::is_masked(&listing.root, path)
                {
                    folder.unread(path, why.to_owned());
                }
            }
        }
        for path in &listing.unopened {
            folder.unread(path, "it is a folder that could not be opened".to_owned());
        }
        folder.builds_from_a_containerfile(listing);
        // Last, since a file that was not read can change what another says.
        terraform_source::judge(&mut folder, listing);
        systemd::alone(&mut folder);
        traefik_started::read(&mut folder);
        traefik_kubernetes::settle(&mut folder);
        for past in &mut folder.read_past {
            let here = traefik::read_here(&folder.traefik, &past.file, &past.part);
            past.settings.retain(|s| !here.contains(&s.as_str()));
        }
        skipped::name(&mut folder);
        folder.read_past.retain(|past| !past.settings.is_empty());
        folder
    }

    /// A compose service's `build` that names no file, in a folder with no `Dockerfile` and a `Containerfile`, is built
    /// from that one, as Podman builds it (backlog 1041). Docker refuses such a build, so with Docker nothing is claimed
    /// of an image that exists. Beside a `Dockerfile`, which the two would choose differently, `Dockerfile` stays the
    /// service's, and the other is judged as a file of its own.
    fn builds_from_a_containerfile(&mut self, listing: &Listing) {
        let there = |path: &str| {
            listing.files.iter().any(|f| f.relative == path)
                || listing.links.iter().any(|link| link == path)
        };
        for build in self.units.iter_mut().filter_map(|u| u.build.as_mut()) {
            if build.named || there(&build.dockerfile) {
                continue;
            }
            let Some(folder) = build.dockerfile.strip_suffix("Dockerfile") else {
                continue;
            };
            let other = format!("{folder}Containerfile");
            if there(&other) {
                build.dockerfile = other;
            }
        }
    }

    fn take(&mut self, entry: &Entry) {
        let name = entry.file_name();
        let relative = entry.relative.as_str();
        let lower = name.to_ascii_lowercase();
        let yaml = lower.ends_with(".yml") || lower.ends_with(".yaml");
        let wanted = may_be_dockerfile(name)
            || yaml
            || lower.ends_with(".json")
            || is_python_deps(name)
            || name.ends_with(".py")
            || rails::is_one(relative)
            || laravel::is_settings(relative)
            || next_js::is_one(name)
            || nginx::is_nginx(relative)
            || nginx::is_site(relative)
            || caddy::is_caddyfile(name)
            || platforms::Kind::of(name).is_some()
            || cloudformation::may_be_template(name)
            || lower.ends_with(".toml")
            || no_reader::kind(relative).is_some()
            || lower.ends_with(".dockerignore")
            || systemd::is_service(name)
            || systemd::is_drop_in(relative)
            || terraform_source::is_source(name);
        if built::is_kustomization(name) {
            // Read by `built`, before any manifest it changes.
            if self.built.kustomizations.iter().any(|k| k == relative) {
                self.read
                    .push((unit::Layer::Kustomization, relative.to_owned()));
            }
            return;
        }
        if !wanted || relative.starts_with(".github/") || self.built.is_list(relative) {
            return;
        }
        // What `terraform init` downloads. Each module it is for is named among what was read past.
        if relative.split('/').any(|part| part == ".terraform") {
            return;
        }
        if terraform_source::is_json(name) {
            let why = "it is Terraform's language written as JSON, which cv does not read";
            self.unread(relative, why.to_owned());
            return;
        }
        let text = match entry.read_text() {
            Ok(text) => text,
            Err(why) => {
                if name.ends_with(".py") {
                    self.python.take(relative, Err(()));
                }
                if named_as(relative).is_some() {
                    self.unread.push(Unread {
                        file: relative.to_owned(),
                        why: why.explain().to_owned(),
                    });
                } else if let Some(kind) = no_reader::kind(relative) {
                    self.no_reader(relative, kind);
                }
                return;
            }
        };
        let template = yaml.then(|| self.built.template(relative, &text)).flatten();
        let text = match template {
            None => text,
            Some(Ok(filled)) => filled,
            Some(Err(why)) => {
                if kubernetes::looks_like(&text) {
                    self.unread(relative, why);
                }
                return;
            }
        };
        if name.ends_with(".py") {
            self.python.take(relative, Ok(&text));
        }
        // First, since a drop-in kept in a folder named `nginx` has a name like one of nginx's own files.
        if systemd::is_service(name) || systemd::is_drop_in(relative) {
            systemd::read(self, relative, &text);
        } else if let Some(kind) = platforms::Kind::of(name) {
            match platforms::read(relative, kind, &text) {
                Ok(file) => {
                    self.read.push((unit::Layer::Platform, relative.to_owned()));
                    self.platforms.push(file);
                }
                Err(why) => self.unread(relative, why),
            }
        } else if terraform_source::is_source(name) {
            match hcl::parse(&text) {
                Ok(body) => {
                    self.read
                        .push((unit::Layer::TerraformSource, relative.to_owned()));
                    self.sources.push(terraform_source::Source {
                        file: relative.to_owned(),
                        body,
                    });
                }
                Err(why) => self.unread(relative, why),
            }
        } else if nginx::is_nginx(relative) {
            self.of_nginx(relative, &text);
        } else if caddy::is_caddyfile(name) {
            match caddy::parse(&text) {
                Ok(directives) => {
                    self.read
                        .push((unit::Layer::Caddyfile, relative.to_owned()));
                    self.caddyfiles.push((relative.to_owned(), directives));
                }
                Err(why) => self.unread(relative, why),
            }
        } else if dockerfiles::is_one(name, &text) {
            match dockerfile::parse(&text) {
                Ok(stages) => {
                    let (line, past) = dockerfile::read_past(&text);
                    if !past.is_empty() {
                        self.read_past.push(ReadPast {
                            file: relative.to_owned(),
                            part: "the Dockerfile".to_owned(),
                            line,
                            settings: past,
                        });
                    }
                    self.read
                        .push((unit::Layer::Dockerfile, relative.to_owned()));
                    self.dockerfiles.push(Dockerfile {
                        file: relative.to_owned(),
                        stages,
                    });
                }
                Err(why) => self.unread(relative, why),
            }
        } else if cloudformation::may_be_template(name)
            && !compose::is_compose(name)
            && cloudformation::looks_like(&text)
            && cloudformation::read(self, relative, &text)
        {
            // Read, or said not to be.
        } else if yaml && compose::is_compose(name) {
            self.traefik.extend(traefik::of_compose(relative, &text));
            match compose::read(relative, &text) {
                Ok((units, not_read)) => {
                    self.read_past
                        .extend(compose::read_past(&text).into_iter().map(
                            |(name, line, settings)| ReadPast {
                                file: relative.to_owned(),
                                part: format!("compose service `{name}`"),
                                line,
                                settings,
                            },
                        ));
                    self.in_part.extend(not_read.into_iter().map(|n| InPart {
                        file: relative.to_owned(),
                        part: format!("compose service `{}`", n.name),
                        line: n.line,
                        why: n.why,
                    }));
                    self.layer(unit::Layer::Compose, relative, Ok(units));
                }
                Err(why) => self.unread(relative, why),
            }
        } else if yaml && kubernetes::looks_like(&text) {
            let layer = self.built.layer(relative);
            match kubernetes::documents(&text) {
                Ok(documents) => {
                    self.read.push((layer, relative.to_owned()));
                    self.manifest(relative, layer, documents);
                }
                Err(why) if layer == unit::Layer::HelmTemplate => self.unread(
                    relative,
                    format!("it is a Helm template that is no YAML until Helm fills it in ({why})"),
                ),
                Err(why) => self.unread(relative, why),
            }
        } else if lower.ends_with(".dockerignore") {
            self.ignores.push((relative.to_owned(), text));
        } else if name == "composer.json" {
            self.composer_jsons.push((relative.to_owned(), text));
        } else if lower == "package.json" {
            self.package_jsons.push((relative.to_owned(), text));
        } else if lower.ends_with(".json") && terraform::looks_like(&text) {
            let units = terraform::read(relative, &text).map(|plan| {
                self.plans.push((relative.to_owned(), text.clone()));
                self.ecs_tasks.extend(plan.tasks);
                self.read_past.extend(plan.read_past);
                plan.units
            });
            self.layer(unit::Layer::TerraformPlan, relative, units);
        } else if is_python_deps(name) {
            self.python_deps.push((relative.to_owned(), text));
        } else if is_django_settings(relative) {
            self.django_settings.push((relative.to_owned(), text));
        } else if rails::is_one(relative) {
            self.rails.push(rails::RailsFile {
                file: relative.to_owned(),
                text,
            });
        } else if laravel::is_settings(relative) {
            self.app_phps.push((relative.to_owned(), text));
        } else if next_js::is_one(name) {
            self.next_configs.push((relative.to_owned(), text));
        } else if let Some(kind) = no_reader::kind(relative) {
            self.no_reader(relative, kind);
        } else if nginx::is_site(relative) {
            self.of_nginx(relative, &text);
        } else if traefik::is_one(relative, &text) {
            traefik::read(self, relative, &text);
        }
    }

    /// Reads a file that its place or its name says may be nginx's. A `.conf` file in `conf.d/`, and any file where Debian
    /// keeps its sites, may be another program's, and is passed over when nothing in it is nginx's.
    fn of_nginx(&mut self, relative: &str, text: &str) {
        match nginx::parse(text) {
            Ok(directives) if nginx::is_nginx(relative) || nginx::holds_settings(&directives) => {
                self.read.push((unit::Layer::Nginx, relative.to_owned()));
                self.nginx.push((relative.to_owned(), directives));
            }
            Err(why) if nginx::named_nginx(relative) || nginx::opens_a_server(text) => {
                self.unread(relative, why);
            }
            _ => {}
        }
    }

    /// Reads the objects of a manifest, or what a patch writes of some.
    fn manifest(&mut self, relative: &str, layer: unit::Layer, documents: Vec<sv_yaml::Value>) {
        let documents = match layer {
            unit::Layer::KustomizePatch => patches::as_read(documents),
            _ => documents,
        };
        let built = &self.built;
        self.read_past.extend(
            kubernetes::read_past(&documents)
                .into_iter()
                .chain(skipped::objects(&documents))
                .map(|(part, line, settings)| ReadPast {
                    file: relative.to_owned(),
                    part: built.restore(relative, &part),
                    line,
                    settings: settings
                        .iter()
                        .map(|s| built.restore(relative, s))
                        .collect(),
                }),
        );
        self.in_part.extend(
            kubernetes::kinds_filled_in(&documents).map(|(kind, line)| InPart {
                file: relative.to_owned(),
                part: format!("the object of kind `{}`", built.restore(relative, kind)),
                line,
                why: "Helm decides what kind of object it is".to_owned(),
            }),
        );
        self.pods.extend(pods::read(relative, &documents));
        self.traefik
            .extend(traefik::of_manifest(relative, layer, &documents));
        let mut units = kubernetes::units(relative, &documents);
        if built.other_images(relative) {
            for unit in &mut units {
                unit.image = unit.image.take().map(|i| unit::Image::parse(&i).repository);
            }
        }
        self.units.extend(units);
        traefik_kubernetes::read(self, relative, layer, &documents);
    }

    fn layer(&mut self, layer: unit::Layer, relative: &str, units: Result<Vec<Unit>, String>) {
        match units {
            Ok(units) => {
                self.read.push((layer, relative.to_owned()));
                self.units.extend(units);
            }
            Err(why) => self.unread(relative, why),
        }
    }

    fn no_reader(&mut self, relative: &str, kind: &'static str) {
        self.no_reader.push(no_reader::NoReader {
            file: relative.to_owned(),
            kind,
        });
    }

    fn unread(&mut self, relative: &str, why: String) {
        self.unread.push(Unread {
            file: relative.to_owned(),
            why,
        });
    }

    pub fn dockerfile(&self, relative: &str) -> Option<&Dockerfile> {
        self.dockerfiles.iter().find(|d| d.file == relative)
    }
}

/// Everything one `cv check` found.
#[must_use = "what the rules settled is worked out to be reported"]
#[derive(Debug, Serialize)]
pub struct Checked {
    pub assessed: Vec<outcome::Assessed>,
    #[serde(flatten)]
    pub evidence: outcome::Evidence,
    pub read: Vec<(unit::Layer, String)>,
    pub unread: Vec<Unread>,
    /// The parts of files read that could not be read (backlog 0750).
    pub in_part: Vec<InPart>,
    /// The settings read past, with no rule for them (backlog 0820).
    pub read_past: Vec<ReadPast>,
    /// The deployment files of a kind `cv` has no reader for (backlog 1036).
    pub no_reader: Vec<no_reader::NoReader>,
    /// The deployment files left out for being where test code is kept (backlog 1005).
    pub left_out: Vec<LeftOut>,
    /// Every rule that was run, whether or not it found anything to settle: what the requirement rows of the OSCAL
    /// export are made from (backlog 0735). Each rule's id and citations are in `report.json` already, through what it
    /// settled.
    #[serde(skip)]
    pub rules: Vec<&'static outcome::Rule>,
}

/// Reads the folder and runs every rule, with the given table of defaults.
pub fn check(root: &Path, table: &defaults::Table) -> Checked {
    check_declared(root, table, Declared::default())
}

/// The same, with what `stackvet.toml` says of the app, for the rules that join it to a deployment file.
pub fn check_declared(root: &Path, table: &defaults::Table, declared: Declared) -> Checked {
    let listing = Listing::of(root);
    let mut folder = Folder::of(&listing);
    folder.declared = declared;
    let mut assessed = Vec::new();
    let mut evidence = outcome::Evidence::default();
    let mut ran = Vec::new();
    for (rule, settled) in rules::run(&folder, table) {
        ran.push(rule);
        for one in settled {
            let one = folder.built.settle(one);
            let before = evidence.findings.len();
            evidence.add(rule, &one);
            folder.built.temper(&mut evidence, before);
            assessed.push(one);
        }
    }
    let judged = rules::starts_judged(&folder);
    for past in &mut folder.read_past {
        if judged.iter().any(|at| {
            at.file == past.file && (at.layer == unit::Layer::Dockerfile || at.line == past.line)
        }) {
            past.settings
                .retain(|s| !rules::STARTS.contains(&s.as_str()));
        }
    }
    folder.read_past.retain(|past| !past.settings.is_empty());
    Checked {
        assessed,
        evidence,
        read: folder.read,
        unread: folder.unread,
        in_part: folder.in_part,
        read_past: folder.read_past,
        no_reader: folder.no_reader,
        left_out: left_out(&listing),
        rules: ran,
    }
}

#[cfg(test)]
#[path = "cloudformation_tests.rs"]
mod cloudformation_tests;

#[cfg(test)]
#[path = "no_reader_tests.rs"]
mod no_reader_tests;

#[cfg(test)]
#[path = "systemd_tests.rs"]
mod systemd_tests;

#[cfg(test)]
#[path = "systemd_env_tests.rs"]
mod systemd_env_tests;

#[cfg(test)]
#[path = "traefik_kubernetes_tests.rs"]
mod traefik_kubernetes_tests;

#[cfg(test)]
#[path = "traefik_started_tests.rs"]
mod traefik_started_tests;

#[cfg(test)]
#[path = "nginx_sites_tests.rs"]
mod nginx_sites_tests;

#[cfg(test)]
#[path = "skipped_tests.rs"]
mod skipped_tests;

#[cfg(test)]
#[path = "traefik_tests.rs"]
mod traefik_tests;

#[cfg(test)]
#[path = "built_tests.rs"]
mod built_tests;

#[cfg(test)]
#[path = "helm_tests.rs"]
mod helm_tests;

#[cfg(test)]
#[path = "hcl_tests.rs"]
mod hcl_tests;

#[cfg(test)]
#[path = "terraform_source_tests.rs"]
mod terraform_source_tests;

#[cfg(test)]
#[path = "terraform_follow_tests.rs"]
mod terraform_follow_tests;

#[cfg(test)]
#[path = "ecs_tests.rs"]
mod ecs_tests;

#[cfg(test)]
#[path = "parsers_tests.rs"]
mod parsers_tests;

#[cfg(test)]
#[path = "rules_tests.rs"]
mod rules_tests;

#[cfg(test)]
#[path = "compose_anchor_tests.rs"]
mod compose_anchor_tests;

#[cfg(test)]
#[path = "joins_tests.rs"]
mod joins_tests;

#[cfg(test)]
#[path = "passed_on_nginx_tests.rs"]
mod passed_on_nginx_tests;

#[cfg(test)]
#[path = "passed_on_caddy_tests.rs"]
mod passed_on_caddy_tests;

#[cfg(test)]
#[path = "passed_on_traefik_tests.rs"]
mod passed_on_traefik_tests;

#[cfg(test)]
mod patches_tests;

#[cfg(test)]
#[path = "traefik_trust_tests.rs"]
mod traefik_trust_tests;

#[cfg(test)]
#[path = "identity_header_tests.rs"]
mod identity_header_tests;

#[cfg(test)]
#[path = "proxies_parsers_tests.rs"]
mod proxies_parsers_tests;

#[cfg(test)]
#[path = "proxies_tests.rs"]
mod proxies_tests;

#[cfg(test)]
#[path = "platforms_tests.rs"]
mod platforms_tests;

#[cfg(test)]
#[path = "kubernetes_privileged_tests.rs"]
mod kubernetes_privileged_tests;

#[cfg(test)]
#[path = "node_env_tests.rs"]
mod node_env_tests;

#[cfg(test)]
#[path = "spellings_tests.rs"]
mod spellings_tests;

#[cfg(test)]
#[path = "sample_tests.rs"]
mod sample_tests;

#[cfg(test)]
#[path = "flask_tests.rs"]
mod flask_tests;

#[cfg(test)]
#[path = "rails_tests.rs"]
mod rails_tests;

#[cfg(test)]
#[path = "compose_privileged_tests.rs"]
mod compose_privileged_tests;

#[cfg(test)]
#[path = "compose_docker_socket_tests.rs"]
mod compose_docker_socket_tests;

#[cfg(test)]
#[path = "compose_unconfined_tests.rs"]
mod compose_unconfined_tests;

#[cfg(test)]
#[path = "compose_host_devices_tests.rs"]
mod compose_host_devices_tests;

#[cfg(test)]
#[path = "compose_host_folder_tests.rs"]
mod compose_host_folder_tests;

#[cfg(test)]
#[path = "compose_keys_tests.rs"]
mod compose_keys_tests;

#[cfg(test)]
#[path = "compose_home_and_agent_tests.rs"]
mod compose_home_and_agent_tests;
