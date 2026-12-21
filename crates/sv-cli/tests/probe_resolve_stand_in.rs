//! The debug build's stand-in for `sv probe`'s one name lookup (`SV_RESOLVE_FOR_TEST`, backlog 0844) changes where the
//! answer comes from, never how it is checked: a name given an address that is not public is refused as one looked up
//! from a real name server would be, and the stand-in `curl` is never asked.

#[cfg(unix)]
#[test]
fn a_private_address_from_the_stand_in_is_refused_and_nothing_is_asked() {
    let dir =
        sv_frameworks::scratch::Scratch::unmade(format!("sv-probe-resolve-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    // A `curl` that answers `--version`, so the command goes on to its lookup, and leaves a mark if it is asked
    // anything else.
    let asked = dir.join("asked");
    let never = dir.join("curl");
    std::fs::write(
        &never,
        format!(
            "#!/bin/sh\n[ \"$1\" = --version ] && {{ echo 'curl 8.0.0'; exit 0; }}\ntouch '{}'\nexit 7\n",
            asked.display()
        ),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&never, std::fs::Permissions::from_mode(0o755)).unwrap();
    for private in ["127.0.0.1", "10.0.0.5", "93.184.215.14,192.168.1.1"] {
        let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .args(["probe", "https://example.com"])
            .env("SV_CURL_FOR_TEST", &never)
            .env("SV_RESOLVE_FOR_TEST", private)
            .output()
            .unwrap();
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            said.contains("not an address on the public internet"),
            "{private}: {said}"
        );
        assert!(!asked.exists(), "{private}: curl was asked: {said}");
        assert_ne!(out.status.code(), Some(0), "{private}: {said}");
    }
    std::fs::remove_dir_all(&dir).ok();
}
