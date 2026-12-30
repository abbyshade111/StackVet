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
            "services:\n  edge:\n    image: traefik:v3.8\n    command:\n      - --api.insecure=true\n      - \
             --providers.file.directory=/routes\n      - --entrypoints.web.http.tls=true\n",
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
