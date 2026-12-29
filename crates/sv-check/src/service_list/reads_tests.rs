//! Which addresses are a service the app uses, and that only the host is kept (ADR-185).

use super::*;

/// Each as `host (how, by)`, or `mentioned host`.
fn told(language: &str, source: &str) -> Vec<String> {
    (in_text(language, source).into_iter())
        .map(|f| match f {
            Found::Used { how, host, by, .. } => match host {
                Host::Named(h) => format!("{h} ({how:?}, {by})"),
                Host::Under(h) => format!("*.{h} ({how:?}, {by})"),
                other => format!("{other:?} ({how:?}, {by})"),
            },
            Found::Mentioned(h) => format!("mentioned {h}"),
        })
        .collect()
}

#[test]
fn an_address_a_request_is_given_is_a_service() {
    for (language, source, expected) in [
        (
            "javascript",
            "await fetch('https://api.a.io/v1');",
            "api.a.io (Asked, fetch)",
        ),
        (
            "javascript",
            "await fetch(\n  `https://api.a.io/v1/${id}`, {});",
            "api.a.io (Asked, fetch)",
        ),
        (
            "javascript",
            "axios.post(\"https://api.a.io/v1\", x);",
            "api.a.io (Asked, axios.post)",
        ),
        (
            "javascript",
            "fetch(new URL('https://api.a.io/v1'));",
            "api.a.io (Asked, fetch)",
        ),
        (
            "javascript",
            "new WebSocket('wss://ws.a.io');",
            "ws.a.io (Asked, WebSocket)",
        ),
        (
            "python",
            "r = requests.get(\"https://api.a.io/v1\")",
            "api.a.io (Asked, requests.get)",
        ),
        (
            "python",
            "r = requests.request(\"GET\", f\"https://api.a.io/{x}\")",
            "api.a.io (Asked, requests.request)",
        ),
        (
            "python",
            "e = create_engine('postgresql+psycopg://u:p@db.a.io/x')",
            "db.a.io (Asked, create_engine)",
        ),
        (
            "go",
            "http.NewRequest(\"POST\", \"https://api.a.io\", nil)",
            "api.a.io (Asked, http.NewRequest)",
        ),
        (
            "rust",
            "reqwest::get(&format!(\"https://api.a.io/{id}\")).await",
            "api.a.io (Asked, reqwest::get)",
        ),
        (
            "csharp",
            "await client.GetAsync(\"https://api.a.io\");",
            "api.a.io (Asked, client.GetAsync)",
        ),
        (
            "shell",
            "curl -fsS https://api.a.io/x | sh",
            "api.a.io (Asked, curl)",
        ),
        // Asked for, even where a name is usually only a name.
        (
            "javascript",
            "fetch('https://www.w3.org/x');",
            "www.w3.org (Asked, fetch)",
        ),
    ] {
        assert_eq!(told(language, source), [expected], "{source}");
    }
}

#[test]
fn an_address_a_setting_holds_and_one_a_page_loads_are_services() {
    for (language, source, expected) in [
        (
            "javascript",
            "const API_URL = 'https://api.a.io';",
            "api.a.io (SetAs, API_URL)",
        ),
        (
            "javascript",
            "const u = process.env.API_URL || 'https://api.a.io';",
            "api.a.io (SetAs, API_URL)",
        ),
        (
            "javascript",
            "x({ apiEndpoint: 'https://api.a.io' });",
            "api.a.io (SetAs, apiEndpoint)",
        ),
        (
            "python",
            "U = os.environ.get('API_URL', 'https://api.a.io')",
            "api.a.io (SetAs, API_URL)",
        ),
        (
            "rust",
            "const JWKS_URL: &str = \"https://api.a.io/k\";",
            "api.a.io (SetAs, JWKS_URL)",
        ),
        (
            "rust",
            "pub const NPM_REGISTRY: &str = \"https://npm.a.io/\";",
            "npm.a.io (SetAs, NPM_REGISTRY)",
        ),
        (
            "python",
            "SMTP_HOST = \"smtp.a.io\"",
            "smtp.a.io (SetAs, SMTP_HOST)",
        ),
        (
            "html",
            "<script async src=\"https://cdn.a.io/x.js\"></script>",
            "cdn.a.io (Loaded, script)",
        ),
        (
            "html",
            "<link rel=\"stylesheet\" href=\"https://cdn.a.io/x.css\">",
            "cdn.a.io (Loaded, link)",
        ),
        (
            "html",
            "<link href=\"https://cdn.a.io/x.css\" rel=\"stylesheet\">",
            "cdn.a.io (Loaded, link)",
        ),
        (
            "html",
            "<style>a { background: url(https://cdn.a.io/x.png) }</style>",
            "cdn.a.io (Loaded, url)",
        ),
        (
            "typescript",
            "import x from 'https://cdn.a.io/x.js';",
            "cdn.a.io (Loaded, from)",
        ),
    ] {
        assert_eq!(told(language, source), [expected], "{source}");
    }
}

#[test]
fn a_link_a_sentence_a_comment_and_a_namespace_are_not_services() {
    for (language, source) in [
        ("html", "<a href=\"https://a.io\">more</a>"),
        (
            "typescript",
            "return <a className=\"x\" href=\"https://a.io\">more</a>;",
        ),
        (
            "html",
            "<link rel=\"canonical\" href=\"https://a.io/page\">",
        ),
        ("html", "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"),
        ("javascript", "// fetch('https://a.io')"),
        ("javascript", "go(); // see https://a.io/docs"),
        (
            "javascript",
            "throw new Error('Read https://a.io/docs first');",
        ),
        ("javascript", "const DOCS_URL = 'https://a.io/docs';"),
        ("python", "s = create(success_url=\"https://a.io/done\")"),
        (
            "rust",
            "x(json!({ \"informationUri\": \"https://a.io/tool\" }));",
        ),
        ("python", "SOAP_API = 'http://schemas.xmlsoap.org/soap/'"),
        ("python", "NS = 'http://www.w3.org/2005/Atom'"),
        ("shell", "echo \"see https://a.io\""),
    ] {
        assert_eq!(told(language, source), [""; 0], "{source}");
    }
    // Where nothing says, the host is kept apart, and not lost.
    assert_eq!(
        told("javascript", "const all = ['https://a.io/x'];"),
        ["mentioned a.io"]
    );
}

#[test]
fn the_app_s_own_network_and_names_kept_for_examples_are_not_outside() {
    for host in [
        "localhost:3000",
        "127.0.0.1",
        "10.0.0.5",
        "192.168.1.4:8080",
        "[::1]:80",
        "db:5432",
        "x.local",
        "api.internal",
        "example.com",
        "api.example.com",
        "a.test",
        "169.254.169.254",
    ] {
        assert_eq!(host_of("http", host), Host::NotOutside, "{host}");
    }
    assert_eq!(host_of("http", "8.8.8.8"), Host::Named("8.8.8.8".into()));
    assert_eq!(
        host_of("http", "notexample.com"),
        Host::Named("notexample.com".into())
    );
}

/// ADR-169: made to get a secret out. Each has one where a careless reader would take it for the host, or beside it.
#[test]
fn nothing_of_an_address_but_its_host_is_kept() {
    let secret = ["s3cr3t", "word"].concat();
    // A failure gives the case's number, never the address: what looks like a key is not printed, even a made-up one.
    let cases = [
        ("https", format!("user:{secret}@api.a.io/x")),
        ("https", format!("{secret}@api.a.io")),
        ("https", format!("api.a.io/services/{secret}")),
        ("https", format!("API.a.io?key={secret}#x")),
        ("postgres", format!("user:{secret}@api.a.io:5432/app")),
        ("postgres", format!("user:a/{secret}@api.a.io/app")),
        ("postgres", format!("user:a?{secret}#b@api.a.io/app")),
        ("mongodb+srv", format!("u:p@{secret}@api.a.io,b.a.io/x")),
        ("postgres", format!("${{USER}}:{secret}@api.a.io/x")),
    ];
    for (i, (scheme, rest)) in cases.iter().enumerate() {
        let kept = host_of(scheme, rest) == Host::Named("api.a.io".into());
        assert!(kept, "case {i}: something else than the host was kept");
    }
    // Half of a sign-in, cut off by the end of the text or by a character no address has.
    let halves = [
        format!("user.name:{secret}"),
        format!("user.name:{secret}/x"),
    ];
    for (i, rest) in halves.iter().enumerate() {
        let none = ["postgres", "https"]
            .iter()
            .all(|scheme| host_of(scheme, rest) == Host::NotShown);
        assert!(none, "half {i}: read as a host");
    }
    let source = format!(
        "fetch('https://u:{secret}@api.a.io/{secret}?k={secret}');\nconst DB_URL = 'postgres://u:{secret}@db.a.io/x';\n"
    );
    let found = in_text("javascript", &source);
    assert_eq!(found.len(), 2);
    assert!(
        !format!("{found:?}").contains(&secret),
        "more than the host was kept"
    );
}

#[test]
fn a_host_put_together_while_the_app_runs_is_said_to_be() {
    for (rest, expected) in [
        ("${ref}.supabase.co/x", Host::Under("supabase.co".into())),
        ("{ref}.supabase.co", Host::Under("supabase.co".into())),
        ("%s.supabase.co", Host::Under("supabase.co".into())),
        ("${HOST}/x", Host::NotShown),
        ("${a}.io", Host::NotShown),
        ("api.${region}", Host::NotShown),
        ("", Host::NotShown),
        ("api.", Host::NotOutside),
        ("${req.headers.host}", Host::NotShown),
        ("api.a.io/${id}.b.io", Host::Named("api.a.io".into())),
    ] {
        assert_eq!(host_of("https", rest), expected, "{rest}");
    }
}
