//! An address handed to a function, a check known only by its looks, and a check at two addresses (backlog 1075).

use super::super::Why;
use super::tests::{all, found, found_with};

const ROUTES: &str = "\
  app.use(base, open);
  app.use(base, requireAuth);
  app.get(`${base}/notes`, notes);
  app.get(base + '/mine', requireAuth, mine);
";

/// An app that writes its routes in `register`, which `after` then runs.
fn app(register: &str, after: &str) -> String {
    format!("const app = express();\n{register}{after}")
}

fn arrow() -> String {
    format!("const register = (base) => {{\n{ROUTES}}};\n")
}

#[test]
fn an_address_handed_to_a_function_is_followed() {
    let named = format!("function register(base) {{\n{ROUTES}}}\n");
    let typed = format!("const register = (base: string): void => {{\n{ROUTES}}};\n");
    let usual = format!("const register = (base = '/api') => {{\n{ROUTES}}};\n");
    for (file, register, after) in [
        ("app.js", arrow(), "register('/api');\n"),
        ("app.js", named, "register('/api');\n"),
        ("app.ts", typed, "register('/api' as string);\n"),
        ("app.js", usual, "register();\n"),
        ("app.js", arrow(), "['/api'].forEach(register);\n"),
        (
            "app.js",
            arrow(),
            "const bases = new Set(['/api']);\nif (v) bases.add(v);\nbases.forEach(register);\n",
        ),
        // Through a second function that only hands it on.
        (
            "app.js",
            arrow(),
            "const all = (at) => { register(at); };\nall('/api');\n",
        ),
        (
            "app.js",
            String::new(),
            &format!("['/api'].forEach((base) => {{\n{ROUTES}}});\n"),
        ),
    ] {
        let source = app(&register, after);
        let found = found(&[(file, &source)]);
        assert_eq!(
            all(&found),
            ["/api: /api/notes /api/mine", "/api/mine"],
            "{source}"
        );
        assert!(found.passed_over.is_empty(), "{source}\n{found:?}");
    }
}

#[test]
fn a_function_given_two_addresses_has_one_check_in_front_of_the_pages_at_both() {
    let source = app(&arrow(), "register('/api');\nregister('/v1');\n");
    assert_eq!(
        all(&found(&[("app.js", &source)])),
        ["/api: /api/notes /api/mine /v1/notes /v1/mine", "/api/mine"]
    );
    // One that the code does not say, first or last, takes nothing from the one it does.
    for after in [
        "register('/api');\nregister(process.env.BASE);\n",
        "register(process.env.BASE);\nregister('/api');\n",
    ] {
        let source = app(&arrow(), after);
        let found = found(&[("app.js", &source)]);
        assert_eq!(
            all(&found),
            ["/api: /api/notes /api/mine", "/api/mine"],
            "{after}"
        );
        assert!(found.passed_over.is_empty(), "{after}{found:?}");
    }
}

/// The routes run where the function is called, though it stands further up.
#[test]
fn what_a_function_writes_comes_where_it_is_called() {
    let source = "const app = express();\n\
        const guard = (base) => { app.use(base, requireAuth); };\n\
        app.get('/api/early', early);\n\
        guard('/api');\n\
        app.get('/api/late', late);\n";
    assert_eq!(all(&found(&[("app.js", source)])), ["/api: /api/late"]);
}

/// Each is built to be read as an address the code does not say.
#[test]
fn an_address_that_was_not_handed_over_is_not_made_up() {
    let other = ("config.js", "const base = '/wrong';\n");
    let changed = format!("const register = (base) => {{\n  base = base + '/v2';\n{ROUTES}}};\n");
    let taken_apart = format!("const register = ({{ base }}) => {{\n{ROUTES}}};\n");
    let itself = format!("const register = (base) => {{\n{ROUTES}  register(base);\n}};\n");
    for (register, after) in [
        // Another file gives its own `base` a value.
        (arrow(), ""),
        (arrow(), "register(config.base());\n"),
        (arrow(), "register(...['/api']);\n"),
        // Which of them is the second cannot be told.
        (
            arrow().replace("(base)", "(first, base)"),
            "register(...some, '/api');\n",
        ),
        // Neither is known.
        (arrow(), "register(config.a());\nregister(config.b());\n"),
        (arrow(), "bases.forEach(register);\n"),
        // The list, or the function, is another by then.
        (
            arrow(),
            "let bases = ['/api'];\nbases = more();\nbases.forEach(register);\n",
        ),
        (
            arrow().replace("const", "let"),
            "register = other;\nregister('/api');\n",
        ),
        (changed, "register('/api');\n"),
        (taken_apart, "register('/api');\n"),
        (itself, ""),
    ] {
        let source = app(&register, after);
        let found = found(&[("app.js", &source), other]);
        assert!(found.checks.is_empty(), "{source}\n{found:?}");
        let why: Vec<Why> = found.passed_over.iter().map(|p| p.why).collect();
        assert_eq!(
            why,
            [Why::AddressNotKnown, Why::AddressNotKnown],
            "{source}"
        );
    }
}

#[test]
fn a_helper_called_many_times_and_a_function_that_calls_itself_come_to_an_end() {
    let mut after = String::new();
    for n in 0..2000 {
        after.push_str(&format!("register('/a{n}');\n"));
    }
    let many = app(&arrow(), &after);
    assert!(found(&[("app.js", &many)]).checks.is_empty());
    let itself =
        format!("const register = (base) => {{\n{ROUTES}  if (more) register(base + '/x');\n}};\n");
    let itself = app(&itself, "register('/api');\n");
    assert_eq!(
        all(&found(&[("app.js", &itself)])),
        ["/api: /api/notes /api/mine", "/api/mine"]
    );
}

#[test]
fn a_check_that_leads_nowhere_is_said_once_however_often_it_is_run() {
    let source = "const app = express();\n\
        const register = (base) => {\n  app.get(base + 'notes', requireAuth, notes);\n};\n\
        register('a');\nregister('b');\n";
    let found = found(&[("app.js", source)]);
    assert!(found.checks.is_empty(), "{found:?}");
    assert_eq!(found.on_no_page.len(), 1, "{found:?}");
}

#[test]
fn a_page_at_two_addresses_that_are_not_known_is_said_once() {
    let source = "const app = express();\nconst notes = Router();\n\
        notes.get('/n', requireAuth, n);\n\
        app.use(config.onePath, notes);\napp.use(config.otherPath, notes);\n";
    let found = found(&[("app.js", source)]);
    let why: Vec<Why> = found.passed_over.iter().map(|p| p.why).collect();
    assert_eq!(why, [Why::AddressNotKnown], "{found:?}");
}

#[test]
fn a_check_with_a_name_of_its_own_is_found_by_its_looks() {
    let source = "const app = express();\n\
        app.get('/dav', authLimiter, caldavAuth, dav);\n\
        app.use('/in', authenticatedApiLimiter, apiKeyAuth, rest);\n\
        app.get('/in/a', a);\n\
        app.get('/new', isNotAuthenticated, fresh);\n\
        app.get('/google', passport.authenticate('google'), done);\n\
        app.get('/whoami', limit, checkUserAuth);\n";
    let found = found(&[("app.js", source)]);
    assert_eq!(all(&found), ["/in: /in/a", "/dav"]);
    assert_eq!(found.checks[1].written[0].what, "caldavAuth");
    assert!(found.on_no_page.is_empty(), "{found:?}");
}

/// A router called `userAuth` holds the pages of a sign-in, and guards none.
#[test]
fn a_router_with_such_a_name_is_still_a_router() {
    let given = [
        (
            "app.js",
            "const app = express();\napp.use('/auth', require('./auth'));\nconst userAuth = require('./auth');\napp.use('/u', userAuth);\napp.get('/u/after', after);\n",
        ),
        (
            "auth.js",
            "const router = express.Router();\nrouter.get('/me', requireAuth, me);\nmodule.exports = router;\n",
        ),
    ];
    assert_eq!(all(&found(&given)), ["/auth/me"]);
}

#[test]
fn a_group_at_two_addresses_is_named_by_the_one_with_a_page_to_ask_for() {
    let source = "const app = express();\n\
        const marks = Router();\n\
        marks.use(requireAuth);\n\
        marks.get('/', list);\n\
        app.use('/notes/:id/marks', marks);\n\
        app.use('/marks', marks);\n";
    let given = [("app.js", source)];
    assert_eq!(all(&found(&given)), ["/marks: /marks"]);
    // With a note named, the first has one too.
    assert_eq!(
        all(&found_with(&given, &["/notes/7"])),
        ["/notes/:id/marks: /notes/7/marks /marks"]
    );
}
