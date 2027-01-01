//! The checks of `av proxy --to` that need no connection (backlog 0781): which addresses it takes, and which `Host`
//! and `Origin` it lets through. How it reads a message is held by `av-record`'s `http_messages_tests.rs`.

use super::*;

#[test]
fn only_an_http_address_on_this_computer_is_taken() {
    for (to, addr, host, path) in [
        (
            "http://127.0.0.1:8931/mcp",
            "127.0.0.1:8931",
            "127.0.0.1:8931",
            "/mcp",
        ),
        (
            "http://localhost:8931/mcp",
            "127.0.0.1:8931",
            "localhost:8931",
            "/mcp",
        ),
        (
            "HTTP://LocalHost:8931",
            "127.0.0.1:8931",
            "LocalHost:8931",
            "/",
        ),
        (
            "http://127.1.2.3:9000/a?b=c",
            "127.1.2.3:9000",
            "127.1.2.3:9000",
            "/a?b=c",
        ),
        ("http://[::1]:8931/mcp", "[::1]:8931", "[::1]:8931", "/mcp"),
        ("http://127.0.0.1/mcp", "127.0.0.1:80", "127.0.0.1", "/mcp"),
    ] {
        let target = target_of(to).unwrap_or_else(|why| panic!("{to}: {why}"));
        assert_eq!(target.addr, addr.parse::<SocketAddr>().unwrap(), "{to}");
        assert_eq!(
            (target.host.as_str(), target.path.as_str()),
            (host, path),
            "{to}"
        );
    }
    for to in [
        "http://example.com:8931/mcp",
        "http://10.0.0.5:8931/mcp",
        "http://192.168.1.2/mcp",
        "http://0.0.0.0:8931/mcp",
        "http://[::]:8931/mcp",
        "http://[2001:db8::1]:8931/mcp",
        // A name that only looks like this computer: no name server is asked, so only `localhost` itself is.
        "http://localhost.example.com:8931/mcp",
        "http://127.0.0.1.nip.io:8931/mcp",
        // A sign-in in the address, a port that is not one, and no scheme.
        "http://someone@127.0.0.1:8931/mcp",
        "http://127.0.0.1:0/mcp",
        "http://127.0.0.1:99999/mcp",
        "http://127.0.0.1:/mcp",
        "127.0.0.1:8931/mcp",
        "ftp://127.0.0.1/mcp",
        "http://127.0.0.1:8931/mcp#part",
    ] {
        let why = target_of(to).expect_err(to);
        assert!(
            why.contains("this computer only") && why.contains("Nothing was opened")
                || why.contains("nothing was opened"),
            "{to}: {why}"
        );
    }
    let why = target_of("https://127.0.0.1:8931/mcp").unwrap_err();
    assert!(why.contains("speaks https"), "{why}");
}

#[test]
fn a_host_is_ours_only_by_our_own_address_and_port() {
    for host in ["127.0.0.1:4100", "localhost:4100", " LOCALHOST:4100 "] {
        assert!(host_is_ours(host, 4100), "{host}");
    }
    for host in [
        "127.0.0.1:4101",
        "127.0.0.1",
        "evil.example:4100",
        "attacker.localhost:4100",
        "127.0.0.2:4100",
        "",
    ] {
        assert!(!host_is_ours(host, 4100), "{host}");
    }
    // With no port named, it is 80.
    assert!(host_is_ours("localhost", 80));
}

#[test]
fn an_origin_passes_only_when_it_is_a_page_on_this_computer() {
    for origin in [
        "http://localhost:3000",
        "https://localhost",
        "http://127.0.0.1:8080",
        "http://[::1]:5173",
        "HTTP://LOCALHOST:3000",
    ] {
        assert!(origin_is_here(origin), "{origin}");
    }
    for origin in [
        "null",
        "https://example.com",
        "http://localhost.example.com",
        "http://127.0.0.1.nip.io",
        "http://10.0.0.1",
        "http://localhost:3000/path",
        "http://someone@localhost",
        "file://",
        "http://localhost:notaport",
        "",
    ] {
        assert!(!origin_is_here(origin), "{origin}");
    }
}
