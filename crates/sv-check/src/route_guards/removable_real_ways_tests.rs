//! Ways of writing pages and sign-in checks that public apps use, and the first trial by hand had none of (backlog 1074).
//! Every app here was written for these tests.

use super::{Found, Why, in_files};

fn found(given: &[(&str, &str)]) -> Found {
    let files: Vec<(String, String)> = given
        .iter()
        .map(|(file, source)| ((*file).to_owned(), (*source).to_owned()))
        .collect();
    in_files(&files, &[])
}

fn addresses(found: &Found) -> Vec<&str> {
    found.checks.iter().map(|c| c.address.as_str()).collect()
}

/// The file the check on `address` is in, without it.
fn without(given: &[(&str, &str)], address: &str) -> String {
    let found = found(given);
    let check = found
        .checks
        .iter()
        .find(|c| c.address == address)
        .unwrap_or_else(|| panic!("no check for {address}: {found:?}"));
    let read = |name: &str| {
        given
            .iter()
            .find(|(f, _)| *f == name)
            .map(|(_, s)| (*s).to_owned())
    };
    let out = check.taken_out(&read).expect("it comes out");
    assert_eq!(out.len(), 1, "{out:?}");
    out.into_values().next().unwrap()
}

const PAGE: &str = "@shelf.route('/books')\n@login_required\ndef books():\n    return ''\n";

/// `PAGE`, with `import` before it.
fn page(import: &str) -> String {
    format!("{import}\n\n\n{PAGE}")
}

#[test]
fn a_blueprint_made_in_another_file_keeps_its_prefix() {
    let made = "shelf = Blueprint('shelf', __name__, url_prefix='/library')\n";
    for (import, made_in) in [
        ("from app.library.base import shelf", "app/library/base.py"),
        ("from .base import shelf", "app/library/base.py"),
        ("from ..base import shelf", "app/base.py"),
        ("from . import shelf", "app/library/__init__.py"),
        (
            "from app.library import shelf",
            "src/app/library/__init__.py",
        ),
    ] {
        let page = page(import);
        let written_in = if made_in.starts_with("src/") {
            "src/app/library/pages.py"
        } else {
            "app/library/pages.py"
        };
        let found = found(&[(made_in, made), (written_in, &page)]);
        assert_eq!(addresses(&found), ["/library/books"], "{import}");
    }
}

#[test]
fn a_blueprint_is_followed_through_a_new_name_and_a_file_that_passes_it_on() {
    let given = [
        (
            "app/base.py",
            "bp = Blueprint('shelf', __name__, url_prefix='/library')\n",
        ),
        ("app/__init__.py", "from .base import bp as passed_on\n"),
        ("app/pages.py", &page("from app import passed_on as shelf")),
        // Another with the first one's name, which is not the one meant.
        (
            "other/base.py",
            "bp = Blueprint('other', __name__, url_prefix='/other')\n",
        ),
    ];
    assert_eq!(addresses(&found(&given)), ["/library/books"]);
}

#[test]
fn each_blueprint_registered_under_a_name_of_its_own_gets_its_own_prefix() {
    let app = "def create_app():\n    from app.auth import bp as auth_bp\n    app.register_blueprint(auth_bp, url_prefix='/auth')\n    from app.shop import bp\n    app.register_blueprint(bp, url_prefix='/shop')\n    from app.blog import bp\n    app.register_blueprint(bp, url_prefix='/blog')\n";
    let made = "bp = Blueprint('x', __name__)\n\n\n@bp.route('/mine')\n@login_required\ndef mine():\n    return ''\n";
    let found = found(&[
        ("app/__init__.py", app),
        ("app/auth.py", made),
        ("app/blog.py", made),
        ("app/shop.py", made),
    ]);
    assert_eq!(
        addresses(&found),
        ["/auth/mine", "/blog/mine", "/shop/mine"]
    );
}

#[test]
fn imports_that_go_around_end_and_a_module_that_could_be_two_is_neither() {
    let around = found(&[
        ("app/a.py", &page("from .b import shelf")),
        ("app/b.py", "from .a import shelf\n"),
    ]);
    assert_eq!(addresses(&around), ["/books"]);
    let made = |prefix| format!("shelf = Blueprint('s', __name__, url_prefix='/{prefix}')\n");
    let two = found(&[
        ("one/app/base.py", &made("one")),
        ("two/app/base.py", &made("two")),
        ("pages.py", &page("from app.base import shelf")),
    ]);
    assert_eq!(addresses(&two), ["/books"]);
}

#[test]
fn a_prefix_that_is_a_setting_is_read_when_it_has_one_value_and_said_not_known_otherwise() {
    let pages = "shelf = Blueprint('shelf', __name__)\n\n\n@shelf.route('/books')\n@login_required\ndef books():\n    return ''\n\n\napp.register_blueprint(shelf, url_prefix=app.config['SHELF_PREFIX'])\n";
    let one = "class Default:\n    SHELF_PREFIX = '/library'\n";
    assert_eq!(
        addresses(&found(&[("app/pages.py", pages), ("app/settings.py", one)])),
        ["/library/books"]
    );
    let another = "SHELF_PREFIX = '/elsewhere'\n";
    let worked_out = "SHELF_PREFIX = os.environ['P']\n";
    for others in [&[][..], &[one, another], &[one, worked_out]] {
        let names = ["app/first.py", "app/second.py"];
        let mut given = vec![("app/pages.py", pages)];
        given.extend(names.into_iter().zip(others.iter().copied()));
        let found = found(&given);
        assert!(found.checks.is_empty(), "{others:?}: {found:?}");
        assert_eq!(found.passed_over.len(), 1, "{others:?}");
        assert_eq!(found.passed_over[0].why, Why::AddressNotKnown);
        // Passed over with its reason, so not said a second time.
        assert!(found.on_no_page.is_empty(), "{found:?}");
    }
}

const CLASSES: &str = "class Books(MethodView):\n    decorators = [login_required]\n\n    def get(self):\n        return ''\n\n\nclass Lend(MethodView):\n    decorators = [login_required, limiter.limit('5/minute')]\n\n    def post(self):\n        return ''\n\n\nclass Free(MethodView):\n    decorators = [cached]\n\n    def get(self):\n        return ''\n";

#[test]
fn a_class_with_its_check_in_a_list_is_found_by_the_call_that_gives_it_an_address() {
    let calls = "bp = Blueprint('b', __name__, url_prefix='/library')\nbp.add_url_rule('/books', view_func=Books.as_view('books'))\nbp.add_url_rule('/lend', view_func=Lend.as_view('lend'))\nbp.add_url_rule('/free', view_func=Free.as_view('free'))\n";
    let app = format!("{CLASSES}\n\n{calls}");
    let given = [("app/books.py", app.as_str())];
    let found = found(&given);
    assert_eq!(addresses(&found), ["/library/books"]);
    assert_eq!(found.passed_over.len(), 1, "{found:?}");
    assert_eq!(found.passed_over[0].path, "/library/lend");
    assert_eq!(found.passed_over[0].why, Why::OnlyChanges);
    assert!(found.on_no_page.is_empty(), "{found:?}");
    assert_eq!(
        without(&given, "/library/books"),
        app.replacen("decorators = [login_required]", "decorators = []", 1)
    );
}

#[test]
fn a_check_leaves_the_others_in_its_list_wherever_it_is_among_them() {
    for (list, left) in [
        ("[login_required, slow]", "[slow]"),
        ("[slow, login_required]", "[slow]"),
        ("[slow, login_required, late]", "[slow, late]"),
    ] {
        let app = format!(
            "class Books(View):\n    decorators = {list}\n\n\napp.add_url_rule('/books', view_func=Books.as_view('b'))\n"
        );
        assert_eq!(
            without(&[("app.py", &app)], "/books"),
            app.replace(list, left),
            "{list}"
        );
    }
}

#[test]
fn a_helper_of_the_apps_own_given_the_blueprint_and_a_list_of_addresses_is_read() {
    let calls = "def load(app):\n    shelf = Blueprint('shelf', __name__)\n    attach(shelf, routes=['/books', '/all-books'], view_func=Books.as_view('books'))\n    attach(shelf, routes=['/lend'], view_func=Lend.as_view('lend'), methods=['GET', 'POST'])\n    app.register_blueprint(shelf, url_prefix='/library')\n";
    let found = found(&[("app/books.py", &format!("{CLASSES}\n\n{calls}"))]);
    // Two addresses are one check, tried at the first.
    assert_eq!(addresses(&found), ["/library/books", "/library/lend"]);
}

#[test]
fn a_function_wrapped_where_it_is_given_its_address_is_unwrapped() {
    let app = "def books():\n    return ''\n\n\napp.add_url_rule('/books', view_func=login_required(books))\napp.add_url_rule('/free', view_func=books)\n";
    let given = [("app.py", app)];
    assert_eq!(addresses(&found(&given)), ["/books"]);
    assert_eq!(
        without(&given, "/books"),
        app.replace("login_required(books)", "books")
    );
}

#[test]
fn a_check_no_page_leads_to_is_named_and_one_that_is_found_is_not() {
    let odd = "@register('books')\nclass Books(LoginRequiredMixin, View):\n    pass\n\n\nclass Lend:\n    decorators = [login_required]\n\n\nclass Shelf(View):\n    @login_required\n    def get(self):\n        return ''\n\n\n@app.route('/mine')\n@login_required\ndef mine():\n    return ''\n\n\n@app.route('/mine/<int:n>')\n@login_required\ndef one(n):\n    return ''\n";
    let found = found(&[("app.py", odd)]);
    assert_eq!(addresses(&found), ["/mine"]);
    let at: Vec<(&str, usize)> = found
        .on_no_page
        .iter()
        .map(|w| (w.what.as_str(), w.line))
        .collect();
    assert_eq!(
        at,
        [
            ("LoginRequiredMixin", 2),
            ("login_required", 7),
            ("login_required", 11)
        ]
    );
}

#[test]
fn a_check_on_one_of_two_views_with_one_name_is_passed_over_once() {
    let view = "class Books(LoginRequiredMixin, View):\n    pass\n";
    let found = found(&[
        (
            "site/urls.py",
            "urlpatterns = [path('books/', Books.as_view())]\n",
        ),
        ("a/views.py", view),
        ("b/views.py", view),
    ]);
    assert_eq!(found.passed_over.len(), 1, "{found:?}");
    assert_eq!(found.passed_over[0].why, Why::NotCleanly);
    assert!(found.on_no_page.is_empty(), "{found:?}");
}

#[test]
fn a_blueprints_first_page_keeps_the_slash_flask_gives_it() {
    for (prefix, path, address) in [
        ("/library", "/", "/library/"),
        ("/library/", "/books", "/library/books"),
        ("/", "/books", "/books"),
        ("", "/", "/"),
    ] {
        let app = format!(
            "shelf = Blueprint('s', __name__, url_prefix='{prefix}')\n\n\n@shelf.route('{path}')\n@login_required\ndef first():\n    return ''\n"
        );
        assert_eq!(
            addresses(&found(&[("app.py", &app)])),
            [address],
            "{prefix} {path}"
        );
    }
}

#[test]
fn a_route_written_as_nothing_at_all_is_not_read_and_its_check_is_named() {
    let app = "shelf = Blueprint('s', __name__, url_prefix='/library')\n\n\n@shelf.route('')\n@login_required\ndef first():\n    return ''\n";
    let found = found(&[("app.py", app)]);
    assert!(found.checks.is_empty(), "{found:?}");
    assert_eq!(found.on_no_page.len(), 1, "{found:?}");
}

/// A `urls.py` for the lists below, with `shelf` and `lend` behind a sign-in check in `views.py`.
const LIBRARY_VIEWS: &str = "@login_required\ndef shelf(request):\n    pass\n\n\n@login_required\ndef lend(request):\n    pass\n";

/// Every address with a check, tried or passed over, in the order the lines are written.
fn all_addresses(urls: &str, root: &str) -> Vec<String> {
    let found = found(&[
        ("library/urls.py", urls),
        ("library/views.py", LIBRARY_VIEWS),
        ("site/urls.py", root),
    ]);
    assert!(found.on_no_page.is_empty(), "{found:?}");
    let mut all: Vec<(usize, String)> = found
        .checks
        .iter()
        .map(|c| (c.line, c.address.clone()))
        .chain(found.passed_over.iter().map(|p| (p.line, p.path.clone())))
        .collect();
    all.sort();
    all.into_iter().map(|(_, address)| address).collect()
}

const ROOT: &str = "urlpatterns = [path('town/', include('library.urls'))]\n";

#[test]
fn a_list_of_addresses_included_by_its_name_keeps_what_comes_before_it() {
    for (urls, expected) in [
        // Made before it is included, as Python needs, with the other list in between.
        (
            "book_urls = [\n    path('shelf/', views.shelf),\n]\nother_urls = [\n    path('lend/', views.lend),\n]\nurlpatterns = [\n    path('books/', include(book_urls)),\n    path('others/', include((other_urls, 'others'))),\n]\n",
            ["/town/books/shelf/", "/town/others/lend/"],
        ),
        // One list inside another, and one page that is in no list with a name of its own.
        (
            "inner = [\n    path('shelf/', views.shelf),\n]\nouter = [path('inner/', include(inner))]\nurlpatterns = [\n    path('outer/', include(outer)),\n    path('lend/', views.lend),\n]\n",
            ["/town/outer/inner/shelf/", "/town/lend/"],
        ),
        // Added to `urlpatterns`, and not included: nothing comes before it but what comes before the file.
        (
            "more = [\n    path('shelf/', views.shelf),\n]\nurlpatterns = more + [\n    path('lend/', views.lend),\n]\n",
            ["/town/shelf/", "/town/lend/"],
        ),
        // Written out where it is included.
        (
            "urlpatterns = [\n    path('books/', include([\n        path('shelf/', views.shelf),\n        path('deep/', include([path('lend/', views.lend)])),\n    ])),\n]\n",
            ["/town/books/shelf/", "/town/books/deep/lend/"],
        ),
    ] {
        assert_eq!(all_addresses(urls, ROOT), expected, "{urls}");
    }
}

#[test]
fn a_page_in_a_list_whose_beginning_has_a_part_to_fill_in_is_passed_over_and_not_tried_without_it()
{
    let urls = "book_urls = [\n    path('shelf/', views.shelf),\n]\nurlpatterns = [\n    path('books/<int:n>/', include(book_urls)),\n    path('lend/', views.lend),\n]\n";
    let found = found(&[
        ("library/urls.py", urls),
        ("library/views.py", LIBRARY_VIEWS),
    ]);
    assert_eq!(addresses(&found), ["/lend/"]);
    assert_eq!(found.passed_over.len(), 1, "{found:?}");
    assert_eq!(found.passed_over[0].path, "/books/<int:n>/shelf/");
    assert_eq!(found.passed_over[0].why, Why::PartToFillIn);
}

#[test]
fn a_list_from_another_file_is_followed_and_one_of_the_same_name_is_not_taken_for_it() {
    let given = [
        (
            "site/urls.py",
            "from library.urls import book_urls as books\n\nurlpatterns = [path('town/', include(books))]\n",
        ),
        (
            "library/urls.py",
            "book_urls = [path('shelf/', views.shelf)]\n",
        ),
        ("library/views.py", LIBRARY_VIEWS),
        ("other/urls.py", "book_urls = [path('mine/', other.mine)]\n"),
        (
            "other/views.py",
            "@login_required\ndef mine(request):\n    pass\n",
        ),
    ];
    assert_eq!(addresses(&found(&given)), ["/town/shelf/", "/mine/"]);
}

#[test]
fn lists_that_include_each_other_do_not_go_around_for_ever() {
    let urls = "a = [\n    path('a/', include(b)),\n]\nb = [\n    path('b/', include(a)),\n    path('shelf/', views.shelf),\n    path('lend/', views.lend),\n]\n";
    let all = all_addresses(urls, "");
    assert_eq!(all.len(), 2, "{all:?}");
}

#[test]
fn a_django_view_that_only_takes_a_form_by_its_decorator_is_passed_over_for_that() {
    for (decorator, tried) in [
        ("@require_POST", false),
        ("@http.require_POST", false),
        ("@require_http_methods(['POST'])", false),
        ("@require_http_methods(('POST', 'PUT'))", false),
        ("@require_http_methods(['GET', 'POST'])", true),
        ("@require_http_methods(['get'])", true),
        // Which methods these are the line does not say, so the page is asked for.
        ("@require_http_methods(METHODS)", true),
        ("@require_http_methods([ONE])", true),
        ("@require_GET", true),
    ] {
        for order in [
            format!("{decorator}\n@login_required"),
            format!("@login_required\n{decorator}"),
        ] {
            let views = format!("{order}\ndef shelf(request):\n    pass\n");
            let found = found(&[
                (
                    "library/urls.py",
                    "urlpatterns = [path('shelf/', views.shelf)]\n",
                ),
                ("library/views.py", &views),
            ]);
            if tried {
                assert_eq!(addresses(&found), ["/shelf/"], "{order}");
            } else {
                assert!(found.checks.is_empty(), "{order}: {found:?}");
                assert_eq!(found.passed_over.len(), 1, "{order}");
                assert_eq!(found.passed_over[0].why, Why::OnlyChanges, "{order}");
            }
        }
    }
}
