//! `sv weaken` on an Express app in a real container (backlog 1075, ADR-190): sign-in checks on one page and on a group of
//! pages, and two pages whose error stops the whole program once the check is gone. Express itself is a stand-in of a few
//! lines, so nothing is downloaded but the image. The tests write no report on purpose: then all that is known of them is
//! that they failed, which is also what an app that has stopped looks like.
//!
//! With no container backend, `sv weaken` must say nothing was assessed, and that is what is checked instead.

#![cfg(unix)]

use std::path::PathBuf;

const EXPRESS: &str = r##"// A stand-in for the parts of Express that `sv weaken` relies on, so that nothing is downloaded.
const http = require('http');
function Router() {
  const layers = [];
  const router = (req, res, out) => {
    let n = 0;
    const next = (err) => {
      if (err) return out(err);
      const layer = layers[n++];
      if (!layer) return out();
      const kept = req.url;
      const params = layer.fits(req);
      if (!params) return next();
      req.params = { ...req.params, ...params };
      let i = 0;
      const step = (err) => {
        const one = err ? null : layer.does[i++];
        if (!one) { req.url = kept; return next(err); }
        // As Express 4: an error thrown at once is caught, and one in an async function is not.
        try { one(req, res, step); } catch (e) { step(e); }
      };
      step();
    };
    next();
  };
  const add = (method, path, does) => {
    const exact = method !== 'use';
    const text = path.replace(/\/$/, '').replace(/:(\w+)/g, '(?<$1>[^/]+)');
    const pattern = new RegExp('^' + text + (exact ? '/?$' : '(?=/|$)'));
    layers.push({ does: does.flat(), fits(req) {
      if (exact && method !== 'all' && method.toUpperCase() !== req.method) return null;
      const found = pattern.exec(req.url);
      if (found && !exact) req.url = req.url.slice(found[0].length) || '/';
      return found && { ...found.groups };
    } });
    return router;
  };
  for (const m of ['get', 'post', 'all']) router[m] = (path, ...does) => add(m, path, does);
  router.use = (path, ...does) => typeof path === 'string' ? add('use', path, does) : add('use', '', [path, ...does]);
  router.route = (path) => { const on = {}; for (const m of ['get', 'post']) on[m] = (...does) => { add(m, path, does); return on; }; return on; };
  return router;
}
module.exports = () => {
  const app = Router();
  app.handle = (req, res) => {
    res.status = (s) => { res.statusCode = s; return res; };
    res.send = (body) => res.end(String(body));
    app(req, res, (err) => res.status(err ? 500 : 404).send(err ? 'broken' : 'no such page'));
  };
  app.listen = (port) => http.createServer(app.handle).listen(port, '0.0.0.0');
  return app;
};
module.exports.Router = Router;
"##;

const AUTH: &str = r##"exports.requireAuth = (req, res, next) => {
  req.user = req.headers.authorization === 'ann' ? { name: 'ann' } : undefined;
  return req.user ? next() : res.status(401).send('sign in');
};
"##;

const APP: &str = r##"const express = require('./express');
const { requireAuth } = require('./auth');
const app = express();
app.get('/health', (req, res) => res.send('ok'));
app.get('/mine', requireAuth, (req, res) => res.send('for ' + req.user.name));
app.get('/later', requireAuth, async (req, res) => { await null; res.send('for ' + req.user.name); });
app.get('/after', requireAuth, (req, res) => { res.send('hello'); setTimeout(() => req.user.name, 5); });
app.get('/twice', requireAuth, (req, res) => req.user ? res.send('twice') : res.status(403).send('no'));
app.use('/api/notes', require('./routes/notes'));
app.use('/api/team', require('./routes/team'));
app.use('/admin', requireAuth, require('./routes/admin'));
module.exports = app;
if (require.main === module) app.listen(process.env.PORT);
"##;

const NOTES: &str = r##"const { Router } = require('../express');
const { requireAuth } = require('../auth');
const router = Router();
router.get('/', requireAuth, (req, res) => res.send('notes'));
router.route('/loose').get([requireAuth], (req, res) => res.send('loose'));
router.get('/:id', requireAuth, (req, res) => req.params.id === '1' ? res.send('it rained') : res.status(404).send('none'));
module.exports = router;
"##;

const TEAM: &str = r##"const { Router } = require('../express');
const { requireAuth } = require('../auth');
const router = Router();
router.get('/hello', (req, res) => res.send('hello'));
router.use(requireAuth);
router.get('/list', (req, res) => res.send('list'));
router.get('/me', (req, res) => res.send('for ' + req.user.name));
router.get('/both', requireAuth, (req, res) => res.send('both'));
module.exports = router;
"##;

const ADMIN: &str = r##"const { Router } = require('../express');
const router = Router();
router.get('/', (req, res) => res.send('admin'));
router.get('/log', (req, res) => res.send('log'));
module.exports = router;
"##;

const TESTS: &str = r##"const http = require('http');
const app = require('./app');
const server = http.createServer(app.handle).listen(0, '127.0.0.1', async () => {
  const ask = (path, who) => new Promise((done) => http.get({ port: server.address().port, path, headers: who ? { authorization: who } : {} }, (res) => { res.resume(); done(res.statusCode); }));
  const results = [
    ['the team list needs a sign-in', await ask('/api/team/list') === 401],
    ['ann sees the admin page', await ask('/admin', 'ann') === 200],
    ['ann sees her page', await ask('/mine', 'ann') === 200],
  ];
  server.close();
  results.forEach(([name, ok], n) => console.log(`${ok ? 'ok' : 'not ok'} ${n + 1} - ${name}`));
  process.exitCode = results.every(([, ok]) => ok) ? 0 : 1;
});
"##;

/// The Node image this repository pins and fetches for its tests.
fn node() -> String {
    let file = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sv-run/images/Dockerfile"),
    )
    .unwrap();
    file.lines()
        .filter_map(|line| line.strip_prefix("FROM "))
        .find(|image| image.contains("/node:"))
        .and_then(|image| image.split(' ').next())
        .expect("a pinned Node image")
        .to_owned()
}

#[test]
fn each_check_of_an_express_app_gets_the_answer_its_tests_give() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sv-weakened-express-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    let app = dir.join("app");
    std::fs::create_dir_all(app.join("routes")).unwrap();
    for (file, source) in [
        ("express.js", EXPRESS),
        ("auth.js", AUTH),
        ("app.js", APP),
        ("routes/notes.js", NOTES),
        ("routes/team.js", TEAM),
        ("routes/admin.js", ADMIN),
        ("check_app.js", TESTS),
    ] {
        std::fs::write(app.join(file), source).unwrap();
    }
    std::fs::write(
        app.join("stackvet.toml"),
        format!(
            "manifest-version = 1\n[app]\nname = \"Weakened\"\n[stack]\nlanguages = [\"javascript\"]\n[stack.run]\n\
             image = \"{}\"\nstart = \"node app.js\"\nhealth = \"/health\"\ntest = \"node check_app.js\"\n\
             records = [\"/api/notes/1\"]\n",
            node()
        ),
    )
    .unwrap();
    sv_run::test_support::assert_reaches_containers(&app);
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .arg("weaken")
        .arg(&app)
        .args(["--most", "20"])
        .env("XDG_STATE_HOME", dir.join("state"))
        .output()
        .expect("sv runs");
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let all = format!("{said}\n{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read_to_string(app.join("app.js")).unwrap(), APP);
    if sv_run::detect().is_err() {
        println!("no container backend here; checking the honest-absence path instead");
        sv_check::test_support::backend_may_be_absent();
        assert_eq!(out.status.code(), Some(2), "{all}");
        assert!(said.contains("Not assessed"), "{all}");
        std::fs::remove_dir_all(&dir).ok();
        return;
    }
    println!("container backend present; weakening the app for real");
    println!("{all}");
    assert_eq!(out.status.code(), Some(0), "{all}");
    for (page, parts) in [
        (
            "Pages under /admin",
            &[
                "no test noticed.",
                "anybody could open 2 pages (/admin, /admin/log)",
            ][..],
        ),
        (
            "Pages under /api/team",
            &[
                "a test failed.",
                "anybody could open 1 page (/api/team/list)",
                "1 page crashed instead of asking for a sign-in (/api/team/me)",
                "1 page still turned a stranger away",
            ],
        ),
        // The check is also what says who is signed in, so the page fails for them too, and a test of that notices.
        ("/mine", &["a test failed.", "this page crashed"]),
        // One answers nothing and one opens, and then neither app is there to be tested.
        (
            "/later",
            &["could not tell.", "the app stopped answering altogether"],
        ),
        (
            "/after",
            &["could not tell.", "the app stopped answering altogether"],
        ),
        (
            "/twice",
            &["could not tell.", "a stranger was still refused"],
        ),
        (
            "/api/notes",
            &["no test noticed.", "anybody could open this page"],
        ),
        (
            "/api/notes/loose",
            &["no test noticed.", "anybody could open this page"],
        ),
        (
            "/api/notes/1",
            &["no test noticed.", "anybody could open this page"],
        ),
        (
            "/api/team/both",
            &["could not tell.", "a stranger was still refused"],
        ),
    ] {
        let from = said
            .find(&format!("\n{page}: "))
            .unwrap_or_else(|| panic!("nothing about {page}: {all}"));
        let rest = &said[from + 1..];
        let about = &rest[..rest.find("\n\n").unwrap_or(rest.len())];
        for part in parts {
            assert!(about.contains(part), "{page}, {part}: {all}");
        }
    }
    assert!(
        said.contains(
            "10 checks tried: a test failed for 2, no test noticed 4, and sv could not tell for 4."
        ),
        "{all}"
    );
    std::fs::remove_dir_all(&dir).ok();
}
