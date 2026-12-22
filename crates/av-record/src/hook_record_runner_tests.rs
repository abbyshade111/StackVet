//! A test runner counts only when it is the command itself (backlog 0845): installing one, searching for one, or
//! asking one its version is not a test run, so a claim that the tests pass is not backed up by it.

use crate::hook_record::runs_tests;

#[test]
fn a_runner_that_is_the_command_counts() {
    for yes in [
        "pytest",
        "pytest -q tests/",
        "py.test",
        "python -m pytest -x",
        "python3 -B -m pytest",
        "py -m pytest",
        "python -m unittest discover",
        "python manage.py test",
        "./manage.py test app",
        "cd app && pytest -q",
        "cd app; npm test",
        "CI=1 npm test",
        "env CI=1 pytest",
        "npm t",
        "npm run test -- --watch=false",
        "yarn test",
        "yarn run test",
        "yarn jest",
        "pnpm test",
        "pnpm exec vitest run",
        "npx jest",
        "npx vitest run",
        "bun test",
        "./node_modules/.bin/jest --ci",
        "uv run pytest",
        "poetry run pytest -q",
        "bundle exec rspec",
        "./vendor/bin/phpunit",
        "cargo test -p x",
        "go test ./...",
        "dotnet test",
        "time pytest",
        "pytest -q 2>&1 | tail -20",
    ] {
        assert!(runs_tests(yes), "should count as a test run: {yes}");
    }
}

#[test]
fn naming_a_runner_without_running_the_tests_does_not_count() {
    for no in [
        "pip install pytest",
        "pip install pytest-cov",
        "python -m pip install pytest",
        "uv add --dev pytest",
        "poetry add pytest",
        "npm i -D vitest",
        "npm install --save-dev jest",
        "yarn add -D jest",
        "pnpm add -D vitest",
        "cargo install cargo-nextest",
        "grep -rn pytest .",
        "rg jest package.json",
        "cat pytest.ini",
        "which pytest",
        "echo pytest",
        "echo 'run the tests with npm test'",
        "pytest --version",
        "pytest -V",
        "pytest --help",
        "pytest --collect-only -q",
        "jest --listTests",
        "cargo test -- --list",
        "npx jest --version",
        "python -m pytest --version",
        "git commit -m 'pytest'",
        "ls tests",
        "npm install",
    ] {
        assert!(!runs_tests(no), "should not count as a test run: {no}");
    }
}
