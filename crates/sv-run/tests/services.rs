//! An app that needs PostgreSQL and Redis runs beside one of each of `sv`'s own, for real (ADR-177, backlog 0889). Without
//! a container backend it says so and checks the honest-absence path, as the fence tests do.

use std::path::PathBuf;
use std::process::Command;
use sv_check::probes::ProbeRequest;
use sv_manifest::Manifest;
use sv_run::{Backend, CannotRun, RunPlan, docker::DockerBackend, services::Service};

#[path = "services/database_stops.rs"]
mod database_stops;
#[path = "services/side_by_side.rs"]
mod side_by_side;
use side_by_side::{turn, why_not_running};

/// Both databases, and the names the fixture reads PostgreSQL's host and password from.
const BOTH: &str = "services = [\"redis\", \"postgres\"]\nenv = { APP_DB_HOST = \"{postgres:host}\", APP_DB_PASSWORD = \"{postgres:password}\" }\n";

/// The fixture, in the PostgreSQL image `sv` pins, with `run` as the rest of `[stack.run]`.
fn plan(run: &str) -> RunPlan {
    app(
        "database-app",
        Service::Postgres.image(),
        "sh server.sh",
        run,
    )
}

/// The app in `fixture`, in `image`, with `run` as the rest of `[stack.run]`.
fn app(fixture: &str, image: &str, start: &str, run: &str) -> RunPlan {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let program = start.rsplit(' ').next().expect("a program");
    assert!(
        dir.join(program).is_file(),
        "the setup: the fixture is here"
    );
    let text = format!(
        "manifest-version = 1\n[app]\nname = \"Visits\"\n[stack]\nlanguages = [\"shell\"]\n[stack.run]\nimage = \"{image}\"\n\
         start = '{start}'\n{run}"
    );
    let manifest = Manifest::parse(&text, &dir.join("stackvet.toml")).unwrap();
    RunPlan::from_manifest(&manifest, &dir).unwrap()
}

fn backend() -> Option<DockerBackend> {
    let backend = DockerBackend::new();
    match backend.available() {
        Ok(()) => Some(backend),
        Err(absent) => {
            println!("no container backend here; checking the honest-absence path instead");
            sv_check::test_support::backend_may_be_absent();
            assert!(absent.explain().contains("not assessed"), "{absent:?}");
            None
        }
    }
}

#[test]
fn an_app_that_needs_both_runs_beside_empty_ones_that_are_gone_afterwards() {
    let Some(backend) = backend() else { return };
    let plan = plan(BOTH);
    let ask = |id: &str| ProbeRequest {
        id: id.into(),
        method: "GET".into(),
        path: "/".into(),
        headers: Vec::new(),
        body: None,
    };
    // Twice, so a database that outlived its run would be found: the app's `create table` would fail, or it would count on.
    for _ in 0..2 {
        let out = backend
            .run(&plan, &[ask("one"), ask("two")])
            .expect("the app should come up");
        let said = |id: &str| -> Vec<u32> {
            let r = out.probe_responses.iter().find(|r| r.id == id).expect(id);
            let numbers: Vec<u32> = r
                .body
                .split(|c: char| !c.is_ascii_digit())
                .filter_map(|n| n.parse().ok())
                .collect();
            assert!(r.body.starts_with("postgres "), "{}", r.body);
            numbers
        };
        let (one, two) = (said("one"), said("two"));
        // The health check asked first, once or more; each request after it adds one to each.
        assert_eq!(
            one[0], one[1],
            "PostgreSQL and Redis counted the same: {one:?}"
        );
        assert_eq!([two[0], two[1]], [one[0] + 1, one[1] + 1]);
        assert!(one[0] < 10, "it was empty at the start: {one:?}");
        let told = out.container.sentences().unwrap();
        assert!(
            told.contains("Beside it ran PostgreSQL (`docker.io/library/postgres:")
                && told.contains(" and Redis (`docker.io/library/redis:")
                && told.contains("How the app's real one is set up was not seen."),
            "{told}"
        );
        assert!(
            out.container.not_removed.is_empty(),
            "{:?}",
            out.container.not_removed
        );
    }
}

#[test]
fn an_app_that_needs_one_nobody_named_says_which_and_how_to_name_it() {
    let Some(backend) = backend() else { return };
    let mut plan = plan("");
    plan.start = "psql -h 127.0.0.1 -c 'select 1'".to_owned();
    let failed = backend.run(&plan, &[]).expect_err("it has no database");
    let CannotRun::NeverReady { wants, .. } = &failed.reason else {
        panic!("{:?}", failed.reason)
    };
    assert_eq!(*wants, Some(Service::Postgres));
    let said = failed.reason.explain();
    assert!(
        said.contains("under `[stack.run]`, as in `services = [\"postgres\"]`"),
        "{said}"
    );
}

/// What Docker says of each while it runs: the same hardening as any helper, no volume, no port, and no way out.
#[test]
fn each_runs_hardened_with_no_volume_and_no_way_out() {
    use Service::{Mongodb, Mysql, Pgvector, Postgres, Redis};
    let first = [Postgres, Redis, Mysql, Mongodb];
    // pgvector is started in PostgreSQL's place, so it takes a run of its own.
    assert!(
        Service::ALL
            .iter()
            .all(|s| first.contains(s) || *s == Pgvector),
        "the setup: each on the list is looked at"
    );
    looked_at_while_it_runs(&first);
    looked_at_while_it_runs(&[Pgvector]);
}

fn looked_at_while_it_runs(services: &[Service]) {
    let Some(backend) = backend() else { return };
    let names: Vec<String> = services.iter().map(|s| format!("{:?}", s.name())).collect();
    let mut plan = plan(&format!(
        "services = [{}]\n{}",
        names.join(", "),
        BOTH.split_once('\n').expect("two lines").1
    ));
    if !services.contains(&Service::Redis) {
        // The app counts in Redis too; what is looked at here needs only an app that stays up.
        plan.env.push(("REDIS_HOST".to_owned(), "none".to_owned()));
    }
    let mark = format!("svc-look-{}-{}", services.len(), std::process::id());
    plan.env.push(("LOOKED_FOR".to_owned(), mark.clone()));
    let docker = |args: &[&str]| {
        let out = Command::new("docker").args(args).output().expect("docker");
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    };
    // The app's tests run last, so this holds the run open long enough to be looked at.
    plan.test = Some("sleep 8".to_owned());
    let _turn = turn(&plan.services);
    std::thread::scope(|s| {
        let run = s.spawn(|| backend.run(&plan, &[]));
        let app = (0..600)
            .find_map(|_| {
                std::thread::sleep(std::time::Duration::from_millis(200));
                docker(&["ps", "--format", "{{.Names}}", "--filter", "name=-app"])
                    .lines()
                    .find(|name| {
                        docker(&["inspect", "-f", "{{.Config.Env}}", name]).contains(&mark)
                    })
                    .map(str::to_owned)
            })
            .expect("the setup: this run's app was seen");
        let run_id = app.strip_suffix("-app").expect("the app's name");
        for service in services {
            let name = format!("{run_id}-{}", service.name());
            let said = docker(&[
                "inspect",
                "-f",
                "{{.State.Running}} {{.HostConfig.ReadonlyRootfs}} {{.HostConfig.CapDrop}} {{.HostConfig.SecurityOpt}} \
                 {{len .Mounts}} {{len .HostConfig.PortBindings}} {{len .NetworkSettings.Networks}} {{.Config.User}}",
                &name,
            ]);
            assert!(said.starts_with("true "), "{}", why_not_running(&name));
            assert_eq!(
                said,
                format!(
                    "true true [ALL] [no-new-privileges] 0 0 1 {}",
                    if *service == Service::Pgvector {
                        "postgres"
                    } else {
                        service.name()
                    }
                ),
                "{name}"
            );
            // The question that shows its server is there: answered by this one, and not by its image with no server running.
            let there = service.there_command();
            let answers = |args: &[&str]| {
                let mut asked = Command::new("docker");
                asked.args(args).args(&there[1..]);
                asked.output().expect("docker").status.code()
            };
            assert_eq!(answers(&["exec", &name, there[0]]), Some(0), "{there:?}");
            let alone = [
                "run",
                "--rm",
                "--network",
                "none",
                "--entrypoint",
                there[0],
                service.image(),
            ];
            let code = answers(&alone);
            // 125 and over are Docker's own, for a container or a program that did not start.
            assert!(
                code.is_some_and(|c| c > 0 && c < 125),
                "{there:?} with no server: {code:?}"
            );
            // Its one network is closed: Docker gives such a network no way out, which `fence.rs` tries for real.
            let network = docker(&[
                "inspect",
                "-f",
                "{{range $name, $_ := .NetworkSettings.Networks}}{{$name}}{{end}}",
                &name,
            ]);
            assert_eq!(
                docker(&["network", "inspect", "-f", "{{.Internal}}", &network]),
                "true",
                "{name} is on {network}"
            );
        }
        run.join().unwrap().expect("the app should come up");
        let left = docker(&["ps", "-aq", "--filter", &format!("name={run_id}")]);
        assert!(left.is_empty(), "still there after the run: {left}");
    });
}

/// An app that counts its visits in `service`, run twice: it came up, so it reached and signed in to one that takes writes,
/// and each time the database was empty and `sv`'s own.
fn counts_its_visits(plan: &RunPlan, service: Service) {
    let Some(backend) = backend() else { return };
    let ask = |id: &str| ProbeRequest {
        id: id.into(),
        method: "GET".into(),
        path: "/".into(),
        headers: Vec::new(),
        body: None,
    };
    for _ in 0..2 {
        let _turn = turn(&plan.services);
        let out = backend
            .run(plan, &[ask("one"), ask("two")])
            .unwrap_or_else(|e| panic!("the app should come up: {}", e.reason.explain()));
        let said = |id: &str| -> u32 {
            let r = out.probe_responses.iter().find(|r| r.id == id).expect(id);
            let mut words = r.body.split_whitespace();
            assert_eq!(words.next(), Some(service.name()), "{}", r.body);
            words.next().and_then(|n| n.parse().ok()).expect("a number")
        };
        let (one, two) = (said("one"), said("two"));
        assert_eq!(two, one + 1);
        assert!(one < 10, "it was empty at the start: {one}");
        let told = out.container.sentences().unwrap();
        assert!(
            told.contains(&format!(
                "Beside it ran {} (`{}",
                service.shown(),
                service.image().split('@').next().expect("its name")
            )),
            "{told}"
        );
        assert!(
            out.container.not_removed.is_empty(),
            "{:?}",
            out.container.not_removed
        );
    }
}

/// Backlog 1009. The app signs in as MySQL 8 asks by default, over the plain connection, and makes a table and a trigger.
#[test]
fn an_app_on_mysql_signs_in_and_makes_its_own_tables() {
    let node = sv_run::docker::HELPER_IMAGES
        .iter()
        .find(|i| i.contains("/node:"))
        .expect("the setup: the Node image");
    let plan = app(
        "mysql-app",
        node,
        "node server.mjs",
        "services = [\"mysql\"]\n",
    );
    counts_its_visits(&plan, Service::Mysql);
}

/// Backlog 1009. The app writes in a transaction, which Prisma does for every write that touches two things.
#[test]
fn an_app_on_mongodb_writes_in_a_transaction() {
    let plan = app(
        "mongodb-app",
        Service::Mongodb.image(),
        "HOME=/tmp mongosh \"$MONGODB_URI\" --quiet --norc server.js",
        "services = [\"mongodb\"]\n",
    );
    counts_its_visits(&plan, Service::Mongodb);
}

/// Backlog 1009: an app that needs pgvector is started beside it, and with the plain PostgreSQL is told which to name.
#[test]
fn an_app_on_pgvector_searches_and_beside_plain_postgresql_is_told_what_it_lacks() {
    let vector = |services: &str| {
        app(
            "vector-app",
            Service::Postgres.image(),
            "sh server.sh",
            &format!("services = [{services}]\n"),
        )
    };
    counts_its_visits(&vector("\"pgvector\""), Service::Pgvector);
    let Some(backend) = backend() else { return };
    let failed = backend
        .run(&vector("\"postgres\""), &[])
        .expect_err("PostgreSQL's own image has no pgvector");
    let said = failed.reason.explain();
    for part in [
        "Its output speaks of PostgreSQL with pgvector",
        "as in `services = [\"pgvector\"]`",
        "It takes the place of `postgres` there",
    ] {
        assert!(said.contains(part), "missing {part:?} in {said}");
    }
}
