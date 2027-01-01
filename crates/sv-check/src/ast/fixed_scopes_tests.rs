//! Backlog 1088: what is found out about a name in its own function is found out once. A test of a deeply nested file
//! failed when the computer was busy, since one line of 900 joined names took `sv` half its time limit. The same names
//! inside a function took longer still, names built from one another longer than anyone would wait, and a list grown
//! with itself ended `sv` with no report at all.

use super::*;
use std::path::PathBuf;

fn built_by_hand(source: &str) -> Vec<usize> {
    let rules = AstRules::load(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/ast-rules.json"),
    )
    .expect("rules load");
    scan_file(&rules, "python", "app.py", source)
        .into_iter()
        .filter(|f| f.rule_id == "ast.sql-built-by-hand")
        .map(|f| f.location.line)
        .collect()
}

/// The same, given a minute, which is dozens of times what it takes and nothing beside what it once took.
fn built_by_hand_in_time(source: String) -> Vec<usize> {
    let (say, hear) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .stack_size(sv_frameworks::deep_stack::SIZE)
        .spawn(move || say.send(built_by_hand(&source)))
        .expect("a thread starts");
    hear.recv_timeout(std::time::Duration::from_secs(60))
        .expect("it was read within a minute")
}

#[test]
fn a_list_grown_with_itself_ends_and_is_not_taken_for_fixed_text() {
    let list = |grown: &str| {
        format!("def f(db):\n    x = [\"a\"]\n{grown}    db.execute(\"select \" + \",\".join(x))\n")
    };
    assert_eq!(
        built_by_hand(&list("    x.append(\"b\")\n")),
        Vec::<usize>::new()
    );
    assert_eq!(
        built_by_hand(&list("    x.append(\",\".join(x))\n")),
        vec![4]
    );
    // Two lists, each grown with the other.
    let each = "    y = [\"b\"]\n    x.append(\",\".join(y))\n";
    assert_eq!(built_by_hand(&list(each)), Vec::<usize>::new());
    assert_eq!(
        built_by_hand(&list(&format!("{each}    y.append(\",\".join(x))\n"))),
        vec![6]
    );
}

#[test]
fn many_names_joined_in_a_function_and_names_made_of_names_are_read_in_time() {
    let joined = |name: &str, times: usize| vec![name; times].join(" + ");
    let in_function = |first: &str| {
        format!(
            "def f(q, db):\n    a = {first}\n    db.execute({})\n",
            joined("a", 900)
        )
    };
    assert_eq!(
        built_by_hand_in_time(in_function("\"k\"")),
        Vec::<usize>::new()
    );
    assert_eq!(built_by_hand_in_time(in_function("q")), vec![3]);

    let grown = |first: &str| {
        let lines: String = (1..7)
            .map(|i| format!("    a{i} = {}\n", joined(&format!("a{}", i - 1), 30)))
            .collect();
        format!("def f(q, db):\n    a0 = {first}\n{lines}    db.execute(\"select \" + a6)\n")
    };
    assert_eq!(built_by_hand_in_time(grown("\"k\"")), Vec::<usize>::new());
    assert_eq!(built_by_hand_in_time(grown("q")), vec![9]);
}

/// An answer kept for one use of a name is given only where it is as true.
#[test]
fn what_is_kept_of_a_name_is_kept_to_its_function_its_place_and_what_the_file_holds() {
    // The same name in two functions, and in one inside another.
    let two = "def f(db):\n    a = \"k\"\n    db.execute(\"select \" + a)\n\n\
               def g(q, db):\n    a = q\n    db.execute(\"select \" + a)\n\n";
    assert_eq!(built_by_hand(two), vec![7]);
    let inside = "def g(q, db):\n    a = q\n    def h():\n        a = \"k\"\n        \
                  db.execute(\"select \" + a)\n    db.execute(\"select \" + a)\n";
    assert_eq!(built_by_hand(inside), vec![6]);
    // A guard speaks for what comes after it, and not for what comes before.
    let guarded = "def f(a, db):\n    db.execute(\"select \" + a)\n    \
                   if a not in (\"x\", \"y\"):\n        return None\n    db.execute(\"select \" + a)\n";
    assert_eq!(built_by_hand(guarded), vec![2]);
    // `a` is first asked about for `c`, before the table it is looked up in is found to be fixed.
    let later = "def g(q, db):\n    a = table[q]\n    c = a + \"x\"\n    db.execute(\"select \" + a)\n    \
                 return c\ntable = {\"p\": \"q\"}\n";
    assert_eq!(built_by_hand(later), Vec::<usize>::new());
}

#[test]
fn the_function_found_is_the_one_that_climbing_from_the_name_comes_to() {
    let source = "x = 1\ndef a(p=x):\n    y = lambda q: q + x\n    class C(x):\n        z = x\n        \
                  def m(self):\n            return x\n        w = x\n    def b(): return x\n    return x\nx\n\
                  async def c():\n    return [x for x in x]\nx\n";
    let mut parser = Parser::new();
    parser
        .set_language(&grammar("python").expect("Python is read"))
        .expect("its grammar is ours");
    let tree = parser.parse(source, None).expect("it parses");
    assert!(!tree.root_node().has_error(), "the setup: it is Python");
    fn climbed(node: tree_sitter::Node) -> Option<tree_sitter::Node> {
        let mut current = node.parent()?;
        loop {
            match current.kind() {
                "function_definition" => return Some(current),
                "lambda" | "class_definition" | "module" => return None,
                _ => current = current.parent()?,
            }
        }
    }
    let mut names = Vec::new();
    fixed::identifiers_named(tree.root_node(), "x", source.as_bytes(), &mut names);
    let scopes = fixed::Scopes::of(tree.root_node());
    let found: Vec<_> = names
        .iter()
        .map(|name| {
            scopes
                .function_around(*name)
                .map(|at| scopes.node(at).start_position().row)
        })
        .collect();
    let by_climbing: Vec<_> = names
        .iter()
        .map(|name| climbed(*name).map(|f| f.start_position().row))
        .collect();
    assert_eq!(found, by_climbing);
    let each: std::collections::BTreeSet<_> = found.iter().copied().collect();
    assert_eq!(
        each,
        [None, Some(1), Some(5), Some(8), Some(11)].into(),
        "the setup: a name in every kind of place"
    );
}
