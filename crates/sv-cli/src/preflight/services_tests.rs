//! ADR-177: the preflight names the dependency file that says which database the app may need, and how to ask for one.

use super::*;

/// What the preflight says of an app with these files and this under `[stack.run]`.
fn said(run: &str, files: &[(&str, &str)]) -> Vec<String> {
    let dir = sv_frameworks::scratch::Scratch::new("preflight-services");
    for (file, text) in files {
        let at = dir.path().join(file);
        std::fs::create_dir_all(at.parent().expect("a parent")).expect("its folder");
        std::fs::write(at, text).expect("the file");
    }
    let text = format!(
        "manifest-version = 1\n[app]\nname = \"x\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\nstart = \"x\"\n{run}"
    );
    let manifest = Manifest::parse(&text, std::path::Path::new("stackvet.toml")).expect("it reads");
    items(&manifest, &Listing::of(dir.path()))
        .iter()
        .map(|item| {
            assert_eq!((item.topic, item.answer), ("services", Answer::Look));
            format!("{:?}", item.says)
        })
        .collect()
}

#[test]
fn each_way_a_dependency_file_names_one_is_said_with_what_to_write() {
    for (file, text, library, service) in [
        (
            "requirements.txt",
            "flask==3.0\npsycopg[binary]==3.2\n",
            "psycopg",
            "postgres",
        ),
        (
            "requirements-prod.txt",
            "asyncpg==0.30\n",
            "asyncpg",
            "postgres",
        ),
        (
            "package.json",
            "{\"dependencies\": {\"pg\": \"^8\"}}",
            "pg",
            "postgres",
        ),
        (
            "go.mod",
            "require github.com/lib/pq v1.10.9\n",
            "pq",
            "postgres",
        ),
        (
            "prisma/schema.prisma",
            "provider = \"postgresql\"\n",
            "postgresql",
            "postgres",
        ),
        (
            "package.json",
            "{\"dependencies\": {\"ioredis\": \"5\"}}",
            "ioredis",
            "redis",
        ),
        // Names in Python's list are written with capitals or without.
        ("requirements.txt", "PyMySQL==1.1\n", "pymysql", "mysql"),
        (
            "package.json",
            "{\"dependencies\": {\"mysql2\": \"^3\"}}",
            "mysql2",
            "mysql",
        ),
        (
            "go.mod",
            "require github.com/go-sql-driver/mysql v1.9.0\n",
            "mysql",
            "mysql",
        ),
        (
            "package.json",
            "{\"dependencies\": {\"mongoose\": \"^8\"}}",
            "mongoose",
            "mongodb",
        ),
        (
            "go.mod",
            "require go.mongodb.org/mongo-driver v1.17.0\n",
            "mongodb",
            "mongodb",
        ),
    ] {
        let found = said("", &[(file, text)]);
        assert_eq!(found.len(), 1, "{file}: {found:?}");
        for part in [
            format!("`{file}` names `{library}`"),
            format!("`services = [\\\"{service}\\\"]` under `[stack.run]`"),
        ] {
            assert!(found[0].contains(&part), "missing {part} in {found:?}");
        }
    }
}

#[test]
fn nothing_is_said_of_one_already_asked_for_or_not_needed() {
    let both = [("requirements.txt", "psycopg==3.2\nredis==5.0\n")];
    assert_eq!(said("", &both).len(), 2, "the setup: both are found");
    let left = said("services = [\"postgres\"]\n", &both);
    assert!(left.len() == 1 && left[0].contains("Redis"), "{left:?}");
    assert!(said("services = [\"redis\", \"postgres\"]\n", &both).is_empty());
    for (file, text) in [
        (
            "requirements.txt",
            "flask==3.0\npgpy==0.6\nredistribute==1\n",
        ),
        (
            "package.json",
            "{\"dependencies\": {\"@neondatabase/serverless\": \"1\"}}",
        ),
        ("README.md", "Uses redis and postgres.\n"),
        ("tests/requirements.txt", "redis==5.0\n"),
        // A database made for tests alone, a host's own service, and a word of something else.
        (
            "package.json",
            "{\"dependencies\": {\"mongodb-memory-server\": \"10\", \"@planetscale/database\": \"1\"}}",
        ),
        ("requirements.txt", "motor-control==1.0\nmotor==3.6\n"),
    ] {
        assert!(said("", &[(file, text)]).is_empty(), "{file}");
    }
}

#[test]
fn a_name_sv_cannot_start_is_said_before_the_run_stops_on_it() {
    let found = said("services = [\"mariadb\"]\n", &[]);
    assert!(
        found.len() == 1
            && found[0]
                .contains("can start `postgres`, `pgvector`, `redis`, `mysql`, and `mongodb`"),
        "{found:?}"
    );
}

#[test]
fn an_app_for_mariadb_is_told_that_mysql_stands_in_for_it() {
    let found = said(
        "",
        &[("package.json", "{\"dependencies\": {\"mariadb\": \"3\"}}")],
    );
    assert!(
        found.len() == 1
            && found[0].contains("`services = [\\\"mysql\\\"]`")
            && found[0].contains("MySQL stands in for MariaDB here."),
        "{found:?}"
    );
    let plain = said(
        "",
        &[("package.json", "{\"dependencies\": {\"mysql2\": \"3\"}}")],
    );
    assert!(
        plain.len() == 1 && !plain[0].contains("MariaDB"),
        "{plain:?}"
    );
}

#[test]
fn an_app_for_pgvector_is_told_of_it_and_not_of_postgresql_as_well() {
    let files = [("requirements.txt", "psycopg==3.2\npgvector==0.4\n")];
    let found = said("", &files);
    assert!(
        found.len() == 1
            && found[0].contains("names `pgvector`")
            && found[0].contains("`services = [\\\"pgvector\\\"]`")
            && !found[0].contains("takes the place"),
        "{found:?}"
    );
    let named = said("services = [\"postgres\"]\n", &files);
    assert!(
        named.len() == 1 && named[0].contains("It takes the place of `postgres` there."),
        "{named:?}"
    );
    assert!(said("services = [\"pgvector\"]\n", &files).is_empty());
}
