//! Every page about a record is listed for the question of ADR-196, whether or not a sign-in check was seen on it: one with
//! none at all is the likeliest to be open.

use super::{in_files, records::Record};

fn about(file: &str, source: &str, lines: &[&str]) -> Vec<String> {
    let records: Vec<Record> = lines.iter().map(|l| Record::read(l).unwrap()).collect();
    let files = [(file.to_owned(), source.to_owned())];
    let found = in_files(&files, &records);
    assert!(
        found.checks.iter().all(|c| !c.written.is_empty()),
        "a page with no check is nothing to take out: {found:?}"
    );
    found.about_records.into_iter().map(|p| p.address).collect()
}

#[test]
fn flask() {
    let source = "\
@app.route('/note/<int:id>')
@login_required
def note(id):
    pass


@app.route('/note/<int:id>/raw')
def raw(id):
    pass


@app.route('/note/<int:id>/edit', methods=['POST'])
def edit(id):
    pass


@app.route('/about')
def about():
    pass
";
    assert_eq!(
        about("app.py", source, &["/note/1"]),
        ["/note/1", "/note/1/raw"]
    );
    assert!(about("app.py", source, &[]).is_empty());
}

#[test]
fn django() {
    let urls = "urlpatterns = [path('note/<int:id>/', views.note), path('note/<int:id>/raw/', views.raw)]\n";
    assert_eq!(
        about("urls.py", urls, &["/note/1/"]),
        ["/note/1/", "/note/1/raw/"]
    );
}

#[test]
fn express() {
    let source = "\
const app = require('express')();
app.get('/open/:id', open);
app.use(requireAuth);
app.get('/note/:id', show);
app.get('/note/:id/raw', requireAuth, raw);
app.delete('/note/:id', remove);
";
    assert_eq!(
        about("app.js", source, &["/note/1", "/open/1"]),
        ["/open/1", "/note/1", "/note/1/raw"]
    );
}
