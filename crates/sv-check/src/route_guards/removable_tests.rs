//! Which sign-in checks are found, what a file is without one, and what is passed over.

use super::{Found, Why, in_files};

fn files(given: &[(&str, &str)]) -> Vec<(String, String)> {
    given
        .iter()
        .map(|(file, source)| ((*file).to_owned(), (*source).to_owned()))
        .collect()
}

fn addresses(found: &Found) -> Vec<&str> {
    found.checks.iter().map(|c| c.address.as_str()).collect()
}

/// The one file `address`'s check is in, without it.
fn without(given: &[(&str, &str)], address: &str) -> String {
    let given = files(given);
    let found = in_files(&given, &[]);
    let check = found
        .checks
        .iter()
        .find(|c| c.address == address)
        .unwrap_or_else(|| panic!("no check for {address}: {found:?}"));
    let read = |name: &str| {
        given
            .iter()
            .find(|(f, _)| f == name)
            .map(|(_, s)| s.clone())
    };
    let out = check.taken_out(&read).expect("it comes out");
    assert_eq!(out.len(), 1, "{out:?}");
    out.into_values().next().unwrap()
}

#[test]
fn a_flask_decorator_comes_out_as_its_line_and_nothing_else_changes() {
    let app = "@app.route(\"/notes\")\n@auth.login_required  # signed in\n@cached\ndef notes():\n    return \"x\"\n\n\n@app.route(\"/open\")\ndef open_():\n    return \"login_required\"\n";
    assert_eq!(
        without(&[("app.py", app)], "/notes"),
        app.replace("@auth.login_required  # signed in\n", "")
    );
    assert_eq!(
        addresses(&in_files(&files(&[("app.py", app)]), &[])),
        ["/notes"]
    );
}

#[test]
fn windows_line_endings_and_words_that_are_not_ascii_are_kept() {
    let app = "# café ☕\r\n@app.get('/notes')\r\n@login_required()\r\ndef notes():\r\n    return 'é'\r\n";
    assert_eq!(
        without(&[("app.py", app)], "/notes"),
        app.replace("@login_required()\r\n", "")
    );
}

#[test]
fn a_blueprints_prefix_is_part_of_the_address_and_what_registers_it_wins() {
    let notes = "bp = Blueprint('notes', __name__, url_prefix='/old')\n\n\n@bp.route('/list')\n@login_required\ndef list_():\n    return ''\n";
    let own = files(&[("app/notes.py", notes)]);
    assert_eq!(addresses(&in_files(&own, &[])), ["/old/list"]);
    let app = "app.register_blueprint(notes.bp, url_prefix='/new')\napp.register_blueprint(other.bp, url_prefix='/other')\n";
    let both = files(&[("app/__init__.py", app), ("app/notes.py", notes)]);
    assert_eq!(addresses(&in_files(&both, &[])), ["/new/list"]);
}

#[test]
fn a_django_view_is_found_through_the_files_that_include_its_urls() {
    let root = "urlpatterns = [path('team/', include(('notes.urls', 'notes')))]\n";
    let urls = "urlpatterns = [path('all/', views.all_notes), path('mine/', views.Mine.as_view()), path('free/', views.free)]\n";
    let views = "@login_required\ndef all_notes(request):\n    pass\n\n\nclass Mine(LoginRequiredMixin, ListView):\n    pass\n\n\ndef free(request):\n    pass\n";
    let given = [
        ("site/urls.py", root),
        ("notes/urls.py", urls),
        ("notes/views.py", views),
    ];
    assert_eq!(
        addresses(&in_files(&files(&given), &[])),
        ["/team/all/", "/team/mine/"]
    );
    assert_eq!(
        without(&given, "/team/all/"),
        views.replacen("@login_required\n", "", 1)
    );
    let found = in_files(&files(&given), &[]);
    let at = &found.checks[1].written[0];
    assert_eq!(
        (at.what.as_str(), at.file.as_str(), at.line),
        ("LoginRequiredMixin", "notes/views.py", 6)
    );
    assert_eq!(
        without(&given, "/team/mine/"),
        views.replace("LoginRequiredMixin, ", "")
    );
}

#[test]
fn urls_that_include_each_other_do_not_go_around_for_ever() {
    let given = files(&[
        ("a/urls.py", "u = [path('a/', include('b.urls'))]\n"),
        (
            "b/urls.py",
            "u = [path('b/', include('a.urls')), path('x/', login_required(v.x))]\n",
        ),
    ]);
    assert_eq!(in_files(&given, &[]).checks.len(), 1);
}

#[test]
fn a_mixin_comes_out_wherever_it_is_among_the_classes() {
    let urls = "u = [path('x/', views.X.as_view())]\n";
    for (before, after) in [
        (
            "class X(A, LoginRequiredMixin):\n    pass\n",
            "class X(A):\n    pass\n",
        ),
        (
            "class X(LoginRequiredMixin):\n    pass\n",
            "class X():\n    pass\n",
        ),
        (
            "class X(A, mixins.LoginRequiredMixin, B):\n    pass\n",
            "class X(A, B):\n    pass\n",
        ),
        (
            "@method_decorator(login_required, name='dispatch')\nclass X(A):\n    pass\n",
            "class X(A):\n    pass\n",
        ),
    ] {
        assert_eq!(
            without(&[("urls.py", urls), ("views.py", before)], "/x/"),
            after
        );
    }
}

#[test]
fn a_check_wrapped_around_a_view_in_urls_leaves_the_view() {
    let urls =
        "u = [path('x/', login_required(views.X.as_view(a=1), login_url='/in/'), name='x')]\n";
    assert_eq!(
        without(
            &[("urls.py", urls), ("views.py", "class X(A):\n    pass\n")],
            "/x/"
        ),
        "u = [path('x/', views.X.as_view(a=1), name='x')]\n"
    );
}

#[test]
fn a_page_a_plain_get_cannot_ask_for_is_passed_over_with_the_reason() {
    let app = "@app.route('/notes/<int:n>')\n@login_required\ndef a(n):\n    pass\n\n\n@app.post('/add')\n@login_required\ndef b():\n    pass\n";
    let found = in_files(&files(&[("app.py", app)]), &[]);
    assert!(found.checks.is_empty(), "{found:?}");
    let why: Vec<Why> = found.passed_over.iter().map(|p| p.why).collect();
    assert_eq!(why, [Why::PartToFillIn, Why::OnlyChanges]);
}

#[test]
fn of_two_views_with_one_name_the_one_beside_the_urls_is_meant_and_otherwise_neither() {
    let view = "@login_required\ndef index(request):\n    pass\n";
    let urls = "u = [path('x/', views.index)]\n";
    let near = in_files(
        &files(&[
            ("a/urls.py", urls),
            ("a/views.py", view),
            ("b/views.py", view),
        ]),
        &[],
    );
    assert_eq!(near.checks[0].edits[0].file, "a/views.py");
    let far = in_files(
        &files(&[
            ("site/urls.py", urls),
            ("a/views.py", view),
            ("b/views.py", view),
        ]),
        &[],
    );
    assert!(far.checks.is_empty());
    assert_eq!(far.passed_over[0].why, Why::NotCleanly);
}

#[test]
fn what_only_looks_like_a_sign_in_check_is_left_alone() {
    let app = "# @login_required\n@app.route('/a')\n@login_not_required\ndef a():\n    '''\n    @login_required\n    '''\n\n\n@app.route('/b')\n@admin_required\ndef b():\n    login_required\n\n\n@login_required\ndef helper():\n    pass\n";
    let found = in_files(&files(&[("app.py", app)]), &[]);
    assert!(found.checks.is_empty() && found.passed_over.is_empty());
    // The one real check is on something that is no page, and is said to be. None of the look-alikes is.
    let lines: Vec<usize> = found.on_no_page.iter().map(|w| w.line).collect();
    assert_eq!(lines, [16]);
}

#[test]
fn a_view_with_two_addresses_is_tried_once() {
    let app = "@app.route('/')\n@app.route('/home')\n@login_required\ndef home():\n    pass\n";
    assert_eq!(addresses(&in_files(&files(&[("app.py", app)]), &[])), ["/"]);
}

#[test]
fn a_file_that_has_changed_since_is_left_as_it_is() {
    let given = files(&[(
        "app.py",
        "@app.route('/a')\n@login_required\ndef a():\n    pass\n",
    )]);
    let found = in_files(&given, &[]);
    assert!(
        found.checks[0]
            .taken_out(&|_| Some(given[0].1.clone()))
            .is_some()
    );
    assert!(
        found.checks[0]
            .taken_out(&|_| Some(format!("#\n{}", given[0].1)))
            .is_none()
    );
    // Still Python, of the same length, with something else where the check was.
    let other = given[0].1.replace("@login_required", "@keep_this_one_");
    assert_eq!(other.len(), given[0].1.len(), "the setup: as long");
    assert!(
        found.checks[0]
            .taken_out(&|_| Some(other.clone()))
            .is_none()
    );
    assert!(found.checks[0].taken_out(&|_| None).is_none());
}
