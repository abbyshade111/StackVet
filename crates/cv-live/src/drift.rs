//! Drift (backlog 0733; ADR-157, point 6): a setting a Terraform plan in the app's folder intends that differs from what
//! the live account holds. The plan is what someone meant, and the account is what is running; neither is taken as
//! right, and the difference is a finding of its own.
//!
//! Every pair of a plan's setting and a live setting was read from both sides' documentation on 10 December 2026 (the
//! record on backlog 0733, accepted on ADR-157), and the owner chose every pair that has one. A pair is compared only
//! where the plan and the account are certainly the same thing:
//!
//! - **Cloudflare:** a resource's `zone_id` equals the zone's ID, or the plan leaves it to a `cloudflare_zone` of its own
//!   whose `name` is the zone.
//! - **GitHub:** a resource names the repository, and the plan writes the provider's `owner`, which equals the
//!   repository's owner. The provider's documentation says `GITHUB_OWNER` may set it too, so an owner the plan does not
//!   write leaves the tie unknown.
//!
//! Only what the plan's own configuration sets is compared: a setting the files leave out intends nothing, so it is
//! not drift. A ruleset or an environment the plan holds and the account does not is drift; the other way round is
//! not, since Terraform leaves alone what it does not manage.

use crate::{cloudflare, github};
use cv_rules::outcome::{Assessed, Outcome, Place, Rule};
use cv_rules::terraform;
use cv_rules::unit::Layer;
use serde_json::Value;
use sv_core::Severity;

pub const CLOUDFLARE_DRIFT: Rule = Rule {
    id: "cv.cloudflare-drift",
    setting: "zone settings",
    // No requirement of its own: each setting's own rule (cv.cloudflare-*) judges what the account holds, against its
    // requirement. Drift says the account is not what the files say, which no ASVS requirement names.
    requirement_ids: &[],
    cwe: &[],
    severity: Severity::Low,
    title: "The zone's settings differ from what the folder's Terraform plan intends",
    impact: "Someone changed the zone outside Terraform, or the plan was never applied. Either way, reading the files \
             gives a wrong picture of what is running, and the next `terraform apply` will change the zone back without \
             anyone deciding to.",
    fix: "Decide which side is right: apply the plan, or change the Terraform files to what the zone holds and make the \
          plan again.",
    scope: "Whether the zone holds what its Terraform plan intends, for",
};

pub const GITHUB_DRIFT: Rule = Rule {
    id: "cv.github-drift",
    setting: "repository settings",
    requirement_ids: &[],
    cwe: &[],
    severity: Severity::Low,
    title: "The repository's settings differ from what the folder's Terraform plan intends",
    impact: "Someone changed the repository outside Terraform, or the plan was never applied. Either way, reading the \
             files gives a wrong picture of what protects the code, and the next `terraform apply` will change it back \
             without anyone deciding to.",
    fix: "Decide which side is right: apply the plan, or change the Terraform files to what the repository holds and \
          make the plan again.",
    scope: "Whether the repository holds what its Terraform plan intends, for",
};

/// One plan, parsed.
struct Plan<'a> {
    file: &'a str,
    text: &'a str,
    json: Value,
}

fn parsed(plans: &[(String, String)]) -> Vec<Plan<'_>> {
    plans
        .iter()
        .filter_map(|(file, text)| {
            serde_json::from_str(text)
                .ok()
                .map(|json| Plan { file, text, json })
        })
        .collect()
}

fn resources(plan: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    if let Some(root) = plan
        .get("planned_values")
        .and_then(|p| p.get("root_module"))
    {
        terraform::collect(root, &mut out);
    }
    out
}

/// The `expressions` the plan's configuration holds for a resource, by its planned address
/// (`module.edge.cloudflare_zone_setting.ssl["a"]`): what the files wrote, as opposed to what Terraform worked out.
fn expressions<'a>(plan: &'a Value, address: &str) -> Option<&'a Value> {
    let mut module = plan.get("configuration")?.get("root_module")?;
    let mut rest = address;
    while let Some(after) = rest.strip_prefix("module.") {
        let end = after.find(['.', '[']).unwrap_or(after.len());
        let name = &after[..end];
        module = module.get("module_calls")?.get(name)?.get("module")?;
        let mut tail = &after[end..];
        if tail.starts_with('[') {
            tail = &tail[tail.find("].")? + 1..];
        }
        rest = tail.strip_prefix('.')?;
    }
    let bare = rest.split('[').next().unwrap_or(rest);
    module
        .get("resources")?
        .as_array()?
        .iter()
        .find(|r| r.get("address").and_then(Value::as_str) == Some(bare))?
        .get("expressions")
}

/// Whether the files set this attribute: a path through the expressions, a nested block's first entry at each step.
fn configured(expressions: &Value, path: &[&str]) -> bool {
    let mut at = expressions;
    for key in path {
        if let Some(first) = at.as_array() {
            match first.first() {
                Some(f) => at = f,
                None => return false,
            }
        }
        match at.get(*key) {
            Some(next) => at = next,
            None => return false,
        }
    }
    true
}

/// A value as a person reads it: a string without its quotes.
fn shown(value: &Value) -> String {
    match value {
        Value::String(s) => format!("`{s}`"),
        other => format!("`{other}`"),
    }
}

/// What one pair settles to.
struct Pair<'a> {
    rule: &'static Rule,
    setting: &'static str,
    unit: String,
    at: Place,
    file: &'a str,
}

impl Pair<'_> {
    fn assessed(&self, outcome: Outcome) -> Assessed {
        Assessed {
            rule_id: self.rule.id,
            setting: self.setting,
            unit: self.unit.clone(),
            unit_at: self.at.clone(),
            outcome,
            reported_by: None,
        }
    }

    fn compare(&self, planned: &Value, live: Result<Value, String>) -> Assessed {
        match live {
            Err(why) => self.assessed(Outcome::Unknown {
                why: format!(
                    "{} intends `{}` {}, and {why}",
                    self.file,
                    self.setting,
                    shown(planned)
                ),
            }),
            Ok(live) if &live == planned => self.assessed(Outcome::JoinHolds {
                said: format!(
                    "the plan and the account both hold `{}` {}",
                    self.setting,
                    shown(planned)
                ),
                at: self.at.clone(),
            }),
            Ok(live) => self.assessed(Outcome::Joined {
                found: format!(
                    "{} intends `{}` {}, and the account holds {}",
                    self.file,
                    self.setting,
                    shown(planned),
                    shown(&live)
                ),
                at: self.at.clone(),
            }),
        }
    }

    fn unknown(&self, why: String) -> Assessed {
        self.assessed(Outcome::Unknown { why })
    }
}

fn place(plan: &Plan, address: &str) -> Place {
    Place {
        file: plan.file.to_owned(),
        line: terraform::line_of(plan.text, address),
        layer: Layer::TerraformPlan,
    }
}

fn none_tied(
    rule: &'static Rule,
    unit: String,
    plans: &[(String, String)],
    what: &str,
) -> Vec<Assessed> {
    vec![Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit: unit.clone(),
        unit_at: Place {
            file: plans.first().map(|p| p.0.clone()).unwrap_or_default(),
            line: 1,
            layer: Layer::TerraformPlan,
        },
        outcome: Outcome::Unknown {
            why: if plans.is_empty() {
                "the folder holds no Terraform plan as JSON, so there is nothing the files intend to compare with"
                    .to_owned()
            } else {
                format!("no Terraform plan in the folder manages {what}")
            },
        },
        reported_by: None,
    }]
}

// ---- Cloudflare -------------------------------------------------------------------------------------------------

/// The zone settings that pair, by their ID, which is the same in `cloudflare_zone_setting`'s `setting_id` (v5), in
/// `cloudflare_zone_settings_override`'s `settings` (v4), and in Cloudflare's API.
const CLOUDFLARE_PAIRS: &[&str] = &[
    "ssl",
    "min_tls_version",
    "tls_1_3",
    "always_use_https",
    "automatic_https_rewrites",
];

/// HSTS's keys: inside `strict_transport_security` in v5 and the API, flat in v4's `security_header` block.
const HSTS_KEYS: &[(&str, &str)] = &[
    (
        "enabled",
        "security_header.strict_transport_security.enabled",
    ),
    (
        "max_age",
        "security_header.strict_transport_security.max_age",
    ),
    (
        "include_subdomains",
        "security_header.strict_transport_security.include_subdomains",
    ),
    (
        "preload",
        "security_header.strict_transport_security.preload",
    ),
    (
        "nosniff",
        "security_header.strict_transport_security.nosniff",
    ),
];

/// Settings `cv live` reads that no Terraform attribute was read for: not paired, so not assessed.
const CLOUDFLARE_UNPAIRED: &[&str] = &["ssl_automatic_mode"];

fn static_id(id: &str) -> Option<&'static str> {
    CLOUDFLARE_PAIRS
        .iter()
        .chain(CLOUDFLARE_UNPAIRED)
        .chain(["security_header"].iter())
        .find(|p| **p == id)
        .copied()
}

enum Tie {
    Yes,
    Other,
    Unknown(String),
}

fn zone_tie(plan: &Value, resource: &Value, address: &str, reading: &cloudflare::Reading) -> Tie {
    let values = &resource["values"];
    if let Some(id) = values.get("zone_id").and_then(Value::as_str) {
        return match &reading.settings.zone_id {
            Some(live) if live == id => Tie::Yes,
            Some(_) => Tie::Other,
            None => Tie::Unknown(format!(
                "the zone's ID was not read, so whether `{address}` is about it cannot be told"
            )),
        };
    }
    // Left unknown in the plan: a zone the same plan makes, named by the files.
    let references: Vec<&str> = expressions(plan, address)
        .and_then(|e| e.get("zone_id"))
        .and_then(|z| z.get("references"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    for reference in references {
        let zone = reference.strip_suffix(".id").unwrap_or(reference);
        if !zone.starts_with("cloudflare_zone.") {
            continue;
        }
        let named = resources(plan)
            .into_iter()
            .find(|r| r["address"] == zone)
            .and_then(|r| r["values"]["name"].as_str());
        return match named {
            Some(name) if name.eq_ignore_ascii_case(&reading.zone) => Tie::Yes,
            Some(_) => Tie::Other,
            None => Tie::Unknown(format!(
                "`{address}`'s zone is decided only when the plan is applied"
            )),
        };
    }
    Tie::Unknown(format!(
        "`{address}`'s `zone_id` is decided only when the plan is applied"
    ))
}

fn live_setting(reading: &cloudflare::Reading, id: &str) -> Result<Value, String> {
    match (&reading.stopped, reading.settings.values.get(id)) {
        (_, Some(v)) => Ok(v.clone()),
        (Some(why), None) => Err(format!("the reading stopped first: {why}")),
        (None, None) => Err(format!(
            "the zone's `{id}` was not read (see what was not read)"
        )),
    }
}

fn live_hsts(reading: &cloudflare::Reading, key: &str) -> Result<Value, String> {
    live_setting(reading, "security_header").and_then(|v| {
        v.get("strict_transport_security")
            .and_then(|s| s.get(key))
            .cloned()
            .ok_or_else(|| format!("Cloudflare's answer for `security_header` holds no `{key}`"))
    })
}

pub fn cloudflare(plans: &[(String, String)], reading: &cloudflare::Reading) -> Vec<Assessed> {
    let mut out = Vec::new();
    let unit = format!("zone {}", reading.zone);
    for plan in parsed(plans) {
        for resource in resources(&plan.json) {
            let kind = resource["type"].as_str().unwrap_or("");
            if kind != "cloudflare_zone_setting" && kind != "cloudflare_zone_settings_override" {
                continue;
            }
            let address = resource["address"].as_str().unwrap_or(kind);
            let at = place(&plan, address);
            let pair = |setting: &'static str| Pair {
                rule: &CLOUDFLARE_DRIFT,
                setting,
                unit: unit.clone(),
                at: at.clone(),
                file: plan.file,
            };
            match zone_tie(&plan.json, resource, address, reading) {
                Tie::Other => continue,
                Tie::Unknown(why) => {
                    out.push(pair(CLOUDFLARE_DRIFT.setting).unknown(why));
                    continue;
                }
                Tie::Yes => {}
            }
            let values = &resource["values"];
            if kind == "cloudflare_zone_setting" {
                let id = values["setting_id"].as_str().unwrap_or("");
                let Some(setting) = static_id(id) else {
                    continue;
                };
                if CLOUDFLARE_UNPAIRED.contains(&setting) {
                    out.push(pair(setting).unknown(format!(
                        "no Terraform attribute was read as naming the same thing as the zone's `{setting}`"
                    )));
                } else if setting == "security_header" {
                    let Some(hsts) = values["value"].get("strict_transport_security") else {
                        continue;
                    };
                    for (key, name) in HSTS_KEYS {
                        if let Some(planned) = hsts.get(*key) {
                            out.push(pair(name).compare(planned, live_hsts(reading, key)));
                        }
                    }
                } else {
                    out.push(
                        pair(setting).compare(&values["value"], live_setting(reading, setting)),
                    );
                }
                continue;
            }
            // v4: only what the files' `settings` block writes; the rest is filled in from the zone itself.
            let Some(written) = expressions(&plan.json, address) else {
                out.push(pair(CLOUDFLARE_DRIFT.setting).unknown(format!(
                    "{} holds no configuration for `{address}`, so which settings the files set cannot be told",
                    plan.file
                )));
                continue;
            };
            let settings = values["settings"].get(0).unwrap_or(&Value::Null);
            for setting in CLOUDFLARE_PAIRS {
                if configured(written, &["settings", setting]) {
                    out.push(
                        pair(setting).compare(&settings[*setting], live_setting(reading, setting)),
                    );
                }
            }
            for (key, name) in HSTS_KEYS {
                if configured(written, &["settings", "security_header", key]) {
                    let planned = &settings["security_header"][0][*key];
                    out.push(pair(name).compare(planned, live_hsts(reading, key)));
                }
            }
        }
    }
    if out.is_empty() {
        return none_tied(
            &CLOUDFLARE_DRIFT,
            unit,
            plans,
            &format!("the zone {}", reading.zone),
        );
    }
    out
}

// ---- GitHub -----------------------------------------------------------------------------------------------------

/// The ruleset rule types named alike by the provider's `rules` blocks and by GitHub's API.
const SAME_RULE_TYPES: &[&str] = &[
    "branch_name_pattern",
    "commit_author_email_pattern",
    "commit_message_pattern",
    "committer_email_pattern",
    "creation",
    "deletion",
    "non_fast_forward",
    "merge_queue",
    "pull_request",
    "copilot_code_review",
    "required_deployments",
    "required_linear_history",
    "required_signatures",
    "required_status_checks",
    "tag_name_pattern",
    "file_path_restriction",
    "max_file_size",
    "max_file_path_length",
    "file_extension_restriction",
    "update",
];

/// The plan's `owner` for the GitHub provider, when it writes one and holds one GitHub provider.
fn owner(plan: &Value) -> Result<String, String> {
    let configs: Vec<&Value> = plan["configuration"]["provider_config"]
        .as_object()
        .into_iter()
        .flat_map(|m| m.values())
        .filter(|c| c["name"] == "github")
        .collect();
    match configs.as_slice() {
        [one] => one["expressions"]["owner"]["constant_value"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| {
                "the plan does not write the GitHub provider's `owner`, which may then come from `GITHUB_OWNER`, so \
                 which account it manages cannot be told"
                    .to_owned()
            }),
        [] => Err("the plan holds no GitHub provider configuration, so which account it manages cannot be told".to_owned()),
        _ => Err("the plan holds more than one GitHub provider, so which account each resource manages cannot be told"
            .to_owned()),
    }
}

fn not_read<T>(what: &str, value: Option<T>) -> Result<T, String> {
    value.ok_or_else(|| format!("the repository's {what} was not read (see what was not read)"))
}

fn as_bool(value: Option<bool>, what: &str) -> Result<Value, String> {
    not_read(what, value).map(Value::Bool)
}

fn as_text(value: &Option<String>, what: &str) -> Result<Value, String> {
    not_read(what, value.clone()).map(Value::String)
}

/// `enabled` / `disabled`, as the provider writes secret scanning's status, as true or false.
fn status(value: &Value) -> Option<Value> {
    match value.as_str()? {
        "enabled" => Some(Value::Bool(true)),
        "disabled" => Some(Value::Bool(false)),
        _ => None,
    }
}

pub fn github(
    plans: &[(String, String)],
    reading: &github::Reading,
    repo: &github::Repo,
) -> Vec<Assessed> {
    let mut out = Vec::new();
    let unit = format!("repository {}", repo.full());
    let live = &reading.settings;
    for plan in parsed(plans) {
        let owned = owner(&plan.json);
        for resource in resources(&plan.json) {
            let kind = resource["type"].as_str().unwrap_or("");
            if !kind.starts_with("github_") {
                continue;
            }
            let values = &resource["values"];
            let named = match kind {
                "github_repository" => values["name"].as_str(),
                "github_branch_protection" => values["repository_id"].as_str(),
                _ => values["repository"].as_str(),
            };
            let address = resource["address"].as_str().unwrap_or(kind);
            let at = place(&plan, address);
            let pair = |setting: &'static str, unit: String| Pair {
                rule: &GITHUB_DRIFT,
                setting,
                unit,
                at: at.clone(),
                file: plan.file,
            };
            let paired = matches!(
                kind,
                "github_workflow_repository_permissions"
                    | "github_actions_repository_permissions"
                    | "github_repository"
                    | "github_branch_default"
                    | "github_repository_ruleset"
                    | "github_branch_protection"
                    | "github_repository_environment"
            );
            if !paired {
                continue;
            }
            match named {
                None => {
                    out.push(pair(GITHUB_DRIFT.setting, unit.clone()).unknown(format!(
                        "`{address}`'s repository is decided only when the plan is applied"
                    )));
                    continue;
                }
                Some(name) if name != repo.name => {
                    // `repository_id` may be the repository's node ID, which cv cannot match to a name.
                    if kind == "github_branch_protection"
                        && (name.starts_with("R_") || name.starts_with("MDEw"))
                    {
                        out.push(pair(GITHUB_DRIFT.setting, unit.clone()).unknown(format!(
                            "`{address}` names its repository by an ID, which cv cannot match to {}",
                            repo.full()
                        )));
                    }
                    continue;
                }
                Some(_) => {}
            }
            match &owned {
                Err(why) => {
                    out.push(pair(GITHUB_DRIFT.setting, unit.clone()).unknown(why.clone()));
                    continue;
                }
                Ok(o) if !o.eq_ignore_ascii_case(&repo.owner) => continue,
                Ok(_) => {}
            }
            let Some(written) = expressions(&plan.json, address) else {
                out.push(pair(GITHUB_DRIFT.setting, unit.clone()).unknown(format!(
                    "{} holds no configuration for `{address}`, so which settings the files set cannot be told",
                    plan.file
                )));
                continue;
            };
            let set = |path: &[&str]| configured(written, path);
            match kind {
                "github_workflow_repository_permissions" => {
                    if set(&["default_workflow_permissions"]) {
                        out.push(pair("default_workflow_permissions", unit.clone()).compare(
                            &values["default_workflow_permissions"],
                            as_text(
                                &live.default_workflow_permissions,
                                "default workflow permissions",
                            ),
                        ));
                    }
                    if set(&["can_approve_pull_request_reviews"]) {
                        out.push(
                            pair("can_approve_pull_request_reviews", unit.clone()).compare(
                                &values["can_approve_pull_request_reviews"],
                                as_bool(
                                    live.can_approve_pull_request_reviews,
                                    "Actions approval setting",
                                ),
                            ),
                        );
                    }
                }
                "github_actions_repository_permissions" => {
                    if set(&["enabled"]) {
                        out.push(pair("enabled", unit.clone()).compare(
                            &values["enabled"],
                            as_bool(live.actions_enabled, "Actions setting"),
                        ));
                    }
                    if set(&["allowed_actions"]) {
                        out.push(pair("allowed_actions", unit.clone()).compare(
                            &values["allowed_actions"],
                            as_text(&live.allowed_actions, "allowed actions"),
                        ));
                    }
                    if set(&["sha_pinning_required"]) {
                        out.push(pair("sha_pinning_required", unit.clone()).compare(
                            &values["sha_pinning_required"],
                            as_bool(live.sha_pinning_required, "SHA pinning setting"),
                        ));
                    }
                }
                "github_repository" => {
                    if set(&["visibility"]) {
                        let p = pair("visibility", unit.clone());
                        let planned = &values["visibility"];
                        out.push(match planned.as_str() {
                            Some("private") | Some("public") => {
                                let live = not_read("visibility", live.private).map(|private| {
                                    Value::String(if private { "private" } else { "public" }.to_owned())
                                });
                                p.compare(planned, live)
                            }
                            _ => p.unknown(format!(
                                "{} intends `visibility` {}, which cv does not tell apart from private in GitHub's \
                                 answer",
                                plan.file,
                                shown(planned)
                            )),
                        });
                    } else if set(&["private"]) {
                        out.push(
                            pair("private", unit.clone())
                                .compare(&values["private"], as_bool(live.private, "visibility")),
                        );
                    }
                    for (block, name, value) in [
                        (
                            "secret_scanning",
                            "security_and_analysis.secret_scanning.status",
                            live.secret_scanning,
                        ),
                        (
                            "secret_scanning_push_protection",
                            "security_and_analysis.secret_scanning_push_protection.status",
                            live.push_protection,
                        ),
                    ] {
                        if !set(&["security_and_analysis", block, "status"]) {
                            continue;
                        }
                        let planned = &values["security_and_analysis"][0][block][0]["status"];
                        let p = pair(name, unit.clone());
                        out.push(match status(planned) {
                            Some(_) => {
                                let live = not_read(name, value).map(|on| {
                                    Value::String(
                                        if on { "enabled" } else { "disabled" }.to_owned(),
                                    )
                                });
                                p.compare(planned, live)
                            }
                            None => p.unknown(format!(
                                "{} intends `{name}` {}",
                                plan.file,
                                shown(planned)
                            )),
                        });
                    }
                }
                "github_branch_default" => {
                    if set(&["branch"]) {
                        out.push(pair("branch", unit.clone()).compare(
                            &values["branch"],
                            as_text(&live.default_branch, "default branch"),
                        ));
                    }
                }
                "github_repository_ruleset" => out.extend(ruleset(values, live, &plan, &unit, &at)),
                "github_branch_protection" => {
                    let pattern = values["pattern"].as_str().unwrap_or("");
                    let p = pair(
                        "required_pull_request_reviews",
                        format!("{unit}, branch `{pattern}`"),
                    );
                    match &live.default_branch {
                        None => out.push(p.unknown(
                            "the repository's default branch was not read, so whether the protection is for it \
                             cannot be told"
                                .to_owned(),
                        )),
                        // Classic protection is read for the default branch only.
                        Some(default) if default != pattern => {}
                        Some(_) => {
                            let planned = Value::Bool(
                                values["required_pull_request_reviews"]
                                    .as_array()
                                    .is_some_and(|a| !a.is_empty()),
                            );
                            let live = not_read(
                                "classic branch protection (read only when no ruleset already asks for pull \
                                 requests)",
                                live.classic_reviews,
                            )
                            .map(Value::Bool);
                            out.push(p.compare(&planned, live));
                        }
                    }
                }
                "github_repository_environment" => {
                    out.extend(environment(values, written, live, &plan, &unit, &at))
                }
                _ => {}
            }
        }
    }
    if out.is_empty() {
        return none_tied(
            &GITHUB_DRIFT,
            unit,
            plans,
            &format!("the repository {}", repo.full()),
        );
    }
    out
}

fn ruleset(
    values: &Value,
    live: &github::Settings,
    plan: &Plan,
    unit: &str,
    at: &Place,
) -> Vec<Assessed> {
    let name = values["name"].as_str().unwrap_or("");
    let target = values["target"].as_str().unwrap_or("branch");
    let p = |setting: &'static str| Pair {
        rule: &GITHUB_DRIFT,
        setting,
        unit: format!("{unit}, ruleset `{name}` ({target})"),
        at: at.clone(),
        file: plan.file,
    };
    let Some(rulesets) = &live.rulesets else {
        return vec![p("ruleset").unknown(
            "the repository's rulesets were not read (see what was not read)".to_owned(),
        )];
    };
    let Some(found) = rulesets
        .iter()
        .find(|r| r.name == name && r.target == target)
    else {
        return vec![p("ruleset").assessed(Outcome::Joined {
            found: format!(
                "{} intends a {target} ruleset named `{name}`, and the account holds none by that name",
                plan.file
            ),
            at: at.clone(),
        })];
    };
    let mut out = vec![p("enforcement").compare(
        &values["enforcement"],
        Ok(Value::String(found.enforcement.clone())),
    )];
    let mut planned = Vec::new();
    let mut unpaired = Vec::new();
    for (key, value) in values["rules"]
        .get(0)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let on = match value {
            Value::Bool(b) => *b,
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
            Value::Null => false,
            _ => true,
        };
        if !on || key == "update_allows_fetch_and_merge" {
            continue;
        }
        if SAME_RULE_TYPES.contains(&key.as_str()) {
            planned.push(key.clone());
        } else {
            unpaired.push(key.clone());
        }
    }
    let live_unpaired: Vec<&String> = found
        .rules
        .iter()
        .filter(|r| !SAME_RULE_TYPES.contains(&r.as_str()))
        .collect();
    if !unpaired.is_empty() || !live_unpaired.is_empty() {
        let names: Vec<String> = unpaired
            .iter()
            .map(|r| format!("`{r}` in the plan"))
            .chain(
                live_unpaired
                    .iter()
                    .map(|r| format!("`{r}` in the account")),
            )
            .collect();
        out.push(p("rules").unknown(format!(
            "{} not named alike by the provider's page and GitHub's API, so the rules are not compared",
            names.join(" and ")
        )));
        return out;
    }
    planned.sort();
    planned.dedup();
    let mut held = found.rules.clone();
    held.sort();
    held.dedup();
    out.push(p("rules").compare(
        &Value::String(planned.join(", ")),
        Ok(Value::String(held.join(", "))),
    ));
    out
}

fn environment(
    values: &Value,
    written: &Value,
    live: &github::Settings,
    plan: &Plan,
    unit: &str,
    at: &Place,
) -> Vec<Assessed> {
    let name = values["environment"].as_str().unwrap_or("");
    let p = |setting: &'static str| Pair {
        rule: &GITHUB_DRIFT,
        setting,
        unit: format!("{unit}, environment `{name}`"),
        at: at.clone(),
        file: plan.file,
    };
    let Some(environments) = &live.environments else {
        return vec![p("environment").unknown(
            "the repository's environments were not read (see what was not read)".to_owned(),
        )];
    };
    let Some(found) = environments.iter().find(|e| e.name == name) else {
        return vec![p("environment").assessed(Outcome::Joined {
            found: format!(
                "{} intends an environment named `{name}`, and the account holds none",
                plan.file
            ),
            at: at.clone(),
        })];
    };
    let mut out = Vec::new();
    if configured(written, &["reviewers"]) {
        let count: usize = values["reviewers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                ["users", "teams"]
                    .iter()
                    .map(|k| r[*k].as_array().map_or(0, Vec::len))
                    .sum::<usize>()
            })
            .sum();
        out.push(p("reviewers").compare(&Value::from(count), Ok(Value::from(found.reviewers))));
    }
    if configured(written, &["prevent_self_review"]) {
        let held = found.prevent_self_review.map(Value::Bool).ok_or_else(|| {
            "GitHub's answer did not say whether it prevents self-review".to_owned()
        });
        out.push(p("prevent_self_review").compare(&values["prevent_self_review"], held));
    }
    if configured(written, &["deployment_branch_policy"]) {
        let policy = &values["deployment_branch_policy"][0];
        let planned = if policy["protected_branches"] == true {
            "protected branches"
        } else if policy["custom_branch_policies"] == true {
            "custom branches or tags"
        } else {
            "any branch"
        };
        let held = match found.deploys_from.as_str() {
            "not read" => {
                Err("its deployment branches were not read (see what was not read)".to_owned())
            }
            "any branch" | "protected branches" => Ok(found.deploys_from.clone()),
            _ => Ok("custom branches or tags".to_owned()),
        };
        out.push(
            p("deployment_branch_policy")
                .compare(&Value::String(planned.to_owned()), held.map(Value::String)),
        );
    }
    out
}

#[cfg(test)]
#[path = "drift_tests.rs"]
mod drift_tests;
