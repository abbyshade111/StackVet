//! Pages about one record, found with a record to ask for and without (backlog 1089, ADR-192).

use super::records::Record;
use super::{Found, Why, in_files};

const APP: &str = "\
@app.route('/topic/<int:id>')
@login_required
def topic(id):
    pass


@app.route('/topic/<int:id>/edit')
@login_required
def edit(id):
    pass


@app.route('/post/<int:id>/raw')
@login_required
def raw(id):
    pass


@app.route('/post/<int:id>/delete', methods=['POST'])
@login_required
def delete(id):
    pass


@app.route('/hide')
@app.route('/post/<int:id>/hide')
@login_required
def hide(id=None):
    pass


@app.route('/topic/<int:id>/up')
@app.route('/topic/<int:id>/<slug>/up')
@login_required
def up(id, slug=''):
    pass
";

fn found(records: &[&str]) -> Found {
    let records: Vec<Record> = records.iter().map(|r| Record::read(r).unwrap()).collect();
    in_files(&[("app.py".to_owned(), APP.to_owned())], &records)
}

fn asked(found: &Found) -> Vec<(&str, Option<&str>)> {
    found
        .checks
        .iter()
        .map(|c| (c.address.as_str(), c.made_up.as_deref()))
        .collect()
}

#[test]
fn one_line_fills_in_every_page_that_begins_the_same_way() {
    let found = found(&["/topic/1"]);
    assert_eq!(
        asked(&found),
        [
            ("/topic/1", Some("/topic/987654")),
            ("/topic/1/edit", Some("/topic/987654/edit")),
            ("/hide", None),
            // Its other address leads to the same check, and is not tried or listed.
            ("/topic/1/up", Some("/topic/987654/up")),
        ]
    );
    assert_eq!(found.kinds_unnamed, ["/post/<int:id>"]);
    assert!(found.records_unused.is_empty());
    let whys: Vec<(&str, Why)> = found
        .passed_over
        .iter()
        .map(|p| (p.path.as_str(), p.why))
        .collect();
    assert_eq!(
        whys,
        [
            ("/post/<int:id>/raw", Why::PartToFillIn),
            ("/post/<int:id>/delete", Why::OnlyChanges),
        ]
    );
}

#[test]
fn with_no_line_each_kind_is_named_once_and_a_line_no_page_begins_like_is_named() {
    let none = found(&[]);
    assert_eq!(asked(&none), [("/hide", None)]);
    assert_eq!(
        none.kinds_unnamed,
        ["/topic/<int:id>", "/post/<int:id>"],
        "the last page has two addresses and one check, so one line does for it"
    );
    let wrong = found(&["/topics/1", "/post/2"]);
    assert_eq!(wrong.records_unused, ["/topics/1"]);
    assert_eq!(
        asked(&wrong),
        [("/post/2/raw", Some("/post/987654/raw")), ("/hide", None)]
    );
}
