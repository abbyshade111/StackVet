//! The outside tools `cv` runs over the deployment files it read: hadolint, Checkov, Trivy, and kube-linter (backlog
//! 0693 and 0734; ADR-157, part 3). They are described in `data/cv-adapters.json` and run by `sv`'s own runner (`sv_check::adapters`, ADR-018),
//! so a tool is found, timed, judged by its exit code, read as SARIF, and redacted exactly as `sv`'s are. A tool that is
//! not installed, or did not finish, is said so, and is never a clean pass. A tool's finding that one of `cv`'s own
//! rules also made is one finding, `cv`'s, naming the tool's rule (`also_reported_by`; the owner's choice, 21 November
//! 2026).

use crate::read_lists;
use cv_rules::unit::Layer;
use serde::Serialize;
use std::path::Path;
use sv_check::adapters::{Adapter, Adapters, NotRunCause, Outcome, PrivateFolder, run_one_handed};
use sv_check::secrets::SecretRules;
use sv_core::Finding;

/// The tools' rules that report what `cv`'s own rule does, by `cv`'s rule: each read against what it detects
/// (hadolint 2.15.1, Checkov 3.4.6, Trivy 0.74.0, 21 November 2026; kube-linter 0.8.3, whose run-as-non-root asks
/// `runAsNonRoot` as Trivy's KSV-0012 does, 10 December 2026). One of these on the same file as `cv`'s finding is folded
/// into it.
pub const AGREES: &[(&str, &[&str])] = &[
    (
        cv_rules::rules::CONTAINER_ROOT.id,
        &[
            "hadolint.DL3002",
            "checkov.CKV_DOCKER_8",
            "checkov.CKV_K8S_23",
            "trivy.DS-0002",
            "trivy.KSV-0012",
            "kube-linter.run-as-non-root",
        ],
    ),
    // The rest are backlog 0904's: `cv` reads each of these settings itself, by the same words the maps and the groups below
    // gave them on 9 and 10 December 2026.
    (
        cv_rules::rules::KUBERNETES_PRIVILEGED.id,
        &[
            "checkov.CKV_K8S_16",
            "trivy.KSV-0017",
            "kube-linter.privileged-container",
            "checkov.CKV_K8S_19",
            "trivy.KSV-0009",
            "kube-linter.host-network",
            "kube-linter.host-pid",
            "kube-linter.host-ipc",
        ],
    ),
    (
        cv_rules::rules::KUBERNETES_ESCALATION.id,
        &[
            "checkov.CKV_K8S_20",
            "trivy.KSV-0001",
            "kube-linter.privilege-escalation-container",
        ],
    ),
    (
        cv_rules::rules::KUBERNETES_SYSCTLS.id,
        &["kube-linter.unsafe-sysctls"],
    ),
    // "Ensure that the seccomp profile is set to docker/default or runtime/default" / "Runtime/Default Seccomp profile not
    // set" (9 December 2026): each is of a profile left out and of one turned off, which are two rules here.
    (
        cv_rules::rules::KUBERNETES_NO_SECCOMP.id,
        &["checkov.CKV_K8S_31", "trivy.KSV-0030"],
    ),
    (
        cv_rules::rules::KUBERNETES_UNCONFINED.id,
        &["checkov.CKV_K8S_31", "trivy.KSV-0030"],
    ),
    // A container that keeps NET_RAW has not dropped them all.
    (
        cv_rules::rules::KUBERNETES_CAPABILITIES_KEPT.id,
        &["kube-linter.drop-net-raw-capability"],
    ),
    // A folder of the host is one of two rules here, by what it gives.
    (
        cv_rules::rules::KUBERNETES_HOST_PATH.id,
        &["kube-linter.sensitive-host-mounts"],
    ),
    (
        cv_rules::rules::KUBERNETES_NODE_FOLDER.id,
        &["kube-linter.sensitive-host-mounts"],
    ),
];

/// Text in a manifest that tells a tool to skip its checks on an object with nothing in its report, and that the tool
/// has no flag to disregard, by tool (backlog 0734). kube-linter 0.8.3, 10 December 2026: `ignore-check.kube-linter.io/`
/// followed by a check's name hid that check, and `kube-linter.io/ignore-all` hid every one, on the object whose own
/// metadata carried it. A tool handed a file holding one ran only in part, and says which.
pub const SKIPPED_BY_ANNOTATION: &[(&str, &[&str])] = &[(
    "kube-linter",
    &["ignore-check.kube-linter.io/", "kube-linter.io/ignore-all"],
)];

/// The first words of a comment that tells Trivy to leave a finding out, with nothing in its report and no flag to
/// disregard it (backlog 1034). Trivy 0.74.0, 29 December 2026: it takes a comment one word at a time, and reads a
/// word as `name:value` pieces in any order, so `trivy:ignore:DS-0001`, `trivy:exp:2030-01-01:ignore:DS-0001`, and
/// tfsec's older `tfsec:ignore:*` each hid what it named. It obeyed them in a Dockerfile, and disregarded them in a
/// Kubernetes manifest and in a Terraform plan.
const TRIVY_IGNORES: &[&str] = &["trivy:", "tfsec:"];

/// The first line of a file that can tell Trivy to leave a finding out, with the comment's name for it.
/// An image named `aquasec/trivy:0.74.0` is no such line: the word has to say `ignore` after a colon too.
fn trivy_ignore(text: &str) -> Option<(usize, &'static str)> {
    text.lines().zip(1..).find_map(|(line, number)| {
        // Split at spaces alone, as Trivy does: a tab inside a word leaves it one word.
        let name = line.split(' ').find_map(|word| {
            TRIVY_IGNORES.iter().find(|name| {
                word.find(**name)
                    .is_some_and(|at| word[at + name.len() - 1..].contains(":ignore:"))
            })
        })?;
        Some((number, *name))
    })
}

/// What in one file can tell a tool to leave findings out unsaid, in words, if anything does.
fn note_in(tool: &str, text: &str) -> Option<String> {
    if tool == "trivy" {
        return trivy_ignore(text)
            .map(|(line, name)| format!("line {line}, a `{name}ignore` comment"));
    }
    let (_, marks) = SKIPPED_BY_ANNOTATION.iter().find(|(id, _)| *id == tool)?;
    marks
        .iter()
        .find(|mark| text.contains(**mark))
        .map(|mark| format!("{}...", mark.trim_end_matches('/')))
}

/// What the report says when the files handed to a tool hold a note that can tell it to leave findings out unsaid:
/// which files, each with the first such note in it. A file that cannot be read now is named too: what it holds is
/// not known, so it is not vouched for. Looked for anywhere in the file, not only where the tool obeys it (a pod
/// template, a manifest for Trivy), so a mention elsewhere is named as well: the run is then called partial when it
/// may have been whole, never the other way. The app's own words are never repeated.
pub fn left_out_by_a_note(adapter: &Adapter, folder: &Path, files: &[String]) -> Option<String> {
    let how = match adapter.id.as_str() {
        "kube-linter" => {
            "the app's own annotations can tell kube-linter to skip its checks on an object"
        }
        "trivy" => "a comment in a file can tell Trivy to leave out what it finds there",
        _ => return None,
    };
    let carrying: Vec<String> = files
        .iter()
        .filter_map(
            |file| match sv_frameworks::plain::read_to_string(folder.join(file)) {
                Ok(text) => note_in(&adapter.id, &text).map(|note| format!("{file} ({note})")),
                Err(e) => Some(format!("{file} (cv could not read it again: {e})")),
            },
        )
        .collect();
    (!carrying.is_empty()).then(|| {
        format!(
            "{how}, with nothing in its report, and these files carry one: {}",
            carrying.join(", ")
        )
    })
}

/// What the report says when Trivy was handed a manifest holding a list of objects (backlog 1035). Trivy 0.74.0 looks at
/// nothing in a list, and logs nothing, 29 December 2026: over a pod and a list of one pod in the same file it named the
/// file as read, and found what was wrong with the first pod alone. Checkov 3.4.6 and kube-linter 0.8.3 looked in it.
pub fn lists_not_looked_in(
    adapter: &Adapter,
    folder: &Path,
    manifests: &[String],
) -> Option<String> {
    if adapter.id != "trivy" {
        return None;
    }
    // One that cannot be read again is named by `left_out_by_a_note` already.
    let holding: Vec<&str> = manifests
        .iter()
        .filter(|file| {
            sv_frameworks::plain::read_to_string(folder.join(file))
                .is_ok_and(|text| cv_rules::kubernetes::holds_a_list(&text))
        })
        .map(String::as_str)
        .collect();
    (!holding.is_empty()).then(|| {
        format!(
            "Trivy looks at nothing inside a list of Kubernetes objects (`kind: List`, as `kubectl get -o yaml` writes), \
             and these files hold one: {}",
            holding.join(", ")
        )
    })
}

/// Whether Checkov takes a file for a Dockerfile by its name.
pub(crate) fn known_to_checkov(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    ["Dockerfile", "dockerfile"].iter().any(|word| {
        name.match_indices(word).any(|(at, _)| {
            let (before, after) = (&name[..at], &name[at + word.len()..]);
            // A dot counts only with something on its far side: Checkov passes over `.dockerfile` too.
            (before.is_empty() || (before.len() > 1 && before.ends_with('.')))
                && (after.is_empty() || (after.len() > 1 && after.starts_with('.')))
        })
    })
}

/// What the report says when Checkov was handed a Dockerfile whose name it does not know (backlog 1041). Checkov 3.4.6
/// takes a file for one when a part of its name between dots is `Dockerfile` or `dockerfile`, and passes over any other
/// with exit 0 and no word: a `Containerfile` and a `Dockerfile-dev` among them, tried on 29 December 2026. hadolint reads
/// whatever it is handed, and Trivy names what it read, so neither needs this. Asked only of the Dockerfiles Checkov's own
/// list of what it read does not name (backlog 1040), so a later Checkov that knows such a name is not said to pass over it.
pub fn names_not_known(adapter: &Adapter, dockerfiles: &[String]) -> Option<String> {
    if adapter.id != "checkov" {
        return None;
    }
    let unknown: Vec<&str> = dockerfiles
        .iter()
        .map(String::as_str)
        .filter(|file| !known_to_checkov(file))
        .collect();
    (!unknown.is_empty()).then(|| {
        format!(
            "Checkov knows a Dockerfile only by a name like `Dockerfile`, `Dockerfile.prod`, or `web.Dockerfile`, and \
             passes over any other without a word, so it did not look at these: {}",
            unknown.join(", ")
        )
    })
}

/// How far one tool's run went. What reads a run asks this, never the words of a sentence: until 23 December 2026 a
/// tool with nothing to read was told from one that could not run by a phrase in what it said, so rewording the
/// sentence would have changed what the report concluded.
#[must_use = "how an outside tool's run ended is said in the report"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// It ran over everything it was given.
    Ran,
    /// It ran, and was kept from looking at part of what it was given.
    InPart,
    /// It did not run.
    NotRun,
    /// It was not run because the folder has none of the files it reads.
    NothingToRead,
}

impl Status {
    /// As `report.json` and the terminal say it: "ran", "ran in part", or "not run".
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Ran => "ran",
            Status::InPart => "ran in part",
            Status::NotRun | Status::NothingToRead => "not run",
        }
    }

    /// Whether the tool ran at all.
    pub fn ran(self) -> bool {
        matches!(self, Status::Ran | Status::InPart)
    }
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for Status {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// One tool's part in a run, as `report.json` and the terminal say it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ToolLine {
    pub id: String,
    pub name: String,
    /// "ran", "ran in part", or "not run".
    pub status: Status,
    /// The first line the tool gave for its version, redacted as `sv` redacts what a tool says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Why it did not run, or what it was kept from looking at.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<String>,
    /// The files it was handed by name, relative to the folder; empty when it was given the folder.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub handed: Vec<String>,
    /// How many findings it made, and how many of those `cv`'s own rules had made too.
    pub findings: usize,
    pub agreed: usize,
    /// The version its offline flags were measured at, and whether the one that ran is it (backlog 0746): a newer
    /// version may connect some other way, and the report says so rather than vouching for flags never measured on it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measured: Option<Measured>,
}

/// The version a tool's flags were measured at, against the one that ran.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Measured {
    pub at: String,
    /// `Some(true)` when the version that ran is the one measured, `Some(false)` when it is another, `None` when the
    /// tool's own version line named none `cv` could read.
    pub same: Option<bool>,
    /// In words, for the terminal and for a person reading `report.json`.
    pub said: String,
}

/// The first `digits.digits.digits` in a tool's version line, which is how each of `cv`'s tools names its version.
pub fn version_in(line: &str) -> Option<&str> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            let start = i;
            let mut dots = 0;
            while i < bytes.len()
                && (bytes[i].is_ascii_digit()
                    || (bytes[i] == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit()))
            {
                if bytes[i] == b'.' {
                    dots += 1;
                }
                i += 1;
            }
            if dots >= 2 {
                return Some(&line[start..i]);
            }
        }
        i += 1;
    }
    None
}

/// What the report says of a tool's measured version, given the version line it answered with.
pub fn measured(adapter: &Adapter, version: Option<&str>) -> Option<Measured> {
    let at = adapter.measured_version.clone()?;
    let ran = version.and_then(version_in);
    let (same, said) = match ran {
        Some(v) if v == at => (
            Some(true),
            format!("its offline flags were measured at {at}, the version that ran"),
        ),
        Some(v) => (
            Some(false),
            format!(
                "its offline flags were measured at {at}; this is {v}, not measured, so whether it connects anywhere was not checked"
            ),
        ),
        None => (
            None,
            format!(
                "its offline flags were measured at {at}; its version line named none cv could read"
            ),
        ),
    };
    Some(Measured { at, same, said })
}

/// What the tools found, and how each run went.
#[derive(Debug, Default, Serialize)]
pub struct Tools {
    pub tools: Vec<ToolLine>,
    /// The findings no rule of `cv`'s made.
    pub findings: Vec<Finding>,
}

/// The tools as `data/cv-adapters.json` describes them.
pub fn load() -> anyhow::Result<Adapters> {
    Adapters::load(&sv_frameworks::data::file("cv-adapters.json"))
}

/// The files a tool is handed: the deployment files `cv` read, of the kinds the tool reads (its `language`, in
/// `cv`'s names for the layers). A file `cv` could not read is never handed, so a tool cannot quietly pass over it.
pub fn handed(adapter: &Adapter, read: &[(Layer, String)]) -> Vec<String> {
    let kinds: Vec<&str> = adapter.language.split(',').map(str::trim).collect();
    let mut files: Vec<String> = read
        .iter()
        .filter(|(layer, _)| kinds.contains(&layer_kind(*layer)))
        .map(|(_, file)| file.clone())
        .collect();
    files.sort();
    files.dedup();
    files
}

fn layer_kind(layer: Layer) -> &'static str {
    match layer {
        Layer::Dockerfile => "dockerfile",
        Layer::Compose => "compose",
        Layer::Kubernetes => "kubernetes",
        // No tool is handed any of the three (backlog 0905): each is a piece of what is deployed, and not the whole.
        Layer::HelmTemplate => "helm_template",
        Layer::KustomizePatch => "kustomize_patch",
        Layer::Kustomization => "kustomization",
        Layer::TerraformPlan => "terraform_plan",
        // No tool is handed one yet, and each that could be says so (`source_not_given`).
        Layer::TerraformSource => "terraform_source",
        // The same (`source_not_given`; backlog 1036).
        Layer::CloudFormation => "cloudformation",
        Layer::DjangoSettings => "django_settings",
        // No tool `cv` runs reads any of the four (backlog 0899).
        Layer::Flask => "flask",
        Layer::Rails => "rails",
        Layer::Laravel => "laravel",
        Layer::NextJs => "next_js",
        // No tool `cv` runs reads either (backlog 0737).
        Layer::Nginx => "nginx",
        Layer::Caddyfile => "caddyfile",
        Layer::Platform => "platform",
        Layer::Systemd => "systemd",
        Layer::Traefik => "traefik",
        Layer::PackageJson => "package_json",
        // Never a file `cv check` reads, so no tool is handed one.
        Layer::CloudflareZone => "cloudflare_zone",
        // Read by `cv` itself for one answer, and never handed to a tool.
        Layer::Manifest => "manifest",
    }
}

/// What is said of a tool that reads Terraform and was not given the folder's `.tf` files (backlog 1039): each is a piece
/// of a module, and how a tool takes a module's files handed to it one by one has not been measured (backlog 1043). Nor
/// its CloudFormation templates (backlog 1036), which the same tools read, and how they do has not been measured either.
fn source_not_given(adapter: &Adapter, read: &[(Layer, String)]) -> Option<String> {
    let reads = adapter
        .language
        .split(',')
        .any(|kind| kind.trim() == layer_kind(Layer::TerraformPlan));
    if !reads {
        return None;
    }
    let files = read
        .iter()
        .filter(|(layer, file)| {
            // A file one of them names (`file("web.json")`) is read as part of it.
            *layer == Layer::TerraformSource && cv_rules::terraform_source::is_source(file)
        })
        .count();
    let templates = read
        .iter()
        .filter(|(layer, _)| *layer == Layer::CloudFormation)
        .count();
    let kinds: Vec<String> = [
        ("Terraform's own files", files),
        ("CloudFormation templates", templates),
    ]
    .into_iter()
    .filter(|(_, here)| *here > 0)
    .map(|(what, here)| {
        format!(
            "cv does not give {} {what}, so it did not look at the {here} here",
            adapter.name
        )
    })
    .collect();
    (!kinds.is_empty()).then(|| kinds.join(". "))
}

/// Runs every tool over the folder, folding into `own` each tool finding one of `cv`'s rules made too.
pub fn run(
    adapters: &Adapters,
    folder: &Path,
    read: &[(Layer, String)],
    own: &mut [Finding],
    rules: &SecretRules,
) -> Tools {
    let mut out = Tools::default();
    let listing = sv_scan::files::Listing::of(folder);
    let private = match PrivateFolder::new_in(&std::env::temp_dir()) {
        Ok(private) => private,
        Err(e) => {
            for adapter in adapters.all() {
                out.tools.push(not_run(
                    adapter,
                    format!("cv could not make a private folder for its report ({e})"),
                ));
            }
            return out;
        }
    };
    for adapter in adapters.all() {
        let files = handed(adapter, read);
        let source = source_not_given(adapter, read);
        let with_source = |why: String| match &source {
            Some(source) => format!("{why}. {source}"),
            None => why,
        };
        let gives_folder = !adapter.run.args.iter().any(|a| a == "{files}");
        if gives_folder && files.is_empty() {
            // Given the folder, a tool would read files `cv` did not, and finding nothing there would vouch for none.
            out.tools.push(ToolLine {
                status: Status::NothingToRead,
                ..not_run(
                    adapter,
                    with_source(format!(
                        "this folder has none of the files cv gives {}",
                        adapter.name
                    )),
                )
            });
            continue;
        }
        let report = private.path().join(format!("{}.sarif", adapter.id));
        let (outcome, record) = run_one_handed(adapter, &listing, &files, &report, rules);
        let version = record.version.clone().filter(|v| !v.is_empty());
        match outcome {
            Outcome::NotRun { why, cause } => {
                let mut line = not_run(adapter, with_source(why));
                if cause != NotRunCause::NotInstalled {
                    line.version = version;
                }
                out.tools.push(line);
            }
            Outcome::Ran {
                mut findings,
                mut looked_away,
                handed,
                ..
            } => {
                looked_away.extend(left_out_by_a_note(adapter, folder, &files));
                let manifests: Vec<String> = read
                    .iter()
                    .filter(|(layer, _)| *layer == Layer::Kubernetes)
                    .map(|(_, file)| file.clone())
                    .collect();
                looked_away.extend(lists_not_looked_in(adapter, folder, &manifests));
                let dockerfiles: Vec<String> = read
                    .iter()
                    .filter(|(layer, _)| *layer == Layer::Dockerfile)
                    .map(|(_, file)| file.clone())
                    .collect();
                let given = |files: &[String]| -> Vec<String> {
                    let files = files.iter().filter(|file| handed.contains(file));
                    files.cloned().collect()
                };
                looked_away.extend(read_lists::passed_over(
                    adapter,
                    folder,
                    &read_lists::Handed {
                        manifests: &given(&manifests),
                        dockerfiles: &given(&dockerfiles),
                    },
                    record.read_list.as_deref(),
                ));
                let plans: Vec<String> = read
                    .iter()
                    .filter(|(layer, _)| *layer == Layer::TerraformPlan)
                    .map(|(_, file)| file.clone())
                    .collect();
                looked_away.extend(place_plan_findings(adapter, &mut findings, &plans));
                let made = findings.len();
                let mut agreed = 0;
                for mut finding in findings {
                    tidy(adapter, &mut finding);
                    if fold_into(own, &finding) {
                        agreed += 1;
                    } else {
                        out.findings.push(finding);
                    }
                }
                let measured = measured(adapter, version.as_deref());
                // Of what it was given, which no `.tf` file is among.
                let status = if looked_away.is_empty() {
                    Status::Ran
                } else {
                    Status::InPart
                };
                out.tools.push(ToolLine {
                    id: adapter.id.clone(),
                    name: adapter.name.clone(),
                    status,
                    measured,
                    version,
                    said: looked_away.into_iter().chain(source).collect(),
                    handed,
                    findings: made,
                    agreed,
                });
            }
        }
    }
    // Two tools that say the same thing, where `cv` has no rule of its own, are one finding (backlog 0757).
    fold_shared(&mut out.findings);
    out
}

/// Places on the Terraform plan a finding Trivy made in one, and says when it cannot (backlog 0736; the owner's choice,
/// 10 December 2026). Trivy 0.74.0 reads a plan as a `main.tf` it makes from the plan, and names that file, which is
/// not in the folder, with its own line numbers; given two plans, it named both plans' findings `main.tf`, with the same
/// lines, and a resource both held came back once. A finding of `Type: terraformplan` is put on the plan when `cv` read
/// one, and on the first of them, naming every one, when it read several, keeping what Trivy said of where. Returns
/// what the run line says when it could not tell plans apart. Any other tool's findings are left as they are.
pub fn place_plan_findings(
    adapter: &Adapter,
    findings: &mut [Finding],
    plans: &[String],
) -> Option<String> {
    if adapter.id != "trivy" {
        return None;
    }
    let mut placed = false;
    for finding in findings.iter_mut().filter(|f| {
        f.description
            .lines()
            .any(|l| l.trim().starts_with("Type: terraformplan"))
    }) {
        placed = true;
        let named = format!(
            "`{}`, line {}",
            finding.location.file, finding.location.line
        );
        let where_ = match plans {
            [] => format!(
                "Trivy found this in a Terraform plan, and named it as {named}, a file it makes from the plan; cv read \
                 no plan to put it on."
            ),
            [one] => format!(
                "Trivy found this in the Terraform plan `{one}`, and named it as {named}, a file it makes from the plan."
            ),
            several => format!(
                "Trivy found this in one of the Terraform plans {}, and named it as {named}, a file it makes from them: \
                 which plan is not known, and if more than one holds it, it is reported once.",
                several
                    .iter()
                    .map(|p| format!("`{p}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        finding.description = format!("{where_}\n\n{}", finding.description);
        if let Some(first) = plans.first() {
            finding.location.file = first.clone();
            finding.location.line = 1;
        }
    }
    (placed && plans.len() > 1).then(|| {
        format!(
            "Trivy names every Terraform plan's findings as one file it makes, `main.tf`, so with {} plans which one a \
             finding is in is not known, and a resource two plans hold is reported once: {}",
            plans.len(),
            plans.join(", ")
        )
    })
}

/// A tool's finding in `cv`'s terms. A file handed by name comes back as `./Dockerfile` from hadolint, and `cv` names it
/// `Dockerfile`, so the two would never meet. hadolint's report describes none of its rules, so `sv`'s runner titles its
/// findings "hadolint reported DL3007"; the map's words, or else the tool's own message, say what was found instead.
pub fn tidy(adapter: &Adapter, finding: &mut Finding) {
    if let Some(file) = finding.location.file.strip_prefix("./") {
        finding.location.file = file.to_owned();
    }
    let id = finding
        .rule_id
        .strip_prefix(&format!("{}.", adapter.id))
        .unwrap_or(&finding.rule_id)
        .to_owned();
    if TITLED_BY_THE_MAP.contains(&adapter.id.as_str())
        && let Some(rule) = adapter.rules.get(&id)
    {
        finding.title = capitalized(&rule.what);
    } else if finding.title == format!("{} reported {id}", adapter.name) {
        let said = finding.description.lines().next().unwrap_or("").trim();
        if let Some(rule) = adapter.rules.get(&id) {
            finding.title = capitalized(&rule.what);
        } else if !said.is_empty() {
            finding.title = said.to_owned();
        }
    }
}

/// Tools whose findings take the map's words as their title wherever the map has the rule: kube-linter 0.8.3 describes
/// each check as "Indicates when containers ...", which says what the check is for, not what was found (backlog 0734).
pub const TITLED_BY_THE_MAP: &[&str] = &["kube-linter"];

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn not_run(adapter: &Adapter, why: String) -> ToolLine {
    ToolLine {
        id: adapter.id.clone(),
        name: adapter.name.clone(),
        status: Status::NotRun,
        version: None,
        said: vec![why],
        handed: Vec::new(),
        findings: 0,
        agreed: 0,
        measured: None,
    }
}

/// Folds a tool's finding into `cv`'s own finding of the same weakness in the same file, naming the tool's rule.
/// Whether it did.
/// Rules that two or three of the tools share where `cv` has no rule of its own (backlog 0757; ADR-157, Later, 9 December
/// 2026): each group says one thing, as each tool's own words for its rule said it in a run of hadolint 2.15.1, Checkov
/// 3.4.6, and Trivy 0.74.0 on 9 December 2026. A pair whose words differ in what they ask (an image tag "not latest or
/// blank" against ":latest" used; a "high UID" with no number) is left out, and stays two findings.
pub const SHARED: &[&[&str]] = &[
    // "Ensure that HEALTHCHECK instructions have been added" / "No HEALTHCHECK defined"
    &["checkov.CKV_DOCKER_2", "trivy.DS-0026"],
    // "Use COPY instead of ADD" / "Ensure that COPY is used instead of ADD" / "ADD instead of COPY"
    &["hadolint.DL3020", "checkov.CKV_DOCKER_4", "trivy.DS-0005"],
    // "Avoid additional packages by specifying `--no-install-recommends`" / "'apt-get' missing '--no-install-recommends'"
    &["hadolint.DL3015", "trivy.DS-0029"],
    // "CPU requests should be set" / "CPU requests not specified"
    &["checkov.CKV_K8S_10", "trivy.KSV-0015"],
    // "CPU limits should be set" / "CPU not limited"
    &["checkov.CKV_K8S_11", "trivy.KSV-0011"],
    // "Memory requests should be set" / "Memory requests not specified"
    &["checkov.CKV_K8S_12", "trivy.KSV-0016"],
    // "Memory limits should be set" / "Memory not limited"
    &["checkov.CKV_K8S_13", "trivy.KSV-0018"],
    // "Image Tag should be fixed - not latest or blank" / kube-linter 0.8.3's latest-tag, whose block list is a tag of
    // `latest`, no tag, or none after the last slash (10 December 2026, as is the read-only one below). Trivy's KSV-0013, ":latest" used, asks less.
    &["checkov.CKV_K8S_14", "kube-linter.latest-tag"],
    // "The default namespace should not be used" / "Workloads in the default namespace"
    &["checkov.CKV_K8S_21", "trivy.KSV-0110"],
    // "Use read-only filesystem for containers where possible" / "Root file system is not read-only" / "Indicates when
    // containers are running without a read-only root filesystem"
    &[
        "checkov.CKV_K8S_22",
        "trivy.KSV-0014",
        "kube-linter.no-read-only-root-fs",
    ],
];

/// Folds the tools' findings of one shared rule in one file into the first tool's, naming the others in
/// `also_reported_by`, as `sv` does for its own tools. Only where each tool made exactly one such finding in the file: a
/// Kubernetes file can hold several workloads, and Checkov names a resource's first line where Trivy names a
/// container's, so two of one rule could be two workloads, and are left as they are. Returns how many were folded.
pub fn fold_shared(findings: &mut Vec<Finding>) -> usize {
    let mut folded = 0;
    for group in SHARED {
        let mut files: Vec<String> = findings
            .iter()
            .filter(|f| group.contains(&f.rule_id.as_str()))
            .map(|f| f.location.file.clone())
            .collect();
        files.sort();
        files.dedup();
        for file in files {
            let at: Vec<usize> = (0..findings.len())
                .filter(|&i| {
                    findings[i].location.file == file
                        && group.contains(&findings[i].rule_id.as_str())
                })
                .collect();
            let mut rules: Vec<&str> = at.iter().map(|&i| findings[i].rule_id.as_str()).collect();
            let how_many = rules.len();
            rules.sort_unstable();
            rules.dedup();
            if at.len() < 2 || rules.len() != how_many {
                continue;
            }
            let others: Vec<String> = at[1..]
                .iter()
                .map(|&i| findings[i].rule_id.clone())
                .collect();
            for rule in others {
                if !findings[at[0]].also_reported_by.contains(&rule) {
                    findings[at[0]].also_reported_by.push(rule);
                }
            }
            for &i in at[1..].iter().rev() {
                // Dropped on purpose: it was folded into the first, which names its rule just above.
                let _ = findings.remove(i);
                folded += 1;
            }
        }
    }
    folded
}

pub fn fold_into(own: &mut [Finding], tool: &Finding) -> bool {
    // A tool's rule can be about what two of `cv`'s are: the first of the two that was found in the file has it.
    let Some(mine) = AGREES
        .iter()
        .filter(|(_, theirs)| theirs.contains(&tool.rule_id.as_str()))
        .find_map(|(cv_rule, _)| {
            own.iter()
                .position(|f| f.rule_id == *cv_rule && f.location.file == tool.location.file)
        })
        .map(|at| &mut own[at])
    else {
        return false;
    };
    if !mine.also_reported_by.contains(&tool.rule_id) {
        mine.also_reported_by.push(tool.rule_id.clone());
    }
    true
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tools_tests;

#[cfg(test)]
#[path = "tools_measured_tests.rs"]
mod measured_tests;

#[cfg(test)]
#[path = "tools_shared_tests.rs"]
mod tools_shared_tests;

#[cfg(test)]
#[path = "tools_plans_tests.rs"]
mod tools_plans_tests;

#[cfg(test)]
#[path = "tools_notes_tests.rs"]
mod tools_notes_tests;

#[cfg(test)]
#[path = "tools_names_tests.rs"]
mod tools_names_tests;
