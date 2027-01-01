//! Which sign-in checks of an Express app are found, which pages each is in front of, and what a file is without one.

use super::super::records::Record;
use super::super::{Found, SignInCheck, Why, in_files};

pub(super) fn found_with(given: &[(&str, &str)], records: &[&str]) -> Found {
    let files: Vec<(String, String)> = given
        .iter()
        .map(|(file, source)| ((*file).to_owned(), (*source).to_owned()))
        .collect();
    let records: Vec<Record> = records.iter().map(|r| Record::read(r).unwrap()).collect();
    in_files(&files, &records)
}

pub(super) fn found(given: &[(&str, &str)]) -> Found {
    found_with(given, &[])
}

/// Each check, as its address, or as `under: its pages`.
pub(super) fn all(found: &Found) -> Vec<String> {
    found
        .checks
        .iter()
        .map(|c| match &c.group {
            None => c.address.clone(),
            Some(pages) => {
                let pages: Vec<&str> = pages.iter().map(|p| p.address.as_str()).collect();
                format!("{}: {}", c.address, pages.join(" "))
            }
        })
        .collect()
}

fn without(given: &[(&str, &str)], check: &SignInCheck) -> Vec<(String, String)> {
    let read = |name: &str| {
        given
            .iter()
            .find(|(f, _)| *f == name)
            .map(|(_, s)| (*s).to_owned())
    };
    check
        .taken_out(&read)
        .expect("it comes out")
        .into_iter()
        .collect()
}

const APP: &str = "\
const express = require('express');
const { requireAuth, limit } = require('./auth');
const app = express();
app.get('/health', (req, res) => res.send('ok'));
app.get('/mine', requireAuth, (req, res) => res.send('é'));
app.get('/list', [limit, requireAuth], limit, list);
app.route('/chain').get(requireAuth, chain).post(requireAuth, limit, save);
app.post('/form', requireAuth, save);
app.get('/token', passport.authenticate('jwt', { session: false }), list);
";

#[test]
fn a_check_between_the_address_and_the_handler_comes_out_with_its_comma() {
    let given = [("app.js", APP)];
    let found = found(&given);
    assert_eq!(all(&found), ["/mine", "/list", "/chain", "/token"]);
    for (n, was, is) in [
        (0, "'/mine', requireAuth, (", "'/mine', ("),
        (1, "[limit, requireAuth]", "[limit]"),
        (2, ".get(requireAuth, chain)", ".get(chain)"),
        (3, "passport.authenticate('jwt', { session: false }), ", ""),
    ] {
        assert_eq!(
            without(&given, &found.checks[n]),
            [("app.js".to_owned(), APP.replacen(was, is, 1))]
        );
    }
    let changes = |f: &Found| {
        f.passed_over
            .iter()
            .filter(|p| p.why == Why::OnlyChanges)
            .count()
    };
    assert_eq!(changes(&found), 2, "{found:?}");
    assert!(found.on_no_page.is_empty(), "{found:?}");
}

#[test]
fn what_begins_a_sign_in_is_no_check_and_a_name_that_says_the_opposite_is_none() {
    let app = "const app = express();\n\
        app.get('/google', passport.authenticate('google'), done);\n\
        app.get('/in', passport.authenticate(['jwt', 'google']), done);\n\
        app.get('/any', passport.authenticate(way), done);\n\
        app.get('/new', isNotAuthenticated, done);\n\
        app.get('/maybe', auth.optional, done);\n\
        app.get('/must', auth.required, done);\n";
    let found = found(&[("app.js", app)]);
    assert_eq!(all(&found), ["/must"]);
    assert!(found.on_no_page.is_empty(), "{found:?}");
}

const TEAM: &str = "\
import { Router } from 'express';
import { requireAuth } from '../auth.js';
const router = Router();
router.get('/hello', hello);
router.use(requireAuth);
router.get('/', list);
router.get('/both', requireAuth, both);
router.get('/:id', one);
router.post('/', save);
export default router;
";

const MAIN: &str = "\
import express, { type Express } from 'express';
import teamRoutes from './routes/team.js';
import { other } from './routes';
const PREFIX = '/api';
const app: Express = express();
app.get('/before', before);
app.use(`${PREFIX}/team`, teamRoutes);
app.get('/api/team/late', late);
app.use('/admin', requireAuth, other);
app.get('/after', after);
";

const OTHER: &str = "import * as express from 'express';\n\
    export const other = express.Router();\n\
    other.get('/', home);\n\
    other.get('/log/', log);\n";

#[test]
fn a_check_on_a_router_is_in_front_of_what_comes_after_it_and_nothing_else() {
    let given = [
        ("src/main.ts", MAIN),
        ("src/routes/team.ts", TEAM),
        ("src/routes/index.ts", OTHER),
    ];
    let found = found_with(&given, &["/api/team/7"]);
    assert_eq!(
        all(&found),
        [
            "/admin: /admin /admin/log",
            // `/api/team/late` is written on the app after the router that refuses every stranger under its address.
            "/api/team: /api/team /api/team/both /api/team/7 /api/team/late",
            "/api/team/both",
        ]
    );
    assert_eq!(
        without(&given, &found.checks[0]),
        [(
            "src/main.ts".to_owned(),
            MAIN.replace("requireAuth, other", "other")
        )]
    );
    // Express will not start with `router.use()`.
    assert_eq!(
        without(&given, &found.checks[1]),
        [(
            "src/routes/team.ts".to_owned(),
            TEAM.replace("router.use(requireAuth);", "router;")
        )]
    );
    assert!(found.on_no_page.is_empty() && found.records_unused.is_empty());
}

#[test]
fn a_check_on_every_page_leaves_out_those_written_before_it() {
    let app = "const app = require('express')();\n\
        app.get('/open', open);\n\
        app.use(helmet());\n\
        app.use([limit, isAuthenticated]);\n\
        app.get('/a', a);\n\
        app.post('/b', b);\n";
    let given = [("app.js", app)];
    let one = found(&given);
    assert_eq!(all(&one), ["/: /a"]);
    assert_eq!(
        without(&given, &one.checks[0])[0].1,
        app.replace("[limit, isAuthenticated]", "[limit]")
    );
    // The same check, by its address and a star.
    let app = "const app = express();\napp.all('/in/*', requireAuth);\napp.get('/in/a', a);\napp.get('/out', b);\n";
    assert_eq!(all(&found(&[("app.js", app)])), ["/in: /in/a"]);
    // On one address: `app.all('/x', requireAuth)` lets `/x/y` through.
    let app = "const app = express();\napp.all('/x', requireAuth);\napp.get('/x', a);\napp.get('/x/y', b);\n";
    assert_eq!(all(&found(&[("app.js", app)])), ["/x: /x"]);
}

#[test]
fn a_router_is_followed_through_the_ways_files_give_one() {
    let routes = "const router = express.Router();\nrouter.get('/n', requireAuth, n);\n";
    for (says, takes) in [
        ("module.exports = router;", "require('./n')"),
        ("module.exports = { router };", "require('./n').router"),
        ("exports.notes = router;", "require('./n').notes"),
        // Made by a function, it is the only one in that file.
        ("module.exports = (db) => router;", "require('./n')(db)"),
    ] {
        let given = [
            (
                "app.js".to_owned(),
                format!("const app = express();\napp.use('/api', {takes});\n"),
            ),
            ("n.js".to_owned(), format!("{routes}{says}\n")),
        ];
        let given: Vec<(&str, &str)> = given.iter().map(|(a, b)| (&**a, &**b)).collect();
        assert_eq!(all(&found(&given)), ["/api/n"], "{says} {takes}");
    }
    // Through a file that only gives on what others do, twice.
    let given = [
        (
            "app.js",
            "const { notes } = require('./routes');\nconst app = express();\napp.use('/v1', notes);\n",
        ),
        (
            "routes/index.js",
            "module.exports = { notes: require('./notes') };\n",
        ),
        (
            "routes/notes.js",
            "const r = express.Router();\nr.get('/n', requireAuth, n);\nmodule.exports = r;\n",
        ),
    ];
    assert_eq!(all(&found(&given)), ["/v1/n"]);
    // An app given to another file: what comes after a check there and here.
    let given = [
        (
            "app.js",
            "const app = express();\napp.use(requireAuth);\nrequire('./more')(app);\n",
        ),
        (
            "more.js",
            "module.exports = (app) => {\n  app.get('/more', more);\n};\n",
        ),
    ];
    assert_eq!(all(&found(&given)), ["/: /more"]);
}

#[test]
fn an_address_the_code_does_not_say_is_said_to_be_not_known() {
    let router = "const router = express.Router();\nrouter.get('/n', requireAuth, n);\nrouter.use(requireAuth);\nmodule.exports = router;\n";
    for app in [
        "const app = express();\n",
        "const app = express();\napp.use(config.apiPath, require('./n'));\n",
        "const app = express();\napp.use(`/${name}`, require('./n'));\n",
        "const app = express();\nfor (const r of all) app.use(r.path, r.router);\n",
    ] {
        let found = found(&[("app.js", app), ("n.js", router)]);
        assert!(found.checks.is_empty(), "{app}: {found:?}");
        let why: Vec<Why> = found.passed_over.iter().map(|p| p.why).collect();
        assert_eq!(why, [Why::AddressNotKnown, Why::AddressNotKnown], "{app}");
    }
}

#[test]
fn a_check_that_leads_nowhere_is_said() {
    let app = "const app = express();\n\
        io.use(requireAuth);\n\
        app.post('/x', requireAuth);\n\
        app.use('/none', requireAuth);\n\
        app.get('/notes/:id(\\\\d+)', requireAuth, note);\n";
    let one = found(&[("app.js", app)]);
    assert!(one.checks.is_empty(), "{one:?}");
    let lines: Vec<usize> = one.on_no_page.iter().map(|w| w.line).collect();
    assert_eq!(lines, [2]);
    let why: Vec<(usize, Why)> = one.passed_over.iter().map(|p| (p.line, p.why)).collect();
    assert!(why.contains(&(4, Why::NoPageToAsk)), "{why:?}");
    assert!(why.contains(&(5, Why::PartToFillIn)), "{why:?}");
    // The number a record has, and not another word.
    assert_eq!(
        all(&found_with(&[("app.js", app)], &["/notes/1"])),
        ["/notes/1"]
    );
    assert!(
        found_with(&[("app.js", app)], &["/notes/new"])
            .checks
            .is_empty()
    );
}

#[test]
fn routers_mounted_in_each_other_do_not_go_around_for_ever() {
    let app = "const app = express();\nconst a = Router();\nconst b = Router();\n\
        app.use('/a', a);\na.use('/b', b);\na.use('/b', b);\nb.use('/a', a);\nb.use('/a', a);\nb.get('/x', requireAuth, x);\n";
    assert_eq!(all(&found(&[("app.js", app)])), ["/a/b/x"]);
}

#[test]
fn a_page_of_an_app_in_the_browser_is_no_route() {
    let given = [
        ("app.js", "const app = express();\n"),
        (
            "web/Notes.tsx",
            "export const Notes = () => { const { auth } = useAuth(); api.get('/notes', auth); return <p>{auth}</p>; };\n",
        ),
        (
            "web/store.js",
            "cache.get(token, auth);\nconst x = { a: requireAuth };\n",
        ),
    ];
    let found = found(&given);
    assert!(found.checks.is_empty(), "{found:?}");
}

#[test]
fn a_check_on_a_group_comes_first_and_one_behind_another_last() {
    let app = "const app = express();\n\
        app.get('/first', requireAuth, x);\n\
        app.use('/g', requireAuth);\n\
        app.get('/g/a', requireAuth, x);\n\
        app.get('/last', requireAuth, x);\n";
    assert_eq!(
        all(&found(&[("app.js", app)])),
        ["/g: /g/a", "/first", "/last", "/g/a"]
    );
}
