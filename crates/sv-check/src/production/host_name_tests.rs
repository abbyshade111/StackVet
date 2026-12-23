//! `sv probe` takes only a host name curl reads as typed (23 December 2026). Curl is held to the addresses `sv`
//! checked by the name as written; a name curl reads another way is one it looks up for itself.

use super::*;

#[test]
fn a_name_curl_would_read_another_way_is_refused() {
    for typed in [
        // Curl takes `%2e` as a dot, so the name it asks for is not the name it was held to.
        "https://x%2ey.example.test",
        "https://app.example.test%2f",
        "https://app.example%00.test",
        // A leading hyphen, an empty part, and other marks no host name has.
        "https://-x.example.test",
        "https://x-.example.test",
        "https://app..example.test",
        "https://.example.test",
        "https://app.example.test..",
        "https://app!.example.test",
        "https://app;x.example.test",
        "https://app,x.example.test",
        "https://app$x.example.test",
        "https://app\tx.example.test",
        "https://app*.example.test",
    ] {
        let refused = read_target(typed).expect_err(typed);
        assert!(refused.contains("no host name has"), "{typed}: {refused}");
    }
}

#[test]
fn an_address_written_short_or_in_another_base_is_refused() {
    // Curl reads each of these as an address: `10.1` is 10.0.0.1, and `0x7f.0.0.1` is this machine.
    for typed in [
        "https://10.1",
        "https://0x7f.0.0.1",
        "https://0x7f.1",
        "https://app.0x10",
        "https://192.168.257",
        "https://017700000001.0",
    ] {
        let refused = read_target(typed).expect_err(typed);
        assert!(
            refused.contains("written short") || refused.contains("this machine"),
            "{typed}: {refused}"
        );
    }
}

#[test]
fn a_port_is_a_number_and_nothing_else_follows_the_name() {
    for typed in [
        "https://app.example.test:80a",
        "https://app.example.test:80:90",
        "https://app.example.test:99999",
        "https://app.example.test:0",
        "https://app.example.test:-1",
        "https://[2606:2800:21f:cb07:6820:80da:af6b:8b2c]x",
        "https://[2606:2800:21f:cb07:6820:80da:af6b:8b2c]:x",
    ] {
        assert!(read_target(typed).is_err(), "{typed}");
    }
}

#[test]
fn an_ordinary_address_is_still_taken() {
    for typed in [
        "https://app.example.test",
        "https://APP.Example.Test/",
        "https://my-app.example.test:8443/path?x=1",
        "https://xn--bcher-kva.example",
        "https://my_app.example.test",
        "https://app.example.test.",
        "https://1password.example.test",
        "https://app.example.test:",
        "https://93.184.215.14:8443",
        "https://[2606:2800:21f:cb07:6820:80da:af6b:8b2c]:8443",
    ] {
        read_target(typed).unwrap_or_else(|why| panic!("{typed}: {why}"));
    }
}
