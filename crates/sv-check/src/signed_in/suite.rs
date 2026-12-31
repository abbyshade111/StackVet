//! The signed-in checks, in the order they are asked.
//!
//! The order matters: a check that ends a session, changes a password, or sets out to be refused comes after those that
//! need what it spends. Each entry says why it stands where it does. What every check needs done around it is in
//! `guard.rs`, and what has to be so before the first is in `start.rs`.
//!
//! To add one: write its function in the file of its area, and one entry here. An entry cannot be written without
//! saying what the check speaks to, whether it may say nothing, and whether it is asked of an app a proxy signs people
//! in for.

use super::guard::ByHeader::{Asked, LeftOut, LeftOutBut};
use super::guard::{Check, may_say_nothing, speaks};
use super::*;

/// What the run knows, for the checks to read, and what one check leaves for a later one.
pub(super) struct Run<'a> {
    /// Without the private pages that turned out to be the app's page shell.
    pub(super) users: std::borrow::Cow<'a, UsersSection>,
    pub(super) accounts: &'a Accounts,
    pub(super) terms: Terms<'a>,
    pub(super) oauth_client: Option<&'a sv_manifest::OauthClientSection>,
    /// The first test user, signed in.
    pub(super) a: SignedIn,
    /// The first private page, which shows that a session works.
    pub(super) confirm_path: Option<String>,
    /// Whether A's session opened it, and a stranger did not.
    pub(super) signed_in_works: bool,
    /// The private pages somebody not signed in was served.
    pub(super) served_anonymously: Vec<String>,
    /// On a run of an app a proxy signs people in for (ADR-171, point 6), where the run is the proxy: what the checks
    /// left out would have spoken to, for the one line at the end. `None` on every other run.
    pub(super) left_out: Option<Vec<&'static str>>,
    /// Set by a check that let A's session sit unused past the app's timeout: A is signed in again before the next.
    pub(super) sat_unused: bool,
    /// Where the record A made is read back, once `owned_checks` has shown A can.
    pub(super) owned_read: Option<String>,
    /// Whether the cookies set at sign-in carry the session, when that could be shown.
    pub(super) carried: Option<bool>,
    /// The admin's own page at each admin address, which the role checks read their answers beside.
    pub(super) admins_pages: Vec<Option<ProbeResponse>>,
}

impl Run<'_> {
    /// The page that shows a session works, when A's was shown to.
    pub(super) fn confirm(&self) -> Option<&str> {
        self.confirm_path
            .as_deref()
            .filter(|_| self.signed_in_works)
    }

    /// The private pages shown opening for A and refused to a stranger.
    fn private_pages_shown(&self) -> Vec<String> {
        self.users
            .private
            .iter()
            .filter(|p| self.signed_in_works && !self.served_anonymously.contains(p))
            .cloned()
            .collect()
    }
}

/// Whether an upload route is one a check about compressed files is asked of: one that says it unpacks none is not.
fn may_unpack(route: &UploadSection) -> bool {
    route
        .unpacks_archives
        .as_ref()
        .is_none_or(|f| !f.is_empty())
}

/// Every check that needs somebody signed in, in order.
pub(super) const CHECKS: &[Check] = &[
    // The private pages, as nobody but naming A in a header a proxy would add. Here, because only now is it known that
    // signing in opens them and a stranger does not.
    may_say_nothing("identity_header_check", &[], Asked, |http, run, out| {
        let refused = run.private_pages_shown();
        identity_header_check(http, &run.accounts.a.user, &refused, &run.a.session, out);
    })
    .when(|run| run.signed_in_works),
    // On a run by a proxy's header: the same pages with the cookies they set and no header. One that opens is the app
    // keeping a session of its own, which stackvet.toml says it does not.
    may_say_nothing("kept_session_check", &[], Asked, |http, run, out| {
        let refused = run.private_pages_shown();
        proxy_header::kept_session_check(http, &run.a, &refused, out);
    })
    .when(|run| run.signed_in_works),
    // The session timeouts, which mean waiting. Here, while A's password is still the one it was made with (later
    // checks change it when there is no sign-up) and with sessions of its own, so nothing below is using them. A's own
    // session sits unused meanwhile, and an app with an idle timeout has ended it: every check below would be reading
    // that app's refusals as answers.
    speaks(
        "session_timeout_checks",
        &["V7.3.1", "V7.3.2"],
        LeftOut,
        |http, run, out| {
            run.sat_unused = session_timeout_checks(
                http,
                &run.users,
                &run.accounts.a,
                run.confirm(),
                run.terms.policy,
                run.terms.slow,
                out,
            );
        },
    ),
    // A record A owns, read as B and as nobody; then the same request from another site. First among the signed-in
    // checks because A reading back what A made is the second way to show the session works, and the only way when the
    // private page turned out to be open to all.
    speaks(
        "owned_checks",
        &["V3.5.1", "V3.5.2", "V8.2.2", "V8.2.3", "V15.3.1"],
        Asked,
        |http, run, out| {
            run.owned_read = owned_checks(http, &run.users, run.accounts, &run.a, out);
        },
    ),
    // Another site's Origin on the private pages, as A (ADR-055): the place a page that lets any site read it does harm,
    // which the anonymous question to the health path never reaches.
    may_say_nothing("cross_site::private_pages", &[], Asked, |http, run, out| {
        cross_site::private_pages(http, &run.users, &run.a, out);
    }),
    // Each private page asked for as a style sheet, as A (V14.2.5 in part, ADR-162).
    speaks("css_page_checks", &["V14.2.5"], Asked, |http, run, out| {
        css_page::css_page_checks(http, &run.private_pages_shown(), &run.a, out);
    })
    .at_level_3(),
    // The same pages asked for as another site's image would be (V3.5.8, ADR-162).
    speaks("embed_checks", &["V3.5.8"], Asked, |http, run, out| {
        embed::embed_checks(http, &run.private_pages_shown(), &run.a, out);
    })
    .at_level_3(),
    // The scripts the front page and those pages load, as A and as nobody (V3.5.7, ADR-162), after `owned_checks` saved
    // the record whose text is looked for.
    speaks("script_checks", &["V3.5.7"], Asked, |http, run, out| {
        scripts::script_checks(
            http,
            &run.private_pages_shown(),
            run.signed_in_works,
            &run.accounts.a.user,
            run.owned_read.as_ref().map(|_| OWNED_MARKER),
            &run.a,
            out,
        );
    })
    .at_level_3(),
    // Which cookies carry the session, which the three checks of the session cookie below read.
    may_say_nothing(
        "sign_in_cookies_carry_session",
        &[],
        Asked,
        |http, run, _| {
            run.carried = sign_in_cookies_carry_session(http, &run.a, run.confirm());
        },
    ),
    // The session cookie, and whether signing in made a new one.
    speaks(
        "session_checks",
        &["V3.3.2", "V3.3.4", "V7.2.4"],
        LeftOut,
        |_, run, out| {
            session_checks(
                &run.a,
                run.signed_in_works || run.owned_read.is_some(),
                run.carried,
                ["login-page-a", "login-a"],
                out,
            );
        },
    ),
    // The markers the log check reads afterwards. Here because the successful one has to be a sign-in that really
    // worked, and the refused one a page that is really private.
    may_say_nothing("plant_log_markers", &[], Asked, |http, run, out| {
        plant_log_markers(http, &run.users, run.accounts, run.signed_in_works, out);
    }),
    // The private pages themselves, read with A's session: what they let a browser keep, and whether they show a way
    // out. Before anything that signs another account in, so the session that opened them is the one shown working.
    speaks(
        "private_page_checks",
        &[
            "V3.4.3", "V3.4.4", "V3.4.5", "V3.4.6", "V7.4.4", "V14.2.2", "V14.3.2", "V3.3.2",
            "V3.3.4",
        ],
        Asked,
        |http, run, out| private_page_checks(http, &run.users, &run.a, run.carried, out),
    ),
    // The same pages drawn in a real browser, when stackvet.toml asks for one, with A's cookies: whether the way out can
    // be seen, and whether text typed into a form comes back as text. It signs nobody else in.
    speaks("checks", &["V7.4.4"], Asked, |http, run, out| {
        crate::browser::checks(
            http,
            &run.users,
            &run.a.session,
            &run.accounts.a,
            run.signed_in_works,
            &crate::browser::token(&run.accounts.spare),
            out,
        );
    }),
    // Admin pages, as an ordinary user, confirmed against the admin.
    speaks(
        "admin_checks",
        &["V8.2.1", "V8.3.1"],
        Asked,
        |http, run, out| {
            run.admins_pages = admin_checks(http, &run.users, run.accounts, &run.a, out);
        },
    ),
    // The same pages, as the same user, with a marker for the log check. Here because only a page the admin was shown
    // opening says anything by being refused.
    may_say_nothing("plant_user_refusals", &[], Asked, |http, run, out| {
        plant_user_refusals(
            http,
            &run.users,
            run.accounts,
            &run.a,
            run.confirm(),
            &run.admins_pages,
            out,
        );
    }),
    // A session value this check invented.
    speaks(
        "invented_session_check",
        &["V7.2.1"],
        LeftOut,
        |http, run, out| {
            invented_session_check(
                http,
                &run.a,
                run.confirm(),
                &run.users.private,
                &run.served_anonymously,
                run.carried,
                out,
            );
        },
    ),
    // The rules the sign-up form states, and whether the server holds to them.
    may_say_nothing(
        "client_side_validation_check",
        &["V2.2.2"],
        LeftOut,
        |http, run, out| {
            client_side_validation_check(http, &run.users, run.accounts, out);
        },
    ),
    // The app's own sign-in token, when it is a JWT, changed two ways and sent alone. With A's token, which nothing here
    // changes.
    speaks(
        "app_token_checks",
        &["V9.1.1", "V9.1.2", "V9.1.3"],
        LeftOut,
        |http, run, out| {
            app_token_checks(http, &run.a, run.confirm(), run.terms.public_keys, out);
        },
    ),
    // Uploads, with A's session, before anything below signs another account in. It needs a working session, and nothing
    // it does disturbs one: it posts files and fetches them back.
    speaks(
        "upload_checks",
        &[
            "V1.3.4", "V3.2.1", "V5.2.1", "V5.2.2", "V5.3.1", "V5.3.2", "V5.4.1", "V5.4.2",
            "V5.4.3",
        ],
        Asked,
        |http, run, out| {
            each_upload::on_each_upload(
                http,
                &run.users.upload,
                |_| true,
                out,
                |http, route, out| upload_checks(http, &run.users, route, &run.a, out),
            );
        },
    ),
    // A member's own page, saved through each `creates` entry marked `page = true` and fetched where it is read back
    // (backlog 0535, ADR-126): with A's session, which it only adds a record with.
    speaks("saved_page_checks", &["V3.2.1"], Asked, |http, run, out| {
        saved_page_checks(http, &run.users, &run.a, out);
    })
    .when(|run| run.users.creates.iter().any(|c| c.page)),
    // A flow of several steps, gone through in order with A's session and then skipped as B, signed in afresh. Neither
    // disturbs A's session.
    speaks("flow_checks", &["V2.3.1"], Asked, |http, run, out| {
        flow_checks(http, &run.users, run.accounts, &run.a, out);
    }),
    // Database conditions added to values the app reads from an address, with A's session: requests that only read.
    may_say_nothing("sql_injection_check", &[], Asked, |http, run, out| {
        sql_injection_check(http, &run.users, &run.a, run.owned_read.as_deref(), out);
    }),
    // And, at the same places, a sum in a template's words and a shell's, and the way to a file outside the app's folder
    // (ADR-178).
    may_say_nothing("injection_checks", &[], Asked, |http, run, out| {
        injection_checks(http, &run.users, &run.a, run.owned_read.as_deref(), out);
    }),
    // What sign-up and sign-in let through: passwords and default accounts. These sign in as other accounts, so A's
    // session is untouched for the sign-out below.
    speaks(
        "password_checks",
        &[
            "V6.2.1", "V6.2.4", "V6.2.5", "V6.2.8", "V6.2.9", "V6.2.11", "V6.2.12",
        ],
        LeftOut,
        |http, run, out| {
            password_checks(
                http,
                &run.users,
                run.accounts,
                run.confirm(),
                run.terms.policy,
                out,
            );
        },
    ),
    may_say_nothing(
        "signup_reveals_account_check",
        &[],
        LeftOut,
        |http, run, out| {
            signup_reveals_account_check(http, &run.users, run.accounts, out);
        },
    ),
    may_say_nothing(
        "signup_replaces_account_check",
        &[],
        LeftOut,
        |http, run, out| {
            signup_replaces_account_check(http, &run.users, run.accounts, run.confirm(), out);
        },
    ),
    may_say_nothing("default_account_check", &[], LeftOut, |http, run, out| {
        default_account_check(http, &run.users, run.confirm(), out);
    }),
    speaks(
        "password_field_checks",
        &["V6.2.6", "V6.2.7", "V6.4.2"],
        LeftOut,
        |http, run, out| {
            password_field_checks(http, &run.users, Some(&run.a.session), out);
        },
    ),
    // Logging out, which ends A's session.
    speaks(
        "logout_check",
        &["V7.4.1", "V14.3.1"],
        LeftOut,
        |http, run, out| {
            let page = run
                .confirm()
                .or(run.owned_read.as_deref())
                .map(str::to_owned);
            logout_check(http, &run.users, &run.a, page, out);
        },
    ),
    // From here on each signs in again, and an app that allows one session per user would end the one the checks above
    // were using.
    may_say_nothing("password_in_url_check", &[], LeftOut, |http, run, out| {
        password_in_url_check(http, &run.users, &run.accounts.a, run.confirm(), out);
    }),
    speaks(
        "session_id_check",
        &["V7.2.2"],
        LeftOut,
        |http, run, out| {
            session_id_check(
                http,
                &run.users,
                run.accounts,
                &run.a,
                run.confirm(),
                run.signed_in_works,
                out,
            );
        },
    ),
    may_say_nothing("sign_out_on_get_check", &[], LeftOut, |http, run, out| {
        sign_out_on_get_check(http, &run.users, &run.accounts.a, run.confirm(), out);
    }),
    // Signing out in a real browser, with a sign-in of its own: clicking the app's sign-out ends that session.
    speaks("sign_out_check", &["V14.3.1"], LeftOut, |http, run, out| {
        let fresh = run
            .confirm()
            .and_then(|_| {
                sign_in(
                    http,
                    &run.users,
                    "a-browser",
                    &run.accounts.a,
                    &mut out.steps,
                )
            })
            .map(|s| s.session);
        crate::browser::sign_out_check(http, &run.users, fresh.as_ref(), out);
    })
    .when(|run| run.users.browser.is_some()),
    // What the app keeps in the browser after a sign-in through its own form: another sign-in.
    speaks(
        "storage_check",
        &["V10.1.1", "V14.3.3"],
        LeftOut,
        |http, run, out| {
            crate::browser_storage::storage_check(
                http,
                &run.users,
                &run.accounts.a,
                run.confirm().is_some(),
                out,
            );
        },
    ),
    // A private WebSocket, with a sign-in of its own that it signs out at the end. On a run by a proxy's header the
    // handshake carries the header, so where it comes from is still asked (V4.4.2, backlog 0964), by the next entry; what
    // is asked of a session of the socket's own is left out with the rest.
    speaks(
        "websocket_session_checks",
        &["V4.4.2", "V4.4.3", "V4.4.4"],
        LeftOutBut(&["V4.4.2"]),
        |http, run, out| websocket_session_checks(http, &run.users, &run.accounts.a, out),
    ),
    speaks(
        "websocket_origin_check",
        &["V4.4.2"],
        Asked,
        |http, run, out| {
            proxy_header::websocket_origin_check(http, &run.users, &run.accounts.a, out);
        },
    )
    .when(|run| run.left_out.is_some()),
    // Where the sign-in and sign-out send the browser when given an address outside the app: sessions of their own, and
    // nothing changed.
    may_say_nothing("open_redirect_check", &[], LeftOut, |http, run, out| {
        open_redirect_check(http, &run.users, &run.accounts.a, out);
    }),
    // Asked on a run by a proxy's header too, as the first test user by that header (backlog 0964).
    may_say_nothing("page_redirect_check", &[], Asked, |http, run, out| {
        page_redirect_check(http, &run.users, &run.accounts.a, out);
    }),
    // The app's own authorization server, asked through the test client stackvet.toml declares (ADR-151): a sign-in of
    // its own, nothing the other checks rely on changed, and before the password changes below.
    may_say_nothing(
        "authorization_server_checks",
        &[],
        LeftOut,
        |http, run, out| {
            oauth_client::authorization_server_checks(
                http,
                &run.users,
                run.accounts,
                run.oauth_client,
                out,
            );
        },
    ),
    // The app's own sign-in token, waited out until it expires: a sign-in of its own, and before the password changes
    // below, which can change A's.
    may_say_nothing("app_token_expiry_check", &[], LeftOut, |http, run, out| {
        app_token_expiry_check(
            http,
            &run.users,
            &run.accounts.a,
            run.confirm(),
            run.terms.slow,
            out,
        );
    }),
    // Admin actions, sent by A and then by the admin. Late, because an action changes what the app holds and the checks
    // above have had what they needed; before the password changes below, one of which can change A's own password, and
    // before the checks that set out to be refused and can leave the app refusing everybody, the admin included.
    speaks(
        "admin_action_checks",
        &["V8.2.1", "V8.3.1"],
        Asked,
        |http, run, out| {
            admin_action_checks(http, &run.users, run.accounts, run.confirm(), out);
        },
    ),
    // A role written into the sign-up form, with two accounts made for it.
    may_say_nothing("role_field_check", &[], LeftOut, |http, run, out| {
        let beside = (run.confirm(), &run.admins_pages[..]);
        role_field_check(http, &run.users, run.accounts, beside, out);
    }),
    // The same fields sent with an email change, by an account made for it (finding 13(a)).
    may_say_nothing("email_role_check", &[], LeftOut, |http, run, out| {
        let beside = (run.confirm(), &run.admins_pages[..]);
        email_role_check(http, &run.users, run.accounts, beside, out);
    }),
    // The action that should go through once, sent many times at the same instant by A.
    speaks("once_check", &["V2.3.4"], Asked, |http, run, out| {
        once_check(http, &run.users, run.accounts, out);
    }),
    // A burst of creations by B, held to the stated limit. Before the password changes, which can change B's password too
    // (a reset); it sets out to be refused, so it waits the minute out afterwards before anything else is asked.
    speaks("burst_check", &["V2.4.1"], Asked, |http, run, out| {
        burst_check(http, &run.users, &run.accounts.b, run.terms.policy, out);
    }),
    // A business limit the documentation states, held on the server (V2.3.2): after the burst, which waits its minute
    // out, and as A, whose records the burst did not make.
    speaks(
        "business_limit_check",
        &["V2.3.2"],
        Asked,
        |http, run, out| {
            business_limit_check(http, &run.users, &run.accounts.a, run.terms.policy, out);
        },
    ),
    // Compressed files past the stated limits, with a sign-in of A's own: after every other upload, since an app that
    // unpacks one may fall over; before the password changes below, which can change A's.
    speaks("archive_checks", &["V5.2.3"], Asked, |http, run, out| {
        each_upload::on_each_upload(
            http,
            &run.users.upload,
            may_unpack,
            out,
            |http, route, out| {
                archives::archive_checks(http, &run.users, route, run.accounts, run.confirm(), out);
            },
        );
    }),
    // A compressed file holding a link (V5.2.5): after the other archives, for the same reason as theirs.
    speaks(
        "archive_link_checks",
        &["V5.2.5"],
        Asked,
        |http, run, out| {
            each_upload::on_each_upload(
                http,
                &run.users.upload,
                may_unpack,
                out,
                |http, route, out| {
                    archive_links::archive_link_checks(
                        http,
                        &run.users,
                        route,
                        run.accounts,
                        run.confirm(),
                        out,
                    );
                },
            );
        },
    )
    .at_level_3(),
    // A photo's location and camera (V14.2.8).
    speaks(
        "image_metadata_checks",
        &["V14.2.8"],
        Asked,
        |http, run, out| {
            each_upload::on_each_upload(
                http,
                &run.users.upload,
                |_| true,
                out,
                |http, route, out| {
                    image_metadata::image_metadata_checks(
                        http,
                        &run.users,
                        route,
                        run.accounts,
                        run.confirm(),
                        out,
                    );
                },
            );
        },
    )
    .at_level_3(),
    // An image huge in pixels (V5.2.6): last of the uploads, since an app that opens it may slow down or stop, and what is
    // asked after it then says so rather than an upload check being lost.
    speaks(
        "pixel_flood_checks",
        &["V5.2.6"],
        Asked,
        |http, run, out| {
            each_upload::on_each_upload(
                http,
                &run.users.upload,
                |_| true,
                out,
                |http, route, out| {
                    pixel_flood::pixel_flood_checks(
                        http,
                        &run.users,
                        route,
                        run.accounts,
                        run.confirm(),
                        out,
                    );
                },
            );
        },
    )
    .at_level_3(),
    // A role taken away while a session is open (V8.3.2, ADR-163). The admin makes B an admin and takes it away again, so
    // late, after every check that reads B or the admin pages, and B is left an ordinary account as it began.
    speaks("role_revoke_check", &["V8.3.2"], Asked, |http, run, out| {
        role_revoke::role_revoke_check(http, &run.users, run.accounts, &run.admins_pages, out);
    })
    .at_level_3(),
    // Ending sessions (backlog 0492, ADR-125): each ends the first user's sessions, so after every check that uses A's
    // session; and before the password change below, which may change A's own password.
    may_say_nothing(
        "end_other_sessions_check",
        &[],
        LeftOut,
        |http, run, out| {
            if let Some(confirm) = run.confirm() {
                end_other_sessions_check(http, &run.users, run.accounts, confirm, out);
            }
        },
    ),
    may_say_nothing(
        "admin_end_sessions_check",
        &[],
        LeftOut,
        |http, run, out| {
            if let Some(confirm) = run.confirm() {
                admin_end_sessions_check(http, &run.users, run.accounts, confirm, out);
            }
        },
    ),
    // A highly sensitive action asks for the password again (V7.5.3, ADR-163). With an account made for it when there is a
    // sign-up; with A's own otherwise, here, before the password change below, the last point where A's password is still
    // the one the run knows.
    speaks(
        "sensitive_checks",
        &["V7.5.3"],
        LeftOut,
        |http, run, out| {
            sensitive::sensitive_checks(http, &run.users, run.accounts, run.confirm(), out);
        },
    )
    .at_level_3(),
    // These change a password or an account: with an account made for it when there is a sign-up, and with A's own when
    // there is not.
    speaks(
        "change_password_checks",
        &["V6.2.1", "V6.2.2", "V6.2.3", "V6.2.4", "V6.3.7", "V7.4.3"],
        LeftOut,
        |http, run, out| change_password_checks(http, &run.users, run.accounts, run.confirm(), out),
    ),
    speaks(
        "change_email_check",
        &["V7.5.1"],
        LeftOut,
        |http, run, out| {
            change_email_check(http, &run.users, run.accounts, run.confirm(), out);
        },
    ),
    speaks(
        "account_change_checks",
        &["V7.5.1"],
        LeftOut,
        |http, run, out| {
            account_changes::account_change_checks(
                http,
                &run.users,
                run.accounts,
                run.confirm(),
                out,
            );
        },
    ),
    speaks(
        "delete_account_check",
        &["V7.4.2"],
        LeftOut,
        |http, run, out| {
            delete_account_check(http, &run.users, run.accounts, run.confirm(), out);
        },
    ),
    speaks(
        "reset_checks",
        &["V6.3.8", "V6.4.3"],
        LeftOut,
        |http, run, out| {
            reset_checks(http, &run.users, run.accounts, run.confirm(), out);
        },
    ),
    speaks(
        "activation_checks",
        &["V6.4.1"],
        LeftOut,
        |http, run, out| {
            activation_checks(http, &run.users, run.accounts, run.confirm(), out);
        },
    ),
    speaks(
        "email_code_checks",
        &["V6.5.1", "V6.5.4", "V6.6.2", "V6.6.3"],
        LeftOut,
        |http, run, out| email_code_checks(http, &run.users, run.accounts, run.confirm(), out),
    ),
    speaks(
        "email_code_lifetime",
        &["V6.5.5"],
        LeftOut,
        |http, run, out| {
            email_code_lifetime(
                http,
                &run.users,
                run.accounts,
                run.confirm(),
                run.terms.slow,
                out,
            );
        },
    ),
    speaks(
        "totp_checks",
        &["V6.5.1", "V6.5.5"],
        LeftOut,
        |http, run, out| {
            totp_checks(http, &run.users, run.accounts, run.confirm(), out);
        },
    ),
    // After everything else, without exception. This one deliberately provokes the app into refusing requests, and a
    // limiter that counts by address rather than by account would then be refusing every check above too. Running it last
    // means the worst it can cost is itself.
    speaks(
        "brute_force_check",
        &["V6.3.1", "V15.3.4"],
        LeftOut,
        |http, run, out| {
            brute_force_check(http, &run.users, run.accounts, run.terms.policy, out);
        },
    ),
    // And codes after passwords: both set out to be refused, and this one is the newer.
    speaks(
        "email_code_guessing",
        &["V6.6.3"],
        LeftOut,
        |http, run, out| {
            email_code_guessing(
                http,
                &run.users,
                run.accounts,
                run.confirm(),
                run.terms.policy,
                out,
            );
        },
    ),
    // The only sign-ins after the guesses: three wrong passwords would use up part of a limit that counts by address
    // before the guessing check, and here a limit still refusing leaves them uncompared rather than misread.
    may_say_nothing(
        "signin_reveals_account_check",
        &[],
        LeftOut,
        |http, run, out| {
            signin_reveals_account_check(http, &run.users, run.accounts, out);
        },
    ),
];
