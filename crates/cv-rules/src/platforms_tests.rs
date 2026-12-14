//! The hosting platforms' files (backlog 0776): each rule's outcomes, and a setting left out judged only where the
//! platform's own documentation states the default.

use crate::defaults::Table;
use crate::outcome::{Assessed, Outcome};
use crate::{Checked, check};

fn run(test: &str, files: &[(&str, &str)]) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-platforms-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let table = Table::load().expect("the table of defaults loads");
    assert!(
        table.get("render.database.ipAllowList").is_some(),
        "the setup: the table is the real one"
    );
    let checked = check(&root, &table);
    let _ = std::fs::remove_dir_all(&root);
    checked
}

fn of<'a>(checked: &'a Checked, rule: &str) -> Vec<&'a Assessed> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule)
        .collect()
}

fn one<'a>(checked: &'a Checked, rule: &str) -> &'a Outcome {
    let found = of(checked, rule);
    assert_eq!(
        found.len(),
        1,
        "{rule}: {found:#?} (read {:?}, unread {:?})",
        checked.read,
        checked.unread
    );
    &found[0].outcome
}

fn finds(checked: &Checked, rule: &str) -> bool {
    checked.evidence.findings.iter().any(|f| f.rule_id == rule)
}

fn why(outcome: &Outcome) -> &str {
    match outcome {
        Outcome::Unknown { why } => why,
        other => panic!("settled: {other:?}"),
    }
}

#[test]
fn fly_s_force_https_false_is_a_finding_and_left_out_is_not_assessed() {
    let file =
        |line: &str| format!("app = \"shop\"\n\n[http_service]\n  internal_port = 8000\n{line}\n");
    let c = run("fly-off", &[("fly.toml", &file("  force_https = false"))]);
    match one(&c, "cv.fly-https-not-forced") {
        Outcome::SetUnsafe { value, at } => assert_eq!((value.as_str(), at.line), ("false", 5)),
        other => panic!("{other:?}"),
    }
    assert!(finds(&c, "cv.fly-https-not-forced"));
    let c = run("fly-on", &[("fly.toml", &file("  force_https = true"))]);
    assert!(matches!(
        one(&c, "cv.fly-https-not-forced"),
        Outcome::SetSafe { .. }
    ));
    let c = run("fly-missing", &[("fly.toml", &file(""))]);
    assert!(why(one(&c, "cv.fly-https-not-forced")).contains("does not state its default"));
    // A plain-HTTP port of a [[services]] block, in a fly.<name>.toml.
    let services = "[[services]]\n  internal_port = 8000\n  [[services.ports]]\n    port = 80\n    handlers = [\"http\"]\n    force_https = false\n  [[services.ports]]\n    port = 443\n    handlers = [\"tls\", \"http\"]\n";
    let c = run("fly-services", &[("deploy/fly.production.toml", services)]);
    assert!(matches!(
        one(&c, "cv.fly-https-not-forced"),
        Outcome::SetUnsafe { .. }
    ));
}

#[test]
fn fly_s_tls_versions_older_than_1_2_are_a_finding() {
    let file = |versions: &str| {
        format!(
            "[http_service]\n  internal_port = 8000\n  [http_service.tls_options]\n    versions = [{versions}]\n"
        )
    };
    let c = run(
        "fly-old",
        &[("fly.toml", &file("\"TLSv1.1\", \"TLSv1.2\""))],
    );
    assert!(matches!(
        one(&c, "cv.fly-old-tls"),
        Outcome::SetUnsafe { .. }
    ));
    let c = run(
        "fly-new",
        &[("fly.toml", &file("\"TLSv1.2\", \"TLSv1.3\""))],
    );
    assert!(matches!(one(&c, "cv.fly-old-tls"), Outcome::SetSafe { .. }));
    let c = run(
        "fly-tls-missing",
        &[("fly.toml", "[http_service]\n  internal_port = 8000\n")],
    );
    assert!(why(one(&c, "cv.fly-old-tls")).contains("does not state its default"));
}

#[test]
fn a_render_database_left_open_is_a_finding_by_render_s_own_default() {
    let c = run(
        "render-db-default",
        &[(
            "render.yaml",
            "databases:\n  - name: shop-db\n    plan: basic-256mb\n",
        )],
    );
    assert!(matches!(
        one(&c, "cv.render-datastore-open"),
        Outcome::MissingDefaultUnsafe { .. }
    ));
    assert!(finds(&c, "cv.render-datastore-open"));
    let open = "services:\n  - type: keyvalue\n    name: cache\n    ipAllowList:\n      - source: 0.0.0.0/0\n        description: everywhere\n";
    let c = run("render-kv-open", &[("render.yaml", open)]);
    match one(&c, "cv.render-datastore-open") {
        Outcome::SetUnsafe { value, at } => assert_eq!((value.as_str(), at.line), ("0.0.0.0/0", 5)),
        other => panic!("{other:?}"),
    }
    let private = "databases:\n  - name: shop-db\n    ipAllowList: []\n";
    let c = run("render-db-private", &[("render.yaml", private)]);
    assert!(matches!(
        one(&c, "cv.render-datastore-open"),
        Outcome::SetSafe { .. }
    ));
    // A web service is no data store.
    let web = "services:\n  - type: web\n    name: shop\n    runtime: python\n";
    assert!(
        of(
            &run("render-web", &[("render.yaml", web)]),
            "cv.render-datastore-open"
        )
        .is_empty()
    );
}

#[test]
fn vercel_s_svg_switch_on_is_a_finding_and_left_out_is_its_safe_default() {
    let c = run(
        "vercel-svg-on",
        &[(
            "vercel.json",
            r#"{"images": {"sizes": [640], "dangerouslyAllowSVG": true}}"#,
        )],
    );
    assert!(matches!(
        one(&c, "cv.vercel-svg-images"),
        Outcome::SetUnsafe { .. }
    ));
    let c = run(
        "vercel-svg-default",
        &[("vercel.json", r#"{"images": {"sizes": [640]}}"#)],
    );
    assert!(matches!(
        one(&c, "cv.vercel-svg-images"),
        Outcome::MissingDefaultSafe { .. }
    ));
    let csp = r#"{"images": {"dangerouslyAllowSVG": true, "contentSecurityPolicy": "script-src 'none'; sandbox;"}}"#;
    assert!(
        why(one(
            &run("vercel-svg-csp", &[("vercel.json", csp)]),
            "cv.vercel-svg-images"
        ))
        .contains("contentSecurityPolicy")
    );
    // A project that does not use the image optimizer says nothing of it.
    assert!(
        of(
            &run(
                "vercel-no-images",
                &[("vercel.json", r#"{"cleanUrls": true}"#)]
            ),
            "cv.vercel-svg-images"
        )
        .is_empty()
    );
}

#[test]
fn hsts_under_a_year_is_a_finding_in_each_platform_s_headers() {
    let vercel = r#"{"headers": [{"source": "/(.*)", "headers": [{"key": "Strict-Transport-Security", "value": "max-age=86400"}]}]}"#;
    let netlify = "[[headers]]\n  for = \"/*\"\n  [headers.values]\n    Strict-Transport-Security = \"max-age=600; includeSubDomains\"\n";
    let render = "services:\n  - type: web\n    name: site\n    runtime: static\n    headers:\n      - path: /*\n        name: Strict-Transport-Security\n        value: max-age=3600\n";
    for (test, file, text) in [
        ("hsts-vercel", "vercel.json", vercel),
        ("hsts-netlify", "netlify.toml", netlify),
        ("hsts-render", "render.yaml", render),
    ] {
        let c = run(test, &[(file, text)]);
        assert!(
            matches!(one(&c, "cv.platform-hsts-weak"), Outcome::SetUnsafe { .. }),
            "{file}"
        );
        assert!(finds(&c, "cv.platform-hsts-weak"), "{file}");
    }
    let year = netlify.replace("max-age=600", "max-age=31536000");
    assert!(matches!(
        one(
            &run("hsts-year", &[("netlify.toml", &year)]),
            "cv.platform-hsts-weak"
        ),
        Outcome::SetSafe { .. }
    ));
}

#[test]
fn hsts_left_out_is_vercel_s_default_and_said_of_no_other_platform() {
    let c = run(
        "hsts-vercel-default",
        &[("vercel.json", r#"{"cleanUrls": true}"#)],
    );
    assert!(matches!(
        one(&c, "cv.platform-hsts-weak"),
        Outcome::MissingDefaultSafe { .. }
    ));
    let c = run(
        "hsts-netlify-none",
        &[("netlify.toml", "[build]\n  command = \"npm run build\"\n")],
    );
    assert!(
        of(&c, "cv.platform-hsts-weak").is_empty(),
        "Netlify states no default HSTS"
    );
    assert!(
        c.read.iter().any(|(_, f)| f == "netlify.toml"),
        "the setup: the file was read"
    );
}

#[test]
fn a_platform_file_cv_cannot_read_is_said_unread() {
    let c = run(
        "unread",
        &[
            ("netlify.toml", "[[headers]\n"),
            ("vercel.json", "{\"headers\": "),
        ],
    );
    for file in ["netlify.toml", "vercel.json"] {
        assert!(
            c.unread.iter().any(|u| u.file == file),
            "{file}: {:?}",
            c.unread
        );
    }
    // render.yaml is the platform's, not a Kubernetes manifest or a compose file.
    let c = run(
        "render-not-k8s",
        &[("render.yaml", "services:\n  - type: web\n    name: shop\n")],
    );
    assert!(
        c.read
            .iter()
            .any(|(l, f)| f == "render.yaml" && l.name() == "hosting platform file"),
        "{:?}",
        c.read
    );
}
