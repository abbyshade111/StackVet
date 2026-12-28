//! Whether part of a web address the app reads goes into a database query as code (V1.2.4).
//!
//! Only requests that read (GET), with A's session, and only ever in the run `sv` starts itself,
//! on its own copy of the app with its throwaway data: the owner's decision of 4 October 2026, so
//! that an always-true condition can never reach a request that changes data. Only ever a finding.

use super::*;
use control::{Beside, beside};

/// The conditions added: how the value is read, then the always-true and the always-false
/// ending. Each pair is the same length, so an app that only repeats what it was sent answers
/// both alike.
const NUMBER: (&str, &str, &str) = ("a number", " AND 1=1", " AND 1=2");
const QUOTED: (&str, &str, &str) = ("quoted text", "' AND '1'='1", "' AND '1'='2");
const QUOTED_OR: (&str, &str, &str) = ("quoted text, as either-or", "' OR '1'='1", "' OR '1'='2");

/// Which of a pair a database reading the condition answers as it answers the unmodified address (backlog
/// 0560, ADR-119): the always-true one, always (the record or the results as they were, or under an `OR` every
/// result, a page of the same kind); and under an `OR` the always-false one too, the condition adding nothing.
/// Under an `AND` the always-false one may be anything: no record, or no results.
fn answered_as_unmodified(true_end: &str) -> &'static [&'static str] {
    if true_end.contains(" OR ") {
        &["true", "false"]
    } else {
        &["true"]
    }
}

/// One place in an address a value can be changed: the address with `{}` where the value goes,
/// the value as it was, and where it is, in words.
pub(super) struct Spot {
    pub(super) template: String,
    pub(super) value: String,
    pub(super) place: String,
    /// The place as a finding's title names it: the same from run to run, so without a record's own number, which
    /// `place` holds (backlog 0935).
    pub(super) named: String,
}

/// The last part of a record's address (`/notes/12`: the `12`), when it has one.
fn record_spot(path: &str) -> Option<Spot> {
    let (path, query) = match path.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (path, None),
    };
    let (before, last) = path.rsplit_once('/')?;
    if last.is_empty() {
        return None;
    }
    Some(Spot {
        template: format!(
            "{before}/{{}}{}",
            query.map(|q| format!("?{q}")).unwrap_or_default()
        ),
        value: decode_value(last),
        place: format!("the last part of {path}"),
        named: format!("the last part of an address under `{before}/`"),
    })
}

/// Each value in an address's query string (`/search?q=test`: the `test`).
fn query_spots(path: &str) -> Vec<Spot> {
    let Some((base, query)) = path.split_once('?') else {
        return Vec::new();
    };
    let pairs: Vec<&str> = query.split('&').collect();
    pairs
        .iter()
        .enumerate()
        .filter_map(|(i, pair)| {
            let (name, value) = pair.split_once('=')?;
            let mut changed = pairs.clone();
            let slot = format!("{name}={{}}");
            changed[i] = &slot;
            Some(Spot {
                template: format!("{base}?{}", changed.join("&")),
                value: decode_value(value),
                place: format!("`{name}` in {base}"),
                named: format!("`{name}` in `{base}`"),
            })
        })
        .collect()
}

/// A value from an address, read back from its percent-encoding.
fn decode_value(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                i += 1;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A value percent-encoded for any part of an address: everything but letters, digits, and
/// `-._~`.
pub(super) fn encode_value(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// What is compared between two answers: the status and the length. Not the text, which may
/// repeat the condition; the two conditions are the same length, so the length does not change
/// with them.
fn shape(response: &ProbeResponse) -> (u16, usize) {
    (response.status, response.body.len())
}

/// Sends the always-true and always-false versions of one condition at one spot, each twice and
/// in turn. The two answers when each version was answered alike both times, without a crash,
/// and the always-true one was a success; `None` otherwise, as an answer that says nothing.
fn ask(
    http: &mut dyn Http,
    session: &Session,
    spot: &Spot,
    (id, true_end, false_end): (&str, &str, &str),
) -> Option<(ProbeResponse, ProbeResponse)> {
    let at = |end: &str| {
        spot.template
            .replacen("{}", &encode_value(&format!("{}{end}", spot.value)), 1)
    };
    let (true_path, false_path) = (at(true_end), at(false_end));
    let mut answers = Vec::new();
    for round in 1..=2 {
        for (version, path) in [("true", &true_path), ("false", &false_path)] {
            answers.push(
                http.send(&get(&format!("sql-{id}-{version}-{round}"), path, session))
                    .filter(|r| r.status < 500),
            );
        }
    }
    let [Some(t1), Some(f1), Some(t2), Some(f2)] = &answers[..] else {
        return None;
    };
    (shape(t1) == shape(t2) && shape(f1) == shape(f2) && (200..300).contains(&t1.status))
        .then(|| (t1.clone(), f1.clone()))
}

/// Every place a value is changed, and whether it is in a record's own address: the last part of the address of the record A
/// made, when there is one, and each value in the query string of a page stackvet.toml names, for signed-in users (`private`)
/// or for everybody (`public`, ADR-178); a search page listed as `/search?q=test` is how its search is asked.
pub(super) fn spots(users: &UsersSection, record: Option<&str>) -> Vec<(Spot, bool)> {
    let in_pages = users.private.iter().chain(&users.public);
    record
        .and_then(record_spot)
        .map(|spot| (spot, true))
        .into_iter()
        .chain(
            in_pages
                .flat_map(|path| query_spots(path))
                .map(|spot| (spot, false)),
        )
        .collect()
}

/// Whether an always-true and an always-false condition, added to a value the app reads from the
/// address, are answered differently: the database reading the input as part of its query.
///
/// The places are those `spots` finds. A record's last part is tried as a number and as quoted text; a value in a query string as quoted text, as quoted text either-or (which
/// makes a search that found nothing find everything), and as a number when it is one.
pub(super) fn sql_injection_check(
    http: &mut dyn Http,
    users: &UsersSection,
    a: &SignedIn,
    record: Option<&str>,
    out: &mut Outcome,
) {
    let asked: Vec<_> = spots(users, record)
        .into_iter()
        .map(|(spot, in_record)| {
            let number = !spot.value.is_empty() && spot.value.bytes().all(|b| b.is_ascii_digit());
            let forms = match (in_record, number) {
                (true, _) => vec![NUMBER, QUOTED],
                (false, true) => vec![NUMBER, QUOTED, QUOTED_OR],
                (false, false) => vec![QUOTED, QUOTED_OR],
            };
            (spot, forms)
        })
        .collect();
    if asked.is_empty() {
        out.steps.push(
            "no address with a value to put a database condition, a template, a command, or a path in: \
             neither a record of A's nor a page in `private` or `public` with a query string"
                .to_owned(),
        );
        return;
    }
    let mut n = 0;
    for (k, (spot, forms)) in asked.iter().enumerate() {
        // The unmodified address, the baseline the pair is read beside: a database reading the condition
        // answers one of the two as it answers this (backlog 0560, ADR-119).
        let plain_path = spot.template.replacen("{}", &encode_value(&spot.value), 1);
        let plain = http
            .send(&get(
                &format!("sql-{}-plain", k + 1),
                &plain_path,
                &a.session,
            ))
            .filter(|r| (200..300).contains(&r.status));
        let Some(plain) = plain else {
            out.steps.push(format!(
                "asked for {} unchanged: not a success, so no database condition was added there",
                spot.place
            ));
            continue;
        };
        let mut differed = None;
        let mut differed_n = 0;
        let mut unlike_plain = Vec::new();
        for (words, true_end, false_end) in forms {
            n += 1;
            let Some((t, f)) = ask(
                http,
                &a.session,
                spot,
                (&n.to_string(), true_end, false_end),
            ) else {
                continue;
            };
            if shape(&t) == shape(&f) {
                continue;
            }
            let unlike = answered_as_unmodified(true_end).iter().find_map(|version| {
                let (version, answer) = match *version {
                    "true" => ("always-true", &t),
                    _ => ("always-false", &f),
                };
                match beside(&plain, &Some(answer.clone())) {
                    Beside::Like => None,
                    Beside::Refused => Some((version, format!("refused with {}", answer.status))),
                    Beside::Unclear(why) => Some((version, why)),
                }
            });
            if let Some((version, why)) = unlike {
                unlike_plain.push(format!(
                    "read as {words}, the {version} one was unlike the address unchanged ({why})"
                ));
                continue;
            }
            differed = Some((*words, *true_end, *false_end, (shape(&t), shape(&f))));
            differed_n = n;
            break;
        }
        out.steps.push(format!(
            "added an always-true and an always-false database condition to {}: {}",
            spot.place,
            if differed.is_some() {
                "answered differently".to_owned()
            } else if unlike_plain.is_empty() {
                "nothing told apart".to_owned()
            } else {
                format!(
                    "answered differently, but not judged: {}, so the difference is not the \
                     database reading the condition",
                    unlike_plain.join("; ")
                )
            }
        ));
        if let Some((words, true_end, false_end, ((ts, tl), (fs, fl)))) = differed {
            let mut evidence = vec![format!("sql-{}-plain", k + 1)];
            evidence.extend((1..=2).flat_map(|round| {
                ["true", "false"].map(|version| format!("sql-{differed_n}-{version}-{round}"))
            }));
            out.findings.push(finding_on(
                evidence,
                &SQL_INJECTION,
                // One for each place a value was changed, so each is named (backlog 0935).
                &crate::finding::naming(
                    "A value in a web address is read into a database query",
                    &spot.named,
                ),
                Severity::Critical,
                format!(
                    "Read as {words}, {} with `{true_end}` added was answered {ts} with \
                     {tl} characters, and with `{false_end}` added {fs} with {fl} characters, the \
                     same each of the two times asked, and {} answered as the unchanged address \
                     was. Only a database reading the value as part of its query tells those apart.",
                    spot.place,
                    if answered_as_unmodified(true_end).len() == 2 {
                        "both were"
                    } else {
                        "the always-true one was"
                    }
                ),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake_app::*;
    use super::*;

    /// The fake app, with each answer to one of this check's requests passed through `twist`, and
    /// every request's id, method, and address kept.
    struct Twisting {
        app: FakeApp,
        twist: fn(&ProbeRequest, ProbeResponse, usize) -> Option<ProbeResponse>,
        sent: Vec<(String, String, String)>,
    }

    impl Http for Twisting {
        fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
            self.sent
                .push((r.id.clone(), r.method.clone(), r.path.clone()));
            let answer = self.app.send(r)?;
            if r.id.starts_with("sql-") {
                (self.twist)(r, answer, self.sent.len())
            } else {
                Some(answer)
            }
        }
        fn now(&mut self) -> u64 {
            self.app.now()
        }
        fn wait(&mut self, seconds: u64) {
            self.app.wait(seconds);
        }
    }

    /// stackvet.toml with a search page and a record by query string among the private pages.
    pub(super) fn sql_users() -> UsersSection {
        let mut u = users();
        u.private.push("/search?q=zz".into());
        u.private.push("/note?id=1".into());
        u
    }

    pub(super) fn run_twisted(
        flaws: Flaws,
        u: &UsersSection,
        twist: fn(&ProbeRequest, ProbeResponse, usize) -> Option<ProbeResponse>,
    ) -> (Outcome, Vec<(String, String, String)>) {
        let mut app = FakeApp::new(flaws);
        let acc = accounts();
        for account in [&acc.a, &acc.b] {
            app.users
                .insert(account.user.clone(), (account.password.clone(), false));
        }
        let admin = acc.admin.clone().unwrap();
        app.users.insert(admin.user, (admin.password, true));
        let mut http = Twisting {
            app,
            twist,
            sent: Vec::new(),
        };
        let out = run(&mut http, u, &acc, true, &Default::default());
        (out, http.sent)
    }

    /// A run against an app already set up.
    fn run_app(mut app: FakeApp, u: &UsersSection) -> Outcome {
        let acc = accounts();
        for account in [&acc.a, &acc.b] {
            app.users
                .insert(account.user.clone(), (account.password.clone(), false));
        }
        let admin = acc.admin.clone().unwrap();
        app.users.insert(admin.user, (admin.password, true));
        run(&mut app, u, &acc, true, &Default::default())
    }

    pub(super) fn plain(
        flaws: Flaws,
        u: &UsersSection,
    ) -> (Outcome, Vec<(String, String, String)>) {
        run_twisted(flaws, u, |_, answer, _| Some(answer))
    }

    pub(super) fn sql_findings(o: &Outcome) -> Vec<&Finding> {
        o.findings
            .iter()
            .filter(|f| f.rule_id == SQL_INJECTION.rule_id)
            .collect()
    }

    #[test]
    fn a_correct_app_is_not_accused_and_nothing_is_credited() {
        let (o, sent) = plain(Flaws::default(), &sql_users());
        assert!(sql_findings(&o).is_empty(), "{:?}", sql_findings(&o));
        // Never credit: the check is a finding or nothing.
        assert!(
            !o.verified
                .iter()
                .any(|v| v.check_id == SQL_INJECTION.rule_id)
        );
        // Setup: the record was read back, and every spot was asked.
        assert!(
            o.steps.iter().any(|s| s.starts_with("A created a record")),
            "{:?}",
            o.steps
        );
        let asked: Vec<&String> = o
            .steps
            .iter()
            .filter(|s| s.starts_with("added an always-true"))
            .collect();
        assert_eq!(asked.len(), 3, "{asked:?}");
        assert!(
            asked.iter().all(|s| s.ends_with("nothing told apart")),
            "{asked:?}"
        );
        // Only ever requests that read.
        let ours: Vec<_> = sent
            .iter()
            .filter(|(id, _, _)| id.starts_with("sql-"))
            .collect();
        assert!(!ours.is_empty());
        assert!(
            ours.iter().all(|(_, method, _)| method == "GET"),
            "{ours:?}"
        );
        // Each spot asked unchanged first, as the baseline (backlog 0560).
        assert_eq!(
            ours.iter()
                .filter(|(id, _, _)| id.ends_with("-plain"))
                .count(),
            3,
            "{ours:?}"
        );
        // Each address as a request line can carry it: the condition percent-encoded.
        assert!(
            ours.iter()
                .filter(|(id, _, _)| !id.ends_with("-plain"))
                .all(|(_, _, path)| !path.contains([' ', '\'']) && path.contains("%20")),
            "{ours:?}"
        );
    }

    #[test]
    fn a_value_joined_into_a_query_is_found_wherever_it_is() {
        let cases = [
            (
                "record",
                Flaws {
                    sql_in_record: true,
                    ..Default::default()
                },
                // The record's own address, and the same record by query string, read as a
                // number.
                vec!["the last part of /notes/1", "`id` in /note"],
            ),
            (
                "search",
                Flaws {
                    sql_in_search: true,
                    ..Default::default()
                },
                vec!["`q` in /search"],
            ),
        ];
        for (name, flaws, places) in cases {
            let (o, _) = plain(flaws, &sql_users());
            let found = sql_findings(&o);
            assert_eq!(found.len(), places.len(), "{name}: {found:?}");
            for (finding, place) in found.iter().zip(&places) {
                assert!(
                    finding.description.contains(place),
                    "{name}: {}",
                    finding.description
                );
            }
        }
        // Where the ids are text, the quoted form: in the record's address and in the query
        // string alike.
        let mut app = FakeApp::new(Flaws {
            sql_in_record: true,
            ..Default::default()
        });
        app.ids_are_text = true;
        let found = run_app(app, &sql_users());
        let found = sql_findings(&found);
        assert_eq!(found.len(), 2, "{found:?}");
        for (finding, place) in found
            .iter()
            .zip(["the last part of /notes/1", "`id` in /note"])
        {
            assert!(
                finding.description.contains(place),
                "{}",
                finding.description
            );
            assert!(
                finding.description.contains("as quoted text,"),
                "{}",
                finding.description
            );
        }
    }

    #[test]
    fn a_page_that_changes_by_itself_is_not_told_apart() {
        // Every answer a character longer than the last: nothing is the same twice, so nothing
        // can be told apart, flaw or not.
        let (o, _) = run_twisted(
            Flaws {
                sql_in_search: true,
                sql_in_record: true,
                ..Default::default()
            },
            &sql_users(),
            |_, mut answer, n| {
                answer.body.push_str(&"x".repeat(n));
                Some(answer)
            },
        );
        assert!(sql_findings(&o).is_empty(), "{:?}", sql_findings(&o));
    }

    #[test]
    fn a_crash_or_no_answer_raises_nothing() {
        for silent in [false, true] {
            let twist = if silent {
                (|r: &ProbeRequest, answer: ProbeResponse, _| {
                    (!r.id.contains("-false-")).then_some(answer)
                })
                    as fn(&ProbeRequest, ProbeResponse, usize) -> Option<ProbeResponse>
            } else {
                |r: &ProbeRequest, mut answer: ProbeResponse, _| {
                    if r.id.contains("-false-") {
                        answer.status = 500;
                    }
                    Some(answer)
                }
            };
            let (o, _) = run_twisted(Flaws::default(), &sql_users(), twist);
            assert!(
                sql_findings(&o).is_empty(),
                "silent {silent}: {:?}",
                sql_findings(&o)
            );
        }
    }

    #[test]
    fn two_refusals_told_apart_are_not_a_finding() {
        // The always-true answered 404 and the always-false 403: different, but neither shows a
        // record or a result, so neither says the database read the condition.
        let (o, _) = run_twisted(Flaws::default(), &sql_users(), |r, mut answer, _| {
            answer.status = if r.id.contains("-true-") { 404 } else { 403 };
            Some(answer)
        });
        assert!(sql_findings(&o).is_empty(), "{:?}", sql_findings(&o));
    }

    #[test]
    fn with_nowhere_to_put_a_condition_it_says_so() {
        let mut u = users();
        u.owned = None;
        let (o, sent) = plain(Flaws::default(), &u);
        assert!(!sent.iter().any(|(id, _, _)| id.starts_with("sql-")));
        assert!(
            o.steps
                .iter()
                .any(|s| s.starts_with("no address with a value")),
            "{:?}",
            o.steps
        );
    }

    #[test]
    fn spots_are_found_in_a_records_address_and_in_query_strings() {
        let spot = record_spot("/notes/12").unwrap();
        assert_eq!(
            (spot.template.as_str(), spot.value.as_str()),
            ("/notes/{}", "12")
        );
        let spot = record_spot("/a/b%20c?x=1").unwrap();
        assert_eq!(
            (spot.template.as_str(), spot.value.as_str()),
            ("/a/{}?x=1", "b c")
        );
        assert!(record_spot("/notes/").is_none());
        assert!(record_spot("notes").is_none());
        let spots = query_spots("/s?q=a+b&page=2&flag");
        let got: Vec<(&str, &str)> = spots
            .iter()
            .map(|s| (s.template.as_str(), s.value.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("/s?q={}&page=2&flag", "a b"),
                ("/s?q=a+b&page={}&flag", "2")
            ]
        );
        assert!(query_spots("/s").is_empty());
        assert_eq!(encode_value("1' AND '1'='1"), "1%27%20AND%20%271%27%3D%271");
        assert_eq!(decode_value("%27%2"), "'%2");
    }

    #[test]
    fn each_pair_of_conditions_is_the_same_length() {
        for (_, t, f) in [NUMBER, QUOTED, QUOTED_OR] {
            assert_eq!(t.len(), f.len(), "{t} {f}");
        }
    }
}

#[cfg(test)]
mod baseline_tests;

#[cfg(test)]
mod named_tests;
