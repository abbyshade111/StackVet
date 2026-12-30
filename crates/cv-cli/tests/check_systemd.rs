//! `cv check` on systemd's services (backlog 1053), as a person and a report's reader see it.

use sv_frameworks::scratch::Scratch;

#[test]
fn a_service_that_names_nobody_is_a_finding_and_one_with_an_account_a_credit_in_part() {
    let root = Scratch::new("cv-cli-systemd");
    let app = root.path().join("app");
    std::fs::create_dir_all(app.join("mail.service.d")).unwrap();
    let service = "[Unit]\nDescription=Shop\n\n[Service]\nExecStart=/usr/bin/node app.js\n";
    for (file, text) in [
        ("shop.service", service),
        ("mail.service", service),
        ("mail.service.d/user.conf", "[Service]\nUser=mail\n"),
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
        "shop.service (systemd service)",
        "missing, default unsafe  the systemd service shop.service: systemd: root",
        "set, safe                the systemd service mail.service: `mail` at mail.service.d/user.conf line 2",
    ] {
        assert!(stdout.contains(said), "{said}\n{stdout}");
    }
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("report.json")).unwrap()).unwrap();
    let findings = report["checked"]["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["rule_id"], "cv.service-root");
    assert_eq!(report["checked"]["read"][0][0], "systemd");
}
