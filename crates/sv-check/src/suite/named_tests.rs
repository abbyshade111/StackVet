//! The names nine runners really gave tests like these, run on 1 January 2027, and names that are near one and are not.

use super::{Fared, InTheReport, Name, of_line, on_line, stem};
use crate::junit::TestCase;

fn case(classname: &str, name: &str, passed: bool) -> TestCase {
    TestCase {
        name: name.to_owned(),
        classname: classname.to_owned(),
        passed,
        skipped: !passed,
    }
}

fn fared(names: &[Name], cases: &[TestCase]) -> Fared {
    InTheReport {
        names: names.to_vec(),
        ..InTheReport::default()
    }
    .fared(cases)
}

/// The names of the test that the one line of `code` holding `marked` belongs to.
fn names(code: &str, marked: &str) -> Vec<Name> {
    let lines: Vec<&str> = code.lines().collect();
    let at: Vec<usize> = (0..lines.len())
        .filter(|n| lines[*n].contains(marked))
        .collect();
    assert_eq!(at.len(), 1, "the setup: one line holds {marked}: {code}");
    of_line(&lines, at[0])
}

const PYTHON: &str = "import pytest\n# covers V1.2.1\ndef test_comment_above(): pass\n\n@pytest.mark.parametrize('v', ['a', 'b'])\ndef test_V1_2_2_param(v): pass\n\nclass TestV1_2_3:\n    def test_inside(self): pass\n\nclass T(unittest.TestCase):\n    # covers V1.3.1\n    @unittest.skipIf(False, 'no')\n    def test_two_above(self): pass\n\n    def test_doc(self):\n        \"\"\"V1.2.4 in the docstring\"\"\"\n        if True:\n            pass  # V1.3.2\n";
const JS: &str = "describe('V1.2.1 group', () => {\n  it('binds', () => {});\n  it(\"V1.2.2 says \\\"no\\\"\", () => {});\n  // covers V1.3.1\n  it('comment above', () => {});\n});\nit.each([1, 2])('V1.2.4 each %i', () => {});\n";
const RUBY: &str = "RSpec.describe \"Search\" do\n  it \"V1.2.1 binds\" do\n  end\n  context \"when V1.2.2 empty\" do\n    it \"works\" do end\n  end\nend\n";
const RAILS: &str = "class SearchTest < ActiveSupport::TestCase\n  test \"V1.2.1 binds a value\" do\n    assert true\n  end\n  def test_V1_2_2_x; assert true; end\nend\n";
const PHP: &str = "final class ATest extends TestCase {\n  public function testV1_2_1_binds(): void { }\n  #[DataProvider('vals')]\n  // covers V1.2.2\n  public function test_each(int $x): void { }\n}\n";
const JAVA: &str = "class V1_2_5Test {\n  @Test void V1_2_1_binds() {}\n  @Test @DisplayName(\"V1.2.2 says it\") void named() {}\n  @DisplayName(\"V1.2.4 says more\")\n  @Test\n  void other() {}\n  @ParameterizedTest @ValueSource(strings={\"a\",\"b\"}) void V1_2_3_each(String s) {}\n}\n";
const GO: &str = "func TestV1_2_1(t *testing.T) {\n\tt.Run(\"V1.2.2 empty value\", func(t *testing.T) {})\n}\nfunc (s *Suite) TestV1_2_3() {}\n";
const CSHARP: &str =
    "public class SearchTests {\n    [Fact]\n    public async Task V1_2_1_binds() { }\n}\n";
const KOTLIN: &str = "class SearchTest {\n    @Test\n    fun `V1.2.1 binds its value`() { }\n}\n";

#[test]
fn a_test_is_found_under_the_name_its_runner_really_gave_it() {
    for (code, marked, classname, name) in [
        (PYTHON, "V1.2.1", "test_a", "test_comment_above"),
        (PYTHON, "V1_2_2", "test_a", "test_V1_2_2_param[a]"),
        (PYTHON, "V1_2_3", "test_a.TestV1_2_3", "test_inside"),
        (PYTHON, "V1.3.1", "test_a.T", "test_two_above"),
        (PYTHON, "V1.2.4", "test_a.T", "test_doc"),
        (PYTHON, "V1.3.2", "test_a.T", "test_doc"),
        // jest, Vitest, and `node --test` in TAP.
        (JS, "V1.2.1", "", "V1.2.1 group binds"),
        (JS, "V1.2.1", "a.test.js", "V1.2.1 group > binds"),
        (JS, "V1.2.1", "", "V1.2.1 group"),
        (JS, "V1.2.2", "", "V1.2.1 group V1.2.2 says \"no\""),
        (JS, "V1.3.1", "", "V1.2.1 group comment above"),
        (JS, "V1.2.4", "", " V1.2.4 each 1"),
        (RUBY, "V1.2.1", "a_spec", "Search V1.2.1 binds"),
        (RUBY, "V1.2.2", "a_spec", "Search when V1.2.2 empty works"),
        (RAILS, "V1.2.1", "SearchTest", "test_V1.2.1_binds_a_value"),
        (RAILS, "V1_2_2", "SearchTest", "test_V1_2_2_x"),
        (PHP, "V1_2_1", "ATest", "testV1_2_1_binds"),
        (PHP, "V1.2.2", "ATest", "test_each with data set \"one\""),
        (PHP, "V1.2.2", "ATest", "test_each with data set #0"),
        // Surefire, and then Gradle, whose names here are from its documents: it could not be run.
        (JAVA, "V1_2_1", "V1_2_5Test", "V1_2_1_binds"),
        (JAVA, "V1_2_1", "V1_2_5Test", "V1_2_1_binds()"),
        (JAVA, "V1.2.2", "V1_2_5Test", "named"),
        (JAVA, "V1.2.2", "V1_2_5Test", "V1.2.2 says it"),
        (JAVA, "V1.2.4", "V1_2_5Test", "other"),
        (JAVA, "V1.2.4", "V1_2_5Test", "V1.2.4 says more"),
        (JAVA, "V1_2_3", "V1_2_5Test", "V1_2_3_each(String)[1]"),
        (JAVA, "V1_2_5", "V1_2_5Test", "other"),
        (GO, "V1_2_1", "", "TestV1_2_1"),
        (GO, "V1_2_1", "", "TestV1_2_1/V1.2.2_empty_value"),
        (GO, "V1.2.2", "", "TestV1_2_1/V1.2.2_empty_value"),
        (GO, "V1_2_3", "", "TestSuite/TestV1_2_3"),
        (
            CSHARP,
            "V1_2_1",
            "SearchTests",
            "App.SearchTests.V1_2_1_binds",
        ),
        (KOTLIN, "V1.2.1", "SearchTest", "V1.2.1 binds its value()"),
    ] {
        let names = names(code, marked);
        let passed = case(classname, name, true);
        assert_eq!(
            fared(&names, std::slice::from_ref(&passed)),
            Fared::Passed,
            "{marked} as {name}: {names:?}"
        );
        let skipped = case(classname, name, false);
        assert_eq!(
            fared(&names, &[passed, skipped]),
            Fared::DidNotPass,
            "{marked} as {name}: {names:?}"
        );
    }
}

/// Each was made to look like the test and is another one.
#[test]
fn a_name_near_a_test_s_own_is_not_it() {
    for (code, marked, classname, name) in [
        (PYTHON, "V1_2_2", "test_a", "test_V1_2_2_param_more"),
        (PYTHON, "V1_2_2", "test_a", "other_test_V1_2_2_param"),
        // The id of the requirement in another test's name is not this test.
        (PYTHON, "V1.2.1", "test_a", "test_V1_2_1_other"),
        (PYTHON, "V1_2_3", "test_a.TestV1_2_3More", "test_inside"),
        (PYTHON, "V1_2_3", "TestV1_2_3.test_a", "test_inside"),
        (JS, "V1.2.1", "", "V1.2.1 groups binds"),
        (JS, "V1.2.4", "", "V1.2.41 each 1"),
        (RAILS, "V1.2.1", "", "test_V1.2.1_binds_a_value_twice"),
        (GO, "V1.2.2", "", "TestV1_2_1"),
        (JAVA, "V1.2.2", "V1_2_5Test", "V1.2.4 says more"),
    ] {
        let names = names(code, marked);
        assert!(!names.is_empty(), "the setup: {marked} has a name");
        assert_eq!(
            fared(&names, &[case(classname, name, true)]),
            Fared::NotNamed,
            "{marked} as {name}: {names:?}"
        );
    }
}

#[test]
fn a_line_that_belongs_to_no_test_has_no_name() {
    for (code, marked) in [
        // At the top of the file, over nothing.
        (
            "# covers V1.2.1\n\nimport os\n\ndef test_x(): pass\n",
            "V1.2.1",
        ),
        // Inside the list a later test is run over, and not in the test before it.
        (
            "def test_x():\n    pass\n\n@pytest.mark.parametrize('v', [\n    'V1.2.1',\n])\ndef test_y(v): pass\n",
            "V1.2.1",
        ),
        ("x = 'V1.2.1'\n", "V1.2.1"),
        // Words that only read like a declaration.
        ("\"\"\"V1.2.1 must void tokens\"\"\"\n", "V1.2.1"),
        // A title that is all filled in, and one cut in the middle of an id.
        ("it(`${name} V1.2.1`, () => {})\n", "V1.2.1"),
        ("it.each([1])('V1.2.1%s x', () => {})\n", "V1.2.1"),
        ("it.each([1])('V1.2%s handles V1.2.1', f)\n", "V1.2.1"),
        // What stands before the filled-in part is how many tests may begin.
        ("it.each([1])('handles %s for V1.2.1', f)\n", "V1.2.1"),
    ] {
        assert_eq!(names(code, marked), [], "{code}");
    }
}

#[test]
fn the_name_on_a_line_of_its_own() {
    for (line, expected) in [
        ("def test_V1_2_4_search(self):", Some("test_V1_2_4_search")),
        ("func TestV1_2_4(t *testing.T) {", Some("TestV1_2_4")),
        ("    fn test_v1_2_4() {", Some("test_v1_2_4")),
        (
            "public void testSearchIsBound() {",
            Some("testSearchIsBound"),
        ),
        (
            "it('binds its parameters', () => {",
            Some("binds its parameters"),
        ),
        ("test(\"binds\", async () => {", Some("binds")),
        ("await t.test('binds', async () => {", Some("binds")),
        ("Deno.test(\"binds\", () => {", Some("binds")),
        ("it('binds', function named() {", Some("binds")),
        ("# covers V1.2.4", None),
        ("assert response.status == 200", None),
    ] {
        let names = on_line(line);
        let text = names.first().map(|name| match name {
            Name::Function(text) | Name::Title { text, .. } | Name::Class(text) => text.as_str(),
        });
        assert_eq!(text, expected, "{line}");
    }
}

/// A group named for a requirement whose tests did not all run is not a pass, in what `node --test` writes: it calls the
/// group `ok` either way.
#[test]
fn a_group_in_tap_is_as_good_as_the_tests_in_it() {
    let names = names(JS, "V1.2.1");
    for (inside, came_out) in [
        (
            "ok 1 - binds # SKIP\n    ok 2 - more # SKIP",
            Fared::DidNotPass,
        ),
        ("ok 1 - binds\n    ok 2 - more # SKIP", Fared::DidNotPass),
        ("ok 1 - binds\n    ok 2 - more", Fared::Passed),
    ] {
        let tap = format!(
            "TAP version 13\nok 1 - before # SKIP\n    {inside}\n    1..2\nok 2 - V1.2.1 group\n1..2\n"
        );
        let cases = crate::test_report::parse(&tap).unwrap();
        assert_eq!(fared(&names, &cases), came_out, "{tap}{cases:?}");
    }
}

/// Made to fool it: a test that never ran has the name of one in another file that did, and each names a requirement.
#[test]
fn a_test_does_not_pass_by_one_of_the_same_name_in_another_file() {
    let in_file = |file: &str| InTheReport {
        names: vec![Name::Function("test_works".to_owned())],
        stem: stem(file).to_owned(),
        stems: std::sync::Arc::new(
            ["test_main", "test_other", "test"]
                .map(str::to_owned)
                .into(),
        ),
    };
    for classname in [
        "tests.test_main",
        "tests.test_main.TestA",
        "tests/test_main.py",
    ] {
        let ran = [case(classname, "test_works", true)];
        assert_eq!(
            in_file("tests/test_main.py").fared(&ran),
            Fared::Passed,
            "{classname}"
        );
        assert_eq!(
            in_file("tests/test_other.py").fared(&ran),
            Fared::NotNamed,
            "{classname}"
        );
    }
    // No file of the app in the class: nothing says whose it is, and `node --test` always writes `test`.
    for classname in ["", "test", "SearchTests"] {
        assert_eq!(
            in_file("tests/test_other.py").fared(&[case(classname, "test_works", true)]),
            Fared::Passed,
            "{classname}"
        );
    }
}

/// A note beside a test and over none is of the group they are both in, and not of the test before it.
#[test]
fn a_note_after_a_test_is_not_that_test_s() {
    let code = "describe('notes', () => {\n  it('one', () => {});\n  // V1.2.1 is for later\n\n  const x = 1;\n});\n";
    let found = names(code, "V1.2.1");
    assert_eq!(
        found,
        [Name::Title {
            text: "notes".to_owned(),
            whole: true
        }]
    );
}
