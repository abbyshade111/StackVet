//! The template, command, and path checks against a search page that runs its term in one way or another, and against pages
//! made to look as if they did (ADR-178).

use super::super::fake_app::*;
use super::*;

/// What a search page does with its term, and adds to its answer.
type Runs = fn(&str) -> String;

const RULES: [&Rule; 3] = [
    &TEMPLATE_INJECTION,
    &COMMAND_INJECTION,
    &FILE_OUTSIDE_FOLDER,
];

/// A run against the fake app with a search page that adds `runs` of its term to the answer: what the three checks found,
/// the whole outcome, and the app afterwards.
fn searched(runs: Option<Runs>) -> (Vec<Finding>, Outcome) {
    let mut users = users();
    users.private.push("/search?q=zz".into());
    let out = run_at_level(
        Flaws {
            search_runs: runs,
            ..Default::default()
        },
        &users,
        2,
    );
    // The setup: the search was reached and each check was made there. The other places are the record's address.
    for made in [
        "added a sum written as four",
        "added a sum written as a command",
        "put the way to a file",
    ] {
        assert!(
            out.steps
                .iter()
                .any(|s| s.starts_with(made) && s.contains("`q` in /search")),
            "{made}: {:?}",
            out.steps
        );
    }
    let ours = |id: &str| RULES.iter().any(|r| r.rule_id == id);
    assert!(
        !out.verified.iter().any(|v| ours(&v.check_id)),
        "never credit: {:?}",
        out.verified
    );
    let found = out
        .findings
        .iter()
        .filter(|f| ours(&f.rule_id))
        .cloned()
        .collect();
    (found, out)
}

/// The product in `text` of the sum between `before` and `after`, as something that works out only what stands there would
/// print it.
fn worked_out(text: &str, before: &str, after: &str) -> String {
    let sum = text
        .split_once(before)
        .and_then(|(_, rest)| rest.split_once(after))
        .and_then(|(sum, _)| sum.trim().split_once('*'));
    let product = sum.and_then(|(a, b)| Some(a.parse::<u64>().ok()? * b.parse::<u64>().ok()?));
    product.map(|p| p.to_string()).unwrap_or_default()
}

const ACCOUNTS: &str = "root:x:0:0:root:/root:/bin/sh\nnobody:x:65534:65534::/:/bin/false\n";

/// What opening `path` from a folder a few deep gives.
fn opened(path: &str) -> String {
    let climbs = path.starts_with('/') || path.matches("../").count() >= 4;
    if climbs && path.ends_with("/etc/passwd") {
        ACCOUNTS.to_owned()
    } else {
        "no such file".to_owned()
    }
}

#[test]
fn each_template_language_and_each_place_in_a_command_line_is_found() {
    let cases: [(&Rule, &str, Runs); 7] = [
        (&TEMPLATE_INJECTION, "`{{A*B}}`", |q| {
            worked_out(q, "{{", "}}")
        }),
        (&TEMPLATE_INJECTION, "`${A*B}`", |q| {
            worked_out(q, "${", "}")
        }),
        (&TEMPLATE_INJECTION, "`<%= A*B %>`", |q| {
            worked_out(q, "<%=", "%>")
        }),
        (&TEMPLATE_INJECTION, "`#{A*B}`", |q| {
            worked_out(q, "#{", "}")
        }),
        // The command prints what it was given, `grep`'s `no match for …`.
        (&COMMAND_INJECTION, "`$((A*B))`", |q| {
            worked_out(q, "$((", "))")
        }),
        // It prints nothing of what it was given, so only a command of its own shows.
        (&COMMAND_INJECTION, "`;echo $((A*B));`", |q| {
            worked_out(q, ";echo $((", "));")
        }),
        // The value stands inside single quotes, where nothing is worked out until they are closed.
        (&COMMAND_INJECTION, "`';echo $((A*B));'`", |q| {
            worked_out(q, "';echo $((", "));'")
        }),
    ];
    for (rule, written, runs) in cases {
        let (found, _) = searched(Some(runs));
        assert_eq!(found.len(), 1, "{written}: {found:?}");
        let f = &found[0];
        assert_eq!(f.rule_id, rule.rule_id, "{written}");
        assert_eq!(f.severity, Severity::Critical);
        assert!(f.title.ends_with("`q` in `/search`"), "{}", f.title);
        assert!(
            f.description.contains(written) && f.description.contains("`q` in /search"),
            "{written}: {}",
            f.description
        );
    }
}

#[test]
fn a_file_outside_the_folder_is_found_each_way_it_can_be_reached() {
    let cases: [(&str, Runs); 3] = [
        ("`../../", |q| {
            if q.starts_with('/') {
                String::new()
            } else {
                opened(q)
            }
        }),
        // `../` taken out once, which leaves one behind in `....//`.
        ("`....//", |q| {
            if q.starts_with('/') {
                String::new()
            } else {
                opened(&q.replace("../", ""))
            }
        }),
        // Joined to a folder by a library that lets a whole path replace it, with every climb refused.
        ("`/etc/passwd`", |q| {
            if q.contains("..") {
                String::new()
            } else {
                opened(q)
            }
        }),
    ];
    for (written, reads) in cases {
        let (found, _) = searched(Some(reads));
        assert_eq!(found.len(), 1, "{written}: {found:?}");
        assert_eq!(found[0].rule_id, FILE_OUTSIDE_FOLDER.rule_id);
        assert!(
            found[0].description.contains(written),
            "{}",
            found[0].description
        );
        assert!(
            !found[0].description.contains("root:"),
            "the file is named and none of it is quoted: {}",
            found[0].description
        );
    }
}

/// Pages made to look as if they ran what they were sent.
#[test]
fn a_page_that_only_looks_as_if_it_ran_the_value_is_not_accused() {
    let cases: [(&str, Option<Runs>); 7] = [
        ("a correct app, which repeats the term", None),
        ("the term repeated as it was sent", Some(|q| q.to_owned())),
        // A calculator, or a search box that answers sums: two numbers and a star anywhere are worked out.
        (
            "sums worked out on purpose",
            Some(|q| {
                let digits = |c: char| !c.is_ascii_digit();
                let numbers: Vec<u64> = q.split(digits).filter_map(|n| n.parse().ok()).collect();
                numbers
                    .chunks(2)
                    .map(|c| c.iter().product::<u64>().to_string())
                    .collect()
            }),
        ),
        (
            "a page that always shows a list of accounts",
            Some(|_| ACCOUNTS.to_owned()),
        ),
        // Somebody's note about the file, which a search for its name finds.
        (
            "a note about the file",
            Some(|q| {
                let about = q.contains("etc") && q.contains("passwd");
                if about {
                    format!("My Linux notes: {ACCOUNTS}")
                } else {
                    String::new()
                }
            }),
        ),
        // The same note with the file's whole path in it, found by any part of what it says.
        (
            "a note that holds the file's path",
            Some(|q| {
                let note = format!("My notes on /etc/passwd: {ACCOUNTS}");
                if note.contains(q) {
                    note
                } else {
                    String::new()
                }
            }),
        ),
        // Any path that does not exist answered with the same page.
        (
            "one page for every path that climbs",
            Some(|q| {
                if q.contains("..") {
                    ACCOUNTS.to_owned()
                } else {
                    String::new()
                }
            }),
        ),
    ];
    for (name, runs) in cases {
        let (found, _) = searched(runs);
        assert!(found.is_empty(), "{name}: {found:?}");
    }
}

#[test]
fn only_requests_that_read_are_sent_and_a_page_that_does_not_answer_is_left_alone() {
    let mut users = users();
    users.private.push("/search?q=zz".into());
    users.private.push("/not-there?q=1".into());
    users.public.push("/also-not-there?page=2".into());
    let mut app = FakeApp::new(Flaws::default());
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let acc = accounts();
    for account in [&acc.a, &acc.b] {
        app.users
            .insert(account.user.clone(), (account.password.clone(), false));
    }
    let admin = acc.admin.clone().unwrap();
    app.users.insert(admin.user, (admin.password, true));
    struct Kept(FakeApp, std::rc::Rc<std::cell::RefCell<Vec<ProbeRequest>>>);
    impl Http for Kept {
        fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
            self.1.borrow_mut().push(r.clone());
            self.0.send(r)
        }
        fn now(&mut self) -> u64 {
            self.0.now()
        }
        fn wait(&mut self, seconds: u64) {
            self.0.wait(seconds);
        }
    }
    let out = run(
        &mut Kept(app, sent.clone()),
        &users,
        &acc,
        true,
        &Default::default(),
    );
    let sent = sent.borrow();
    let ours: Vec<&ProbeRequest> = sent
        .iter()
        .filter(|r| r.id.starts_with("inject-"))
        .collect();
    // The record's address and the search: unchanged, then ten changed values each. The two pages that are not there:
    // unchanged, and no more.
    assert_eq!(
        ours.len(),
        2 * 11 + 2,
        "{:?}",
        ours.iter().map(|r| &r.id).collect::<Vec<_>>()
    );
    assert!(ours.iter().all(|r| r.method == "GET" && r.body.is_none()));
    for page in ["`q` in /not-there", "`page` in /also-not-there"] {
        assert!(
            out.steps
                .iter()
                .any(|s| s == &format!("asked for {page} unchanged: not a success, so no template, command, or path was tried there")),
            "{page}: {:?}",
            out.steps
        );
    }
}

#[test]
fn the_account_list_is_told_by_its_first_line_alone() {
    for held in [
        ACCOUNTS,
        "x root:*:0:0:System",
        "root::0:0:",
        "{\"file\":\"root:x:0:0:root:/root\\n\"}",
    ] {
        assert!(holds_the_account_list(held), "{held}");
    }
    for other in [
        "root: 0:0:",
        "root:x:1:0:",
        "chroot:jail:0:0:",
        "the root:",
        "root:x",
        "",
    ] {
        assert!(!holds_the_account_list(other), "{other}");
    }
}

#[test]
fn a_made_up_sum_is_of_five_digits_each_and_new_every_time() {
    let (sum, product) = made_up_sum().expect("the system has randomness");
    let (a, b) = sum.split_once('*').unwrap();
    assert_eq!((a.len(), b.len()), (5, 5));
    assert_eq!(
        product,
        (a.parse::<u64>().unwrap() * b.parse::<u64>().unwrap()).to_string()
    );
    assert_ne!(sum, made_up_sum().unwrap().0);
}
