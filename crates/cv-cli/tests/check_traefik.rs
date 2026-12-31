//! `cv check` on Traefik's settings (backlog 1051), as a person and a report's reader see it.

use sv_frameworks::scratch::Scratch;

#[test]
fn an_open_dashboard_in_flags_and_an_unchecked_certificate_in_a_file_are_findings() {
    let root = Scratch::new("cv-cli-traefik");
    let app = root.path().join("app");
    std::fs::create_dir_all(app.join("routes")).unwrap();
    for (file, text) in [
        (
            "compose.yml",
            "services:\n  edge:\n    image: traefik:v3.8@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    command:\n      - --api.insecure=true\n      - \
             --providers.file.directory=/routes\n      - --entrypoints.web.http.tls=true\n    cap_drop: [ALL]\n    security_opt: [no-new-privileges]\n",
        ),
        (
            "routes/shop.toml",
            "[http.serversTransports.shop]\n  insecureSkipVerify = true\n",
        ),
    ] {
        std::fs::write(app.join(file), text).unwrap();
    }
    let out = root.path().join("out");
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(["check", "--no-tools", "--out"])
        .arg(&out)
        .arg(&app)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&ran.stdout);
    for said in [
        "routes/shop.toml (Traefik configuration)",
        "set, unsafe              Traefik in compose service `edge` in compose.yml: `true` at compose.yml line 5",
        "set, unsafe              `http.serversTransports.shop` in the Traefik configuration in routes/shop.toml: `true` \
         at routes/shop.toml line 2",
        "missing, default safe    no TLS option named, in Traefik in compose service `edge` in compose.yml",
    ] {
        assert!(stdout.contains(said), "{said}\n{stdout}");
    }
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("report.json")).unwrap()).unwrap();
    let read = report["checked"]["read"].as_array().unwrap();
    assert!(
        read.iter()
            .any(|r| r[0] == "traefik" && r[1] == "routes/shop.toml"),
        "{read:?}"
    );
    let found: Vec<&str> = report["checked"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["rule_id"].as_str())
        .filter(|id| id.starts_with("cv.traefik"))
        .collect();
    assert_eq!(
        found,
        ["cv.traefik-api-open", "cv.traefik-certificate-unchecked"]
    );
}

/// The app's own file names the header, one route leads to the app through the sign-in, and the sign-in's list leaves the
/// header out; and Traefik believes anyone's `X-Forwarded-For` (backlog 1060).
#[test]
fn a_header_a_sign_in_does_not_take_and_an_entry_point_that_believes_anyone_are_findings() {
    let root = Scratch::new("cv-cli-traefik-trust");
    let app = root.path().join("app");
    std::fs::create_dir_all(&app).unwrap();
    for (file, text) in [
        (
            "Dockerfile",
            "FROM python:3.13-slim@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nUSER app\nCMD [\"python\", \"app.py\"]\n",
        ),
        (
            "stackvet.toml",
            "[capabilities]\nauth = true\n\n[stack.auth]\nvia = \"proxy-header\"\nheader = \"X-User\"\n",
        ),
        (
            "compose.yml",
            "services:\n  edge:\n    image: traefik:v3.8@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    ports: [\"443:443\"]\n    command:\n      - \
             --providers.docker=true\n      - --entrypoints.web.address=:443\n      - \
             --entrypoints.web.forwardedHeaders.insecure=true\n      - --entrypoints.web.proxyProtocol.insecure=true\n    \
             cap_drop: [ALL]\n    security_opt: [no-new-privileges]\n  web:\n    build: .\n    labels:\n      - traefik.http.routers.web.middlewares=who\n      - \
             traefik.http.middlewares.who.forwardauth.address=http://login:9000\n      - \
             traefik.http.middlewares.who.forwardauth.authresponseheaders=X-Email\n    cap_drop: [ALL]\n    security_opt: [no-new-privileges]\n",
        ),
    ] {
        std::fs::write(app.join(file), text).unwrap();
    }
    let out = root.path().join("out");
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(["check", "--no-tools", "--out"])
        .arg(&out)
        .arg(&app)
        .output()
        .unwrap();
    assert!(ran.status.code().is_some(), "{ran:?}");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("report.json")).unwrap()).unwrap();
    let found: Vec<(&str, &str)> = report["checked"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| Some((f["rule_id"].as_str()?, f["severity"].as_str()?)))
        .collect();
    assert_eq!(
        found,
        [
            ("cv.identity-header-passed-on", "high"),
            ("cv.traefik-forwarded-headers", "medium"),
            ("cv.traefik-proxy-protocol", "medium"),
        ]
    );
    // The page a person is told to start from says where each is, and what to write instead.
    let page = std::fs::read_to_string(out.join("fix-now.md")).unwrap();
    for (line, said) in [
        (15, "authResponseHeaders"),
        (8, "forwardedHeaders.trustedIPs"),
        (9, "proxyProtocol.trustedIPs"),
    ] {
        let at = format!("**Where:** `compose.yml` line {line}\n");
        let after = page
            .split_once(&at)
            .unwrap_or_else(|| panic!("{at}\n{page}"))
            .1;
        let own = after.split("### ").next().unwrap();
        assert!(own.contains(said), "{said}\n{own}");
    }
}
