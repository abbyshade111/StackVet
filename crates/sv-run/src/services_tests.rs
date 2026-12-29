//! What a database beside the app is started with, what the app is told of it, and what `env` may cite (ADR-177).

use super::*;

fn started(service: Service) -> Started {
    Started {
        service,
        host: format!("sv-1-{}", service.name()),
        password: "0123abcd".to_owned(),
    }
}

fn all() -> Vec<Started> {
    Service::ALL.map(started).into()
}

fn both() -> Vec<Started> {
    vec![started(Service::Postgres), started(Service::Redis)]
}

#[test]
fn only_the_databases_on_the_list_are_started_each_once() {
    let names = |n: &[&str]| n.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    assert_eq!(asked_for(&[]), Ok(Vec::new()));
    assert_eq!(
        asked_for(&names(&["redis", "postgres", "redis"])),
        Ok(vec![Service::Postgres, Service::Redis])
    );
    assert_eq!(
        asked_for(&names(&["mongodb", "mysql"])),
        Ok(vec![Service::Mysql, Service::Mongodb])
    );
    assert_eq!(
        names_listed(),
        "`postgres`, `pgvector`, `redis`, `mysql`, and `mongodb`"
    );
    // One is both, so an app that names both is given one database and not two.
    assert_eq!(
        asked_for(&names(&["postgres", "pgvector", "redis"])),
        Ok(vec![Service::Pgvector, Service::Redis])
    );
    // An image, an option of Docker's, and a name in another case are not names on the list.
    for other in [
        "mariadb",
        "mongo",
        "postgres:17",
        "evil/postgres",
        "pgvector/pgvector",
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
    for database in all() {
        let (args, secrets) = database.start_args("the-net");
        let after = |flag: &str| {
            args.iter()
                .zip(args.iter().skip(1))
                .filter(|(a, _)| *a == flag)
                .map(|(_, b)| b.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(after("--network"), ["the-net"], "{args:?}");
        let user = match database.service {
            Service::Pgvector => "postgres",
            other => other.name(),
        };
        assert_eq!(after("--user"), [user], "{args:?}");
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
        assert_eq!(
            secrets.is_empty(),
            matches!(database.service, Service::Redis | Service::Mongodb)
        );
    }
}

#[test]
fn the_app_is_told_where_each_is_in_the_usual_names() {
    let env = told(&both());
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
    assert_eq!(
        told(&[started(Service::Mysql)]),
        [
            "DATABASE_URL=mysql://root:0123abcd@sv-1-mysql:3306/app",
            "MYSQL_URL=mysql://root:0123abcd@sv-1-mysql:3306/app",
            "MYSQL_HOST=sv-1-mysql",
            "MYSQL_PORT=3306",
            "MYSQL_USER=root",
            "MYSQL_PASSWORD=0123abcd",
            "MYSQL_DATABASE=app",
        ]
    );
    assert_eq!(
        told(&[started(Service::Mongodb)]),
        [
            "DATABASE_URL=mongodb://sv-1-mongodb:27017/app",
            "MONGODB_URI=mongodb://sv-1-mongodb:27017/app",
            "MONGO_URL=mongodb://sv-1-mongodb:27017/app",
        ]
    );
}

/// Docker keeps the last of two, so telling it both would give the app whichever stood later on the list.
#[test]
fn of_two_databases_the_first_on_the_list_is_the_one_called_database_url() {
    let addresses = |services: &[Service]| -> Vec<String> {
        told(&services.iter().copied().map(started).collect::<Vec<_>>())
            .into_iter()
            .filter(|pair| pair.starts_with("DATABASE_URL="))
            .collect()
    };
    use Service::{Mongodb, Mysql, Postgres, Redis};
    // pgvector is told as PostgreSQL is, word for word.
    let plain = told(&[started(Postgres)]);
    let with = told(&[started(Service::Pgvector)]);
    assert_eq!(with.len(), 6, "{with:?}");
    assert_eq!(
        with.join("\n").replace("-pgvector", "-postgres"),
        plain.join("\n")
    );
    for (services, starts) in [
        (
            &[Postgres, Redis, Mysql, Mongodb][..],
            "DATABASE_URL=postgresql://",
        ),
        (&[Mysql, Mongodb], "DATABASE_URL=mysql://"),
        (&[Redis, Mongodb], "DATABASE_URL=mongodb://"),
    ] {
        let said = addresses(services);
        assert!(said.len() == 1 && said[0].starts_with(starts), "{said:?}");
    }
    // The second is still told under its own names.
    assert!(
        told(&[started(Mysql), started(Mongodb)])
            .iter()
            .any(|pair| pair.starts_with("MONGODB_URI="))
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
        (
            "mysql+pymysql://{mysql:user}:{mysql:password}@{mysql:host}:{mysql:port}/{mysql:database}",
            "mysql+pymysql://root:0123abcd@sv-1-mysql:3306/app",
        ),
        (
            "{mongodb:url}?directConnection=true",
            "mongodb://sv-1-mongodb:27017/app?directConnection=true",
        ),
        ("/tmp/app.db", "/tmp/app.db"),
        (
            "{id} {postgres} {seed:NAME} {postgres:host",
            "{id} {postgres} {seed:NAME} {postgres:host",
        ),
    ] {
        assert_eq!(filled(value, &all()), expected);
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
        said("{mongodb:password}", &Service::ALL)
            .ends_with("the parts of MongoDB are url, host, port, database")
    );
    assert!(
        said("{postgres:url}", &[Service::Redis])
            .ends_with("`services` under `[stack.run]` does not list `postgres`")
    );
}

/// So an app moves from one to the other by changing one word.
#[test]
fn what_env_cites_of_postgresql_is_filled_in_by_pgvector() {
    let had = [started(Service::Pgvector)];
    for name in ["postgres", "pgvector"] {
        let value = format!("{{{name}:host}}:{{{name}:port}}");
        assert_eq!(wrong_in(&value, &[Service::Pgvector]), None, "{value}");
        assert_eq!(filled(&value, &had), "sv-1-pgvector:5432");
    }
    // Not the other way: PostgreSQL alone does not serve an app that asks for pgvector.
    assert!(
        wrong_in("{pgvector:host}", &[Service::Postgres])
            .expect("refused")
            .ends_with("does not list `pgvector`")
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
    use Service::{Mongodb, Mysql, Postgres, Redis};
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
        ("Can't connect to server on '127.0.0.1' (3306)", Some(Mysql)),
        ("pymysql.err.OperationalError: (2003, ...)", Some(Mysql)),
        ("MariaDB error: connection refused", Some(Mysql)),
        (
            "MongooseServerSelectionError: connect ECONNREFUSED",
            Some(Mongodb),
        ),
        ("connect ECONNREFUSED 127.0.0.1:27017", Some(Mongodb)),
        ("KeyError: 'PORT'; redistributed 54321 rows on 16379", None),
    ] {
        assert_eq!(spoken_of(output, &[]), expected, "{output}");
        assert!(
            spoken_of(output, &Service::ALL).is_none(),
            "one it has is not the reason"
        );
    }
    // pgvector is named before PostgreSQL, and by an app that has PostgreSQL already.
    for output in [
        "ERROR:  extension \"vector\" is not available",
        "psycopg.errors.UndefinedObject: type \"vector\" does not exist",
        "ModuleNotFoundError: No module named 'pgvector'",
    ] {
        for had in [&[][..], &[Postgres]] {
            assert_eq!(spoken_of(output, had), Some(Service::Pgvector), "{output}");
        }
        assert_eq!(spoken_of(output, &[Service::Pgvector]), None, "{output}");
    }
    // The port both answer on says only PostgreSQL, and a vector of another kind says nothing.
    assert_eq!(spoken_of("connect ECONNREFUSED :5432", &[]), Some(Postgres));
    assert_eq!(
        spoken_of("connect ECONNREFUSED :5432", &[Service::Pgvector]),
        None
    );
    for other in [
        "error: type Vector is not generic",
        "extension 'hstore' is not available",
    ] {
        assert_eq!(spoken_of(other, &[]), None, "{other}");
    }
}
