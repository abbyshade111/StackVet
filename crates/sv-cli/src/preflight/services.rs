//! Whether the app's dependency files name a database `sv` can start and stackvet.toml does not ask for one (backlog 0889,
//! ADR-177): an app that needs a database to start stops without it, and everything about the running app is then not
//! assessed. Read from the text, like the rest of the preflight; it decides nothing.

use super::{Answer, Item, Listing, Manifest, app, sv};
use sv_run::services::{Service, asked_for, names_listed};

/// Where the common tools write what an app is built on, by the file's name.
const DEPENDENCY_FILES: &[&str] = &[
    "pyproject.toml",
    "pipfile",
    "package.json",
    "go.mod",
    "gemfile",
    "cargo.toml",
    "composer.json",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "schema.prisma",
];

/// The libraries that talk to each, as those files write them. One reached only through its host's own service
/// (`@neondatabase/serverless`) is left out: an ordinary PostgreSQL would not answer it.
fn libraries(service: Service) -> &'static [&'static str] {
    match service {
        Service::Postgres => &[
            "psycopg",
            "psycopg2",
            "psycopg2-binary",
            "asyncpg",
            "pg",
            "postgres",
            "postgresql",
            "pgx",
            "pq",
        ],
        Service::Pgvector => &["pgvector", "pgvector-go"],
        Service::Redis => &["redis", "ioredis", "aioredis", "go-redis"],
        Service::Mysql => &[
            "mysql",
            "mysql2",
            "mysqlclient",
            "pymysql",
            "aiomysql",
            "asyncmy",
            "mysql-connector-python",
            "mysql-connector-j",
            "mariadb",
            "mariadb-java-client",
        ],
        // `motor` is left out: it is a word of other things too.
        Service::Mongodb => &[
            "mongodb",
            "mongoose",
            "pymongo",
            "mongoengine",
            "beanie",
            "mongoid",
            "spring-boot-starter-data-mongodb",
        ],
    }
}

/// Every dependency file of the app's own, as `(file, text)`. Read here rather than from `Source`, which leaves out every
/// `.txt` file as prose, and Python's list is one.
fn dependency_files(listing: &Listing) -> Vec<(String, String)> {
    listing
        .app_files()
        .filter(|entry| {
            let name = entry.file_name().to_lowercase();
            let is_one = DEPENDENCY_FILES.contains(&name.as_str())
                || (name.starts_with("requirements")
                    && (name.ends_with(".txt") || name.ends_with(".in")));
            is_one && !sv_scan::files::is_test_path(&entry.relative)
        })
        .filter_map(|entry| Some((entry.relative.clone(), entry.read_text().ok()?)))
        .collect()
}

/// The first of `files` that names a library for `service`, and the library.
fn named_in(service: Service, files: &[(String, String)]) -> Option<(&str, &'static str)> {
    files.iter().find_map(|(file, text)| {
        let found = text
            .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '@')))
            .find_map(|word| {
                libraries(service)
                    .iter()
                    .find(|l| l.eq_ignore_ascii_case(word))
            })?;
        Some((file.as_str(), *found))
    })
}

/// The preflight's word on the databases the app may need, one for each that `services` leaves out.
pub(super) fn items(manifest: &Manifest, listing: &Listing) -> Vec<Item> {
    let asked = match asked_for(&manifest.stack.run.services) {
        Ok(asked) => asked,
        Err(_) => {
            return vec![Item::new(
                "services",
                Answer::Look,
                [
                    vec![sv(
                        "`services` under `[stack.run]` names something `sv` cannot start, so `sv run` will stop there. It can start ",
                    )],
                    names_listed().parts().to_vec(),
                    vec![sv(".")],
                ]
                .concat(),
            )];
        }
    };
    let files = dependency_files(listing);
    let needed: Vec<_> = Service::ALL
        .into_iter()
        .filter(|service| !asked.iter().any(|had| had.serves_as(*service)))
        .filter_map(|service| Some((service, named_in(service, &files)?)))
        .collect();
    needed
        .iter()
        // An app that needs pgvector needs PostgreSQL too, and the one is both: only it is named.
        .filter(|(service, _)| {
            !needed
                .iter()
                .any(|(other, _)| other != service && other.serves_as(*service))
        })
        .map(|(service, (file, library))| {
            // MariaDB is not on the list: an app written for it is served by MySQL, which it grew out of.
            let instead = if library.starts_with("mariadb") {
                " MySQL stands in for MariaDB here."
            } else if *service == Service::Pgvector && asked.contains(&Service::Postgres) {
                " It takes the place of `postgres` there."
            } else {
                ""
            };
            Item::new(
                "services",
                Answer::Look,
                vec![
                    sv("`"),
                    app(*file),
                    sv("` names `"),
                    sv(library),
                    sv("`, so the app may need "),
                    sv(service.shown()),
                    sv(" to start, and there is none where `sv` runs it. If it does, write `services = [\""),
                    sv(service.name()),
                    sv("\"]` under `[stack.run]`: `sv` starts an empty one beside the app and gives the app its address."),
                    sv(instead),
                ],
            )
        })
        .collect()
}

#[cfg(test)]
#[path = "services_tests.rs"]
mod tests;
