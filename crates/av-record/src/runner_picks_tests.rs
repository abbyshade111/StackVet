//! Which test commands name the tests to run (backlog 1084). The lines of pytest, unittest, Go, jest, mocha, Vitest, and
//! npm were each run on 31 December 2026, and ran fewer tests than the project has exactly where this says so. The
//! others are from each runner's own pages.

use crate::aside::Aside;
use crate::ran_in::Start;
use std::path::Path;

fn names_some(command: &str) -> bool {
    assert!(
        crate::hook_record::runs_tests(command),
        "the setup: {command} is a test run"
    );
    let app = Path::new("/work/app");
    let start = Start {
        folder: app,
        home: None,
    };
    Aside::of_command(command, app, &start).names_tests
}

fn wrong(commands: &[&str], must: bool) -> Vec<String> {
    commands
        .iter()
        .filter(|command| names_some(command) != must)
        .map(|command| (*command).to_owned())
        .collect()
}

#[test]
fn a_command_that_names_its_tests_is_noticed() {
    let some = [
        "pytest -k one",
        "pytest -kone",
        "pytest -qk one",
        "pytest -m 'not slow'",
        "pytest tests/test_one.py",
        "pytest -q tests/unit",
        "pytest tests/test_a.py::test_one",
        "pytest --deselect tests/test_a.py::test_one",
        "pytest --ignore=tests/unit",
        "pytest --lf",
        "pytest --some-plugin-s-option tests/test_one.py",
        "pytest /work/app/tests/test_one.py",
        "python3 -m pytest -k one",
        "coverage run -m pytest -k one",
        "python -m coverage run -m pytest tests/test_one.py",
        "uv run pytest -k one",
        "python -m unittest tests.test_a",
        "python -m unittest tests/test_a.py",
        "python -m unittest -k test_a",
        "python -m unittest discover -k test_a",
        "python manage.py test shop",
        "./manage.py test --tag fast",
        "cargo test one_name",
        "cargo test -- one_name",
        "cargo test -- --skip slow",
        "cargo test --lib",
        "cargo test -p sv-core",
        "cargo test --test one 2>&1",
        "cargo nextest run -E 'test(one)'",
        "cargo nextest run one_name",
        "go test ./sub",
        "go test ./sub/...",
        "go test -run A ./...",
        "go test -run=A ./...",
        "npx jest a.test.js",
        "npx jest --coverage a.test.js",
        "npx jest -t one",
        "npx jest --testPathPattern sub",
        "npx mocha test/a.js",
        "npx mocha -g one",
        "npx vitest run a",
        "npx vitest run -t one",
        "npx vitest related src/a.ts --run",
        "npm test a.test.js",
        "npm test -- a.test.js",
        "npm test -- -t one",
        "npm run test:unit -- -t one",
        "npm test -w web",
        "npm test --workspace=web",
        "yarn test a.test.js",
        "yarn jest a.test.js",
        "pnpm vitest run a",
        "yarn mocha -g one",
        "bun test a.test.ts",
        "npx playwright test -g one",
        "npx cypress run --spec cypress/e2e/a.cy.js",
        "node --test a.test.js",
        "deno test --filter one",
        "bundle exec rspec spec/models/a_spec.rb:12",
        "rspec -e one",
        "rails test test/models/a_test.rb",
        "rake test TEST=test/a_test.rb",
        "vendor/bin/phpunit --filter one",
        "php artisan test tests/Unit",
        "composer test -- --filter one",
        "ctest -R one",
        "mvn test -Dtest=OneTest",
        "mvn -pl web test",
        "./gradlew test --tests One",
        "dotnet test --filter One",
        "dotnet test web/Web.csproj",
        "mix test test/a_test.exs:3",
        "swift test --filter One",
        "flutter test test/a_test.dart",
        "pytest > out.txt tests/test_one.py",
        // Each names some.
        "pytest tests/test_a.py && pytest tests/test_b.py",
    ];
    assert_eq!(wrong(&some, true), [""; 0]);
}

#[test]
fn a_command_that_names_none_is_passed_over_in_silence() {
    let all = [
        "pytest",
        "pytest tests",
        "pytest ./tests/ -v",
        "pytest /work/app/tests",
        "pytest -n 4",
        "pytest -n auto -p no:cacheprovider -o x=y -r a",
        "pytest --tb short --maxfail 1 --durations 10",
        "pytest --cov src/shop --cov-report term",
        "pytest --some-plugin-s-option out/report",
        "pytest -q 2>&1",
        "pytest -q > out/test.log",
        "pytest $FILES",
        "pytest tests tests/test_one.py",
        "python3 -m pytest -q",
        "python -m unittest",
        "python -m unittest discover -s tests -p 'test_*.py'",
        "python -m unittest discover tests",
        "python manage.py test --settings shop.settings --parallel 4",
        "cargo test",
        "cargo test --workspace --all-features --release",
        "cargo test --manifest-path web/Cargo.toml -j 2",
        "cargo test -- --test-threads 1 --nocapture",
        "cargo nextest run --workspace",
        "go test",
        "go test ./...",
        "go test -race -count 1 -timeout 60s ./...",
        "go test ./... -args one",
        "npx jest",
        "npx jest --maxWorkers 2 -w 2 --bail 3",
        "npx jest --config config/jest.test.config.js",
        "npx mocha -t 5000 -R dot 'test/**/*.js'",
        "npx mocha --require ./test/setup.js",
        "npx vitest run",
        "npx vitest --config vitest.test.config.ts",
        "npm test",
        "npm run test",
        "npm test -- --coverage -t 5000",
        "npm test --workspaces",
        "yarn run test --ci",
        "bun test",
        "npx playwright test --workers 2",
        "npx cypress run --browser chrome",
        "node --test",
        "rspec",
        "bundle exec rspec spec --format documentation",
        "rails test -e test",
        "rake test",
        "vendor/bin/phpunit -c phpunit.xml",
        "ctest --test-dir build -V -j 4",
        "mvn -q test",
        "./gradlew clean test",
        "dotnet test App.sln -c Release",
        "mix test --seed 0",
        "swift test",
        "make test",
        "tox -e py312",
        // One of them ran them all.
        "pytest tests/test_a.py && pytest",
        "pytest; pytest -k one",
    ];
    assert_eq!(wrong(&all, false), [""; 0]);
}
