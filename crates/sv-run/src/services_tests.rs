//! What a database beside the app is started with, what the app is told of it, and what `env` may cite (ADR-177).

use super::*;

fn started(service: Service) -> Started {
    Started {
        service,
        host: format!("sv-1-{}", service.name()),
        password: "0123abcd".to_owned(),
    }
}

fn both() -> Vec<Started> {
    Service::ALL.map(started).into()
}

#[test]
fn only_the_databases_on_the_list_are_started_each_once() {
    let names = |n: &[&str]| n.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    assert_eq!(asked_for(&[]), Ok(Vec::new()));
    assert_eq!(
        asked_for(&names(&["redis", "postgres", "redis"])),
        Ok(vec![Service::Postgres, Service::Redis])
    );
    // An image, an option of Docker's, and a name in another case are not names on the list.
    for other in [
        "mysql",
        "postgres:17",
        "evil/postgres",
        "--privileged",
        "Postgres",
        "",
    ] {
        assert_eq!(asked_for(&names(&["redis", other])), Err(other.to_owned()));
    }
}

/// The hardening every container shares is put on where each is started (`prepared`); this is what is each one's own.
#[test]
fn each_is_on_the_fenced_network_alone_keeps_nothing_and_does_not_run_as_root() {
    for database in both() {
        let (args, secrets) = database.start_args("the-net");
        let after = |flag: &str| {
            args.iter()
                .zip(args.iter().skip(1))
                .filter(|(a, _)| *a == flag)
                .map(|(_, b)| b.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(after("--network"), ["the-net"], "{args:?}");
        assert_eq!(after("--user"), [database.service.name()], "{args:?}");
        let tmpfs = after("--tmpfs");
        assert!(
            !tmpfs.is_empty() && tmpfs.iter().all(|t| t.contains("size=")),
            "{tmpfs:?}"
        );
        for never in [
            "-v",
            "--volume",
            "--mount",
            "-p",
            "--publish",
            "-P",
            "--privileged",
            "--cap-add",
        ] {
            assert!(!args.iter().any(|a| a == never), "{never} in {args:?}");
        }
        assert!(
            !args.iter().any(|a| a.contains(&database.password)),
            "the password stands on Docker's command line"
        );
        assert_eq!(secrets.is_empty(), database.service == Service::Redis);
    }
}

#[test]
fn the_app_is_told_where_each_is_in_the_usual_names() {
    let env: Vec<String> = both().iter().flat_map(Started::env).collect();
    assert_eq!(
        env,
        [
            "DATABASE_URL=postgresql://sv:0123abcd@sv-1-postgres:5432/app",
            "PGHOST=sv-1-postgres",
            "PGPORT=5432",
            "PGUSER=sv",
            "PGPASSWORD=0123abcd",
            "PGDATABASE=app",
            "REDIS_URL=redis://sv-1-redis:6379/0",
            "REDIS_HOST=sv-1-redis",
            "REDIS_PORT=6379",
        ]
    );
}

#[test]
fn a_value_is_filled_in_from_what_it_cites_and_nothing_else_in_it_changes() {
    for (value, expected) in [
        (
            "postgresql+asyncpg://{postgres:user}:{postgres:password}@{postgres:host}:{postgres:port}/{postgres:database}?ssl=off",
            "postgresql+asyncpg://sv:0123abcd@sv-1-postgres:5432/app?ssl=off",
        ),
        (
            "{redis:host}:{redis:port}, {postgres:host}",
            "sv-1-redis:6379, sv-1-postgres",
        ),
        ("/tmp/app.db", "/tmp/app.db"),
        (
            "{id} {postgres} {seed:NAME} {postgres:host",
            "{id} {postgres} {seed:NAME} {postgres:host",
        ),
    ] {
        assert_eq!(filled(value, &both()), expected);
        assert_eq!(wrong_in(value, &Service::ALL), None, "{value}");
    }
}

#[test]
fn a_part_that_is_not_there_and_a_database_not_asked_for_are_said() {
    let said = |value: &str, services: &[Service]| wrong_in(value, services).expect("refused");
    assert!(
        said("x{postgres:pasword}", &Service::ALL)
            .ends_with("the parts of PostgreSQL are url, host, port, user, password, database")
    );
    assert!(
        said("{redis:password}", &Service::ALL).contains("the parts of Redis are url, host, port")
    );
    assert!(
        said("{postgres:url}", &[Service::Redis])
            .ends_with("`services` under `[stack.run]` does not list `postgres`")
    );
}

#[test]
fn only_a_value_that_is_one_part_and_nothing_more_carries_no_credential() {
    assert!(only_cites("{postgres:password}"));
    for more in [
        "hunter2",
        "{postgres:password}x",
        "x{postgres:password}",
        "{postgres:user}{postgres:password}",
        "",
    ] {
        assert!(!only_cites(more), "{more}");
    }
}

#[test]
fn what_a_stopped_app_printed_names_the_database_it_wanted() {
    use Service::{Postgres, Redis};
    for (output, expected) in [
        ("Error: connect ECONNREFUSED 127.0.0.1:5432", Some(Postgres)),
        (
            "psycopg.OperationalError: connection failed",
            Some(Postgres),
        ),
        (
            "could not translate host name \"db\" (postgresql://db/app)",
            Some(Postgres),
        ),
        (
            "[ioredis] Unhandled error event: connect ECONNREFUSED ::1:6379",
            Some(Redis),
        ),
        ("redis.exceptions.ConnectionError", Some(Redis)),
        ("postgres and redis are both down", Some(Postgres)),
        ("KeyError: 'PORT'; redistributed 54321 rows on 16379", None),
    ] {
        assert_eq!(spoken_of(output, &[]), expected, "{output}");
        assert!(
            spoken_of(output, &Service::ALL).is_none(),
            "one it has is not the reason"
        );
    }
}
