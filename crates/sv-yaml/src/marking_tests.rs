//! `parse_marking_aliases` (backlog 0750): an alias, a merge key's alias, or a tag stands as unread where it is, never
//! followed; an anchor only names its value, which is read as written; and `parse` still refuses the whole file.

use super::*;

const COMPOSE: &str = "x-agent: &agent\n  NODE_ENV: production\nservices:\n  web:\n    image: web\n    environment:\n      <<: *agent\n  worker:\n    image: worker\n    networks:\n      default:\n        aliases: &names\n          - one\n  plain:\n    image: plain\n    user: app\n";

#[test]
fn an_alias_or_a_merge_key_is_unread_where_it_stands_and_an_anchor_is_read() {
    let v = parse_marking_aliases(COMPOSE).expect("read, not refused");
    let services = v.get("services").unwrap();
    assert!(
        services.get("web").unwrap().has_unread(),
        "the merge key's alias was not marked"
    );
    assert!(matches!(
        services
            .get("web")
            .unwrap()
            .get("environment")
            .unwrap()
            .get("<<"),
        Some(Value::Unread(7))
    ));
    // The anchor named a list, which is read as written.
    let worker = services.get("worker").unwrap();
    assert!(!worker.has_unread(), "an anchor was marked: {worker:?}");
    assert_eq!(
        worker
            .get("networks")
            .unwrap()
            .get("default")
            .unwrap()
            .get("aliases")
            .unwrap()
            .line(),
        Some(13)
    );
    assert!(!services.get("plain").unwrap().has_unread());
    // The block the anchor is on is read too.
    assert_eq!(
        v.get("x-agent").unwrap().get("NODE_ENV").unwrap().text(),
        Some("production")
    );
}

#[test]
fn a_tag_is_unread_never_read_as_its_text() {
    let v = parse_marking_aliases("services:\n  web:\n    image: !custom web\n").unwrap();
    let image = v
        .get("services")
        .unwrap()
        .get("web")
        .unwrap()
        .get("image")
        .unwrap();
    assert!(matches!(image, Value::Unread(3)), "{image:?}");
    assert_eq!(image.text(), None, "an unread value has no text to read as");
}

#[test]
fn parse_still_refuses_the_whole_file() {
    let why = parse(COMPOSE).unwrap_err();
    assert!(why.contains("anchor, alias, or tag"), "{why}");
}

/// `[Ref: Image]` is a list of one mapping, as CloudFormation's templates write it (backlog 1036).
#[test]
fn a_pair_in_a_list_on_one_line_is_a_mapping_of_one() {
    let read = parse("a: [Ref: Image, plain, b: ]\n").expect("read, not refused");
    let Some(Value::Seq(items)) = read.get("a") else {
        panic!("not a list: {read:?}");
    };
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].get("Ref").and_then(Value::text), Some("Image"));
    assert_eq!(items[1].text(), Some("plain"));
    assert!(matches!(items[2].get("b"), Some(Value::Null)));
}
