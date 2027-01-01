//! Backlog 0887: Next.js, SvelteKit, and Remix, whose routes are the names of files.

use super::read_all;
use crate::test_support::scratch;

/// Each route read from an app of these files, as `METHOD path file:line [guards]`.
fn routes(files: &[(&str, &str)]) -> Vec<String> {
    let root = scratch("");
    for (name, source) in files {
        let at = root.path().join(name);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, source).unwrap();
    }
    let listing = sv_scan::files::Listing::of(root.path());
    assert_eq!(
        listing.app_files().count(),
        files.len(),
        "every file is read"
    );
    read_all(&listing)
        .iter()
        .map(|r| {
            format!(
                "{} {} {}:{} [{}]",
                r.method,
                r.path,
                r.file,
                r.line,
                r.guards.join(", ")
            )
        })
        .collect()
}

const NEXT: (&str, &str) = ("package.json", r#"{"dependencies":{"next":"16.0.0"}}"#);
const KIT: (&str, &str) = (
    "package.json",
    r#"{"devDependencies":{"@sveltejs/kit":"2.0.0"}}"#,
);
const REMIX: (&str, &str) = (
    "package.json",
    r#"{"dependencies":{"@remix-run/node":"2.0.0"}}"#,
);
const PAGE: &str = "import x from 'x'\nexport default function Page() { return null }\n";

#[test]
fn next_reads_its_app_folder() {
    let handler = "\
import { getServerSession } from 'next-auth'
export async function GET(request) {
  const session = await getServerSession()
}
export const POST = async () => {}
// requireAdmin() used to be here
function helper() {}
";
    assert_eq!(
        routes(&[
            NEXT,
            ("app/page.tsx", PAGE),
            ("app/layout.tsx", PAGE),
            ("app/(shop)/notes/[id]/page.tsx", PAGE),
            ("app/@side/notes/page.jsx", PAGE),
            ("app/_lib/page.tsx", PAGE),
            ("app/(a)b/page.tsx", PAGE),
            ("app/feed/(..)photo/page.tsx", PAGE),
            ("app/api/notes/route.ts", handler),
            (
                "app/api/auth/[...nextauth]/route.js",
                "export { handler as GET, handler as POST }\n"
            ),
            (
                "app/api/two/route.js",
                "export const { GET, DELETE: x } = handlers\n"
            ),
        ]),
        [
            "GET /(a)b app/(a)b/page.tsx:2 []",
            "GET /notes/[id] app/(shop)/notes/[id]/page.tsx:2 []",
            "GET /notes app/@side/notes/page.jsx:2 []",
            "GET /api/auth/[...nextauth] app/api/auth/[...nextauth]/route.js:1 []",
            "POST /api/auth/[...nextauth] app/api/auth/[...nextauth]/route.js:1 []",
            "GET /api/notes app/api/notes/route.ts:2 [in the file: getServerSession()]",
            "POST /api/notes app/api/notes/route.ts:5 [in the file: getServerSession()]",
            "GET /api/two app/api/two/route.js:1 []",
            "DELETE /api/two app/api/two/route.js:1 []",
            "GET / app/page.tsx:2 []",
        ]
    );
}

#[test]
fn next_reads_its_pages_folder_and_one_under_src() {
    assert_eq!(
        routes(&[
            NEXT,
            ("src/pages/index.tsx", PAGE),
            ("src/pages/_app.tsx", PAGE),
            ("src/pages/404.tsx", PAGE),
            ("src/pages/notes/index.tsx", PAGE),
            ("src/pages/notes/reindex.tsx", PAGE),
            (
                "src/pages/api/notes/[id].ts",
                "export default requireAuth(handler)\n"
            ),
            ("src/pages/styles.css", "a {}\n"),
        ]),
        [
            "ANY /api/notes/[id] src/pages/api/notes/[id].ts:1 [in the file: requireAuth()]",
            "GET / src/pages/index.tsx:2 []",
            "GET /notes src/pages/notes/index.tsx:2 []",
            "GET /notes/reindex src/pages/notes/reindex.tsx:2 []",
        ]
    );
}

#[test]
fn sveltekit_reads_its_routes() {
    assert_eq!(
        routes(&[
            KIT,
            ("src/routes/+page.svelte", "<h1>hi</h1>\n"),
            ("src/routes/+layout.svelte", "<slot />\n"),
            (
                "src/routes/(app)/notes/[id=integer]/+page@.svelte",
                "<p />\n"
            ),
            (
                "src/routes/(app)/notes/[id=integer]/+page.server.ts",
                "export const load = () => {}\nexport const actions = {}\n"
            ),
            (
                "src/routes/about/+page.server.ts",
                "export const load = () => {}\n"
            ),
            (
                "src/routes/api/[[lang]]/+server.ts",
                "export const GET = () => requireUser(event)\nexport const fallback = () => {}\n"
            ),
        ]),
        [
            "POST /notes/[id=integer] src/routes/(app)/notes/[id=integer]/+page.server.ts:2 []",
            "GET /notes/[id=integer] src/routes/(app)/notes/[id=integer]/+page@.svelte:1 []",
            "GET / src/routes/+page.svelte:1 []",
            "GET /api/[[lang]] src/routes/api/[[lang]]/+server.ts:1 [in the file: requireUser()]",
            "ANY /api/[[lang]] src/routes/api/[[lang]]/+server.ts:2 [in the file: requireUser()]",
        ]
    );
}

#[test]
fn remix_reads_its_flat_names() {
    let loader = "export async function loader({ request }) {\n  await requireUserId(request)\n}\n";
    assert_eq!(
        routes(&[
            REMIX,
            ("app/root.tsx", PAGE),
            ("app/routes/$.tsx", PAGE),
            ("app/routes/($lang).about.tsx", PAGE),
            ("app/routes/_index.tsx", PAGE),
            (
                "app/routes/_shop.notes.$id.tsx",
                "export const action = 1\nexport default Page\n"
            ),
            ("app/routes/notes_.$id.edit.tsx", loader),
            ("app/routes/robots[.txt].ts", loader),
            ("app/routes/teams/route.tsx", PAGE),
            ("app/routes/teams/list.tsx", PAGE),
        ]),
        [
            "GET /* app/routes/$.tsx:2 []",
            "GET /:lang?/about app/routes/($lang).about.tsx:2 []",
            "GET / app/routes/_index.tsx:2 []",
            "POST /notes/:id app/routes/_shop.notes.$id.tsx:1 []",
            "GET /notes/:id app/routes/_shop.notes.$id.tsx:2 []",
            "GET /notes/:id/edit app/routes/notes_.$id.edit.tsx:1 [in the file: requireUserId()]",
            "GET /robots.txt app/routes/robots[.txt].ts:1 [in the file: requireUserId()]",
            "GET /teams app/routes/teams/route.tsx:2 []",
        ]
    );
}

#[test]
fn react_router_is_read_by_file_only_when_the_app_asks_for_that() {
    let package = (
        "package.json",
        r#"{"devDependencies":{"@react-router/dev":"7.0.0"}}"#,
    );
    let page = ("app/routes/notes.tsx", PAGE);
    let flat = (
        "app/routes.ts",
        "import { flatRoutes } from '@react-router/fs-routes'\n",
    );
    let written = (
        "app/routes.ts",
        "export default [route('/n', 'routes/notes.tsx')]\n",
    );
    assert_eq!(
        routes(&[package, page, flat]),
        ["GET /notes app/routes/notes.tsx:2 []"]
    );
    assert!(routes(&[package, page, written]).is_empty());
}

#[test]
fn a_folder_of_that_name_without_the_framework_is_not_routes() {
    let plain = (
        "package.json",
        r#"{"dependencies":{"react":"19.0.0","nextra":"1.0.0"}}"#,
    );
    assert!(routes(&[plain, ("pages/home.tsx", PAGE), ("app/page.tsx", PAGE)]).is_empty());
    // Read beside its own package only, wherever that is, and not twice.
    let nested = ("web/package.json", NEXT.1);
    assert_eq!(
        routes(&[
            plain,
            nested,
            ("pages/home.tsx", PAGE),
            ("web/pages/home.tsx", PAGE)
        ]),
        ["GET /home web/pages/home.tsx:2 []"]
    );
    // A package file that cannot be read as one names nothing.
    assert!(routes(&[("package.json", "{"), ("pages/home.tsx", PAGE)]).is_empty());
}

/// Built from pieces, so that no scanner takes this file to hold a key.
fn key() -> String {
    format!("sk_{}_{}", "live", "4eC39HqLyjWDarjtT1zdp7dc")
}

#[test]
fn a_key_written_beside_a_route_or_in_its_address_is_cut_short_wherever_it_is_shown() {
    let key = key();
    let source = format!(
        "app.post('/hook/{key}', requireKey('{key}'), handler)\napp.get('/{key}/login', handler)\n"
    );
    let routes = super::in_source("javascript", "a.js", &source);
    assert_eq!(routes.len(), 2, "both are read");
    let way = crate::sign_in_paths::from_route(&routes[1]).expect("a way in");
    let shown = [
        format!("{:?}", super::table(routes.clone())),
        format!(
            "{:?}",
            crate::unasked_routes::compare(&routes, Some(Default::default()))
        ),
        way.what.to_string(),
    ];
    for text in shown {
        assert!(
            text.contains(&key[..4]),
            "the setup: it is there, cut: {text}"
        );
        assert!(!text.contains(&key[..12]), "{text}");
    }
    // Asked for by its whole address, it is known as asked for.
    let asked = crate::unasked_routes::Reached {
        method: "POST".to_owned(),
        path: format!("/hook/{key}"),
        status: 200,
    };
    assert_eq!(
        crate::unasked_routes::compare(
            &routes,
            Some(crate::unasked_routes::Shown {
                reached: &[asked],
                ..Default::default()
            })
        )
        .unasked,
        1
    );
}

#[test]
fn a_password_rails_is_given_beside_its_controller_is_cut_short() {
    let line = format!(
        "http_basic_authenticate_with name: \"dhh\", password: \"{}\"",
        "sekrit-word"
    );
    let shown = super::shown(&line);
    assert!(
        shown.starts_with("http_basic_authenticate_with name: \"dhh\""),
        "{shown}"
    );
    assert!(!shown.contains("sekrit-word"), "{shown}");
}
