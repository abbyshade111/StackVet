//! The databases `sv` can start beside the app, when `services` under `[stack.run]` names them (ADR-177, backlog 0889):
//! `sv`'s own short list, each fenced and hardened as every helper is, empty at the start, with its data in memory and
//! gone when the run ends. What the app is told of each is here, and what `env` may cite of it.

use crate::docker::{MONGODB_IMAGE, MYSQL_IMAGE, PGVECTOR_IMAGE, POSTGRES_IMAGE, REDIS_IMAGE};
use sv_frameworks::said;
use sv_frameworks::told::{Part, Said};

/// A database on `sv`'s list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Service {
    Postgres,
    /// PostgreSQL with the pgvector extension: started in PostgreSQL's place, never beside it.
    Pgvector,
    Redis,
    Mysql,
    Mongodb,
}

/// PostgreSQL's one account, for the run alone, and MySQL's: the one its image makes with every right, as PostgreSQL's has.
const USER: &str = "sv";
const MYSQL_USER: &str = "root";
/// The one database each starts with, empty. MongoDB makes its own when the app first writes to it.
const DATABASE: &str = "app";

impl Service {
    /// When more than one would be told to the app as `DATABASE_URL`, the first here is.
    pub const ALL: [Service; 5] = [
        Service::Postgres,
        Service::Pgvector,
        Service::Redis,
        Service::Mysql,
        Service::Mongodb,
    ];

    /// As stackvet.toml names it.
    pub fn name(self) -> &'static str {
        match self {
            Service::Postgres => "postgres",
            Service::Pgvector => "pgvector",
            Service::Redis => "redis",
            Service::Mysql => "mysql",
            Service::Mongodb => "mongodb",
        }
    }

    /// As a person knows it.
    pub fn shown(self) -> &'static str {
        match self {
            Service::Postgres => "PostgreSQL",
            Service::Pgvector => "PostgreSQL with pgvector",
            Service::Redis => "Redis",
            Service::Mysql => "MySQL",
            Service::Mongodb => "MongoDB",
        }
    }

    pub fn image(self) -> &'static str {
        match self {
            Service::Postgres => POSTGRES_IMAGE,
            Service::Pgvector => PGVECTOR_IMAGE,
            Service::Redis => REDIS_IMAGE,
            Service::Mysql => MYSQL_IMAGE,
            Service::Mongodb => MONGODB_IMAGE,
        }
    }

    fn port(self) -> u16 {
        match self {
            Service::Postgres | Service::Pgvector => 5432,
            Service::Redis => 6379,
            Service::Mysql => 3306,
            Service::Mongodb => 27017,
        }
    }

    /// Whether an app that asked for `other` has what it needs in this one.
    pub fn serves_as(self, other: Service) -> bool {
        self == other || (self == Service::Pgvector && other == Service::Postgres)
    }

    /// The parts of its address `env` may cite, as `{postgres:host}`.
    fn parts(self) -> &'static [&'static str] {
        match self {
            Service::Postgres | Service::Pgvector | Service::Mysql => {
                &["url", "host", "port", "user", "password", "database"]
            }
            Service::Redis => &["url", "host", "port"],
            Service::Mongodb => &["url", "host", "port", "database"],
        }
    }

    /// Whether a word of a program's output, in lower case, is this database or a library that talks to nothing else.
    fn named_by(self, word: &str) -> bool {
        match self {
            Service::Postgres => {
                word.starts_with("postgres") || word.starts_with("psycopg") || word == "asyncpg"
            }
            Service::Pgvector => word.starts_with("pgvector"),
            Service::Redis => matches!(word, "redis" | "ioredis" | "aioredis" | "rediserror"),
            Service::Mysql => {
                word.starts_with("mysql")
                    || word.starts_with("mariadb")
                    || matches!(word, "pymysql" | "aiomysql" | "asyncmy")
            }
            Service::Mongodb => word.starts_with("mongo") || word == "pymongo",
        }
    }

    /// The question, asked inside its own container, that it answers once an app can use it. PostgreSQL is asked over the
    /// network rather than its socket: while it sets itself up it answers on the socket alone, then stops and starts again.
    /// MySQL does the same, and is asked by signing in, since its own `ping` is answered to anybody. MongoDB is made a
    /// group of one (a replica set) the first time it is asked, as every hosted one is a group, and Prisma and anything
    /// that uses transactions refuse one that is not; it is ready once it takes writes.
    pub(crate) fn ready_command(self) -> &'static [&'static str] {
        match self {
            Service::Postgres | Service::Pgvector => &[
                "pg_isready",
                "-q",
                "-h",
                "127.0.0.1",
                "-U",
                USER,
                "-d",
                DATABASE,
            ],
            Service::Redis => &["redis-cli", "ping"],
            Service::Mysql => &[
                "sh",
                "-c",
                "MYSQL_PWD=\"$MYSQL_ROOT_PASSWORD\" exec mysql -h 127.0.0.1 -u root -e 'select 1' app",
            ],
            Service::Mongodb => &[
                "mongosh",
                "--quiet",
                "--norc",
                "--eval",
                "try { rs.status() } catch (e) { rs.initiate({ _id: 'rs0', members: [{ _id: 0, host: os.hostname() + ':27017' }] }) } \
                 if (!db.hello().isWritablePrimary) quit(1)",
            ],
        }
    }

    /// The question, asked inside its own container, that shows its server is there and not on its way out. Lighter than
    /// `ready_command`, since it is asked after every group of questions, and it signs in to nothing: an app may change a
    /// password, or use every connection there is, and its database is there all the same.
    pub fn there_command(self) -> &'static [&'static str] {
        match self {
            Service::Postgres | Service::Pgvector | Service::Redis => self.ready_command(),
            Service::Mysql => &["bash", "-c", "</dev/tcp/127.0.0.1/3306"],
            Service::Mongodb => &["bash", "-c", "</dev/tcp/127.0.0.1/27017"],
        }
    }
}

/// The names stackvet.toml may give, as a sentence lists them.
pub fn names_listed() -> Said {
    let mut said = Said::default();
    for (n, service) in Service::ALL.into_iter().enumerate() {
        said.add(said![
            match n {
                0 => "`",
                _ if n + 1 == Service::ALL.len() => "`, and `",
                _ => "`, `",
            },
            service.name(),
        ]);
    }
    said.push(Part::Ours("`"));
    said
}

/// The databases `names` asks for, each once, in the list's own order; or the first name that is not on the list. One that
/// another of them serves as is left out: an app that names `postgres` and `pgvector` is given the one that is both.
pub fn asked_for(names: &[String]) -> Result<Vec<Service>, String> {
    let on_the_list = |name: &str| Service::ALL.into_iter().find(|s| s.name() == name);
    if let Some(other) = names.iter().find(|n| on_the_list(n).is_none()) {
        return Err(other.clone());
    }
    let asked = |s: Service| names.iter().any(|n| n == s.name());
    Ok(Service::ALL
        .into_iter()
        .filter(|s| asked(*s))
        .filter(|s| {
            !Service::ALL
                .into_iter()
                .any(|o| o != *s && asked(o) && o.serves_as(*s))
        })
        .collect())
}

/// One started for a run.
pub(crate) struct Started {
    pub service: Service,
    /// Its container's name, which is its address on the fenced network.
    pub host: String,
    /// New every run. Redis and MongoDB have none.
    pub password: String,
}

impl Started {
    fn part(&self, part: &str) -> Option<String> {
        let (host, port) = (&self.host, self.service.port());
        self.service
            .parts()
            .contains(&part)
            .then(|| match (self.service, part) {
                (Service::Postgres | Service::Pgvector, "url") => {
                    format!(
                        "postgresql://{USER}:{}@{host}:{port}/{DATABASE}",
                        self.password
                    )
                }
                (Service::Redis, "url") => format!("redis://{host}:{port}/0"),
                (Service::Mysql, "url") => {
                    format!(
                        "mysql://{MYSQL_USER}:{}@{host}:{port}/{DATABASE}",
                        self.password
                    )
                }
                (Service::Mongodb, "url") => format!("mongodb://{host}:{port}/{DATABASE}"),
                (Service::Mysql, "user") => MYSQL_USER.to_owned(),
                (_, "host") => host.clone(),
                (_, "port") => port.to_string(),
                (_, "user") => USER.to_owned(),
                (_, "password") => self.password.clone(),
                _ => DATABASE.to_owned(),
            })
    }

    /// What the app is told of it, in the names most libraries and tools read.
    pub fn env(&self) -> Vec<String> {
        let names: &[(&str, &str)] = match self.service {
            Service::Postgres | Service::Pgvector => &[
                ("DATABASE_URL", "url"),
                ("PGHOST", "host"),
                ("PGPORT", "port"),
                ("PGUSER", "user"),
                ("PGPASSWORD", "password"),
                ("PGDATABASE", "database"),
            ],
            Service::Redis => &[
                ("REDIS_URL", "url"),
                ("REDIS_HOST", "host"),
                ("REDIS_PORT", "port"),
            ],
            Service::Mysql => &[
                ("DATABASE_URL", "url"),
                ("MYSQL_URL", "url"),
                ("MYSQL_HOST", "host"),
                ("MYSQL_PORT", "port"),
                ("MYSQL_USER", "user"),
                ("MYSQL_PASSWORD", "password"),
                ("MYSQL_DATABASE", "database"),
            ],
            Service::Mongodb => &[
                ("DATABASE_URL", "url"),
                ("MONGODB_URI", "url"),
                ("MONGO_URL", "url"),
            ],
        };
        names
            .iter()
            .filter_map(|(name, part)| Some(format!("{name}={}", self.part(part)?)))
            .collect()
    }

    /// Its `docker run`, and the secret Docker hands it from its own environment: the password by name only on the command
    /// line. It is not removed as it stops (`--rm`), so what it last said can be read; the run removes it. It runs as the image's own unprivileged user, since starting as `root` and stepping down needs capabilities no
    /// helper has; and each place it writes is in memory with a size, the image's own volume among them, so none is made.
    pub fn start_args(&self, network: &str) -> (Vec<String>, Vec<(&'static str, String)>) {
        let mut args = vec!["run", "-d", "--name", &self.host, "--network", network];
        let secrets = match self.service {
            Service::Postgres | Service::Pgvector => {
                // The number of the image's own `postgres` user: the first is built on Alpine and the second on Debian.
                let (data, socket) = if self.service == Service::Postgres {
                    (
                        "/var/lib/postgresql:uid=70,gid=70,mode=700,size=512m",
                        "/var/run/postgresql:uid=70,gid=70,mode=700,size=1m",
                    )
                } else {
                    (
                        "/var/lib/postgresql:uid=999,gid=999,mode=700,size=512m",
                        "/var/run/postgresql:uid=999,gid=999,mode=700,size=1m",
                    )
                };
                args.extend([
                    "--user",
                    "postgres",
                    "--tmpfs",
                    data,
                    "--tmpfs",
                    socket,
                    "--tmpfs",
                    "/tmp:size=16m",
                    "-e",
                    "PGDATA=/var/lib/postgresql/data",
                    "-e",
                    "POSTGRES_USER=sv",
                    "-e",
                    "POSTGRES_DB=app",
                    "-e",
                    "POSTGRES_PASSWORD",
                    self.service.image(),
                ]);
                vec![("POSTGRES_PASSWORD", self.password.clone())]
            }
            Service::Redis => {
                args.extend([
                    "--user",
                    "redis",
                    "--tmpfs",
                    "/data:uid=999,gid=1000,mode=700,size=64m",
                    REDIS_IMAGE,
                    "redis-server",
                    "--save",
                    "",
                    "--appendonly",
                    "no",
                    // It refuses every other container otherwise, having no password. Nothing outside the fence can reach it.
                    "--protected-mode",
                    "no",
                ]);
                Vec::new()
            }
            Service::Mysql => {
                args.extend([
                    "--user",
                    "mysql",
                    "--tmpfs",
                    "/var/lib/mysql:uid=999,gid=999,mode=700,size=512m",
                    "--tmpfs",
                    "/var/run/mysqld:uid=999,gid=999,mode=700,size=1m",
                    "--tmpfs",
                    "/tmp:size=64m",
                    "-e",
                    "MYSQL_DATABASE=app",
                    "-e",
                    "MYSQL_ROOT_PASSWORD",
                    MYSQL_IMAGE,
                    "mysqld",
                    // Its second way in, which no app here is told of, and the logs that a copy of it would follow.
                    "--mysqlx=OFF",
                    "--skip-log-bin",
                    // Less of its memory, which its data shares, spent on itself.
                    "--performance-schema=OFF",
                    "--innodb-redo-log-capacity=32M",
                ]);
                vec![("MYSQL_ROOT_PASSWORD", self.password.clone())]
            }
            Service::Mongodb => {
                args.extend([
                    // The name it gives itself in its group of one, which is where the app is then sent.
                    "--hostname",
                    &self.host,
                    "--user",
                    "mongodb",
                    "--tmpfs",
                    "/data/db:uid=999,gid=999,mode=700,size=512m",
                    "--tmpfs",
                    "/data/configdb:uid=999,gid=999,mode=700,size=1m",
                    "--tmpfs",
                    "/tmp:size=16m",
                    // Where the program that asks it whether it is ready keeps its own notes.
                    "-e",
                    "HOME=/tmp",
                    MONGODB_IMAGE,
                    "mongod",
                    "--bind_ip_all",
                    "--replSet",
                    "rs0",
                    "--wiredTigerCacheSizeGB",
                    "0.25",
                ]);
                Vec::new()
            }
        };
        (args.into_iter().map(str::to_owned).collect(), secrets)
    }
}

/// What the app is told of all of them. A name two would give is the first one's: `DATABASE_URL`, when it has two databases.
pub(crate) fn told(started: &[Started]) -> Vec<String> {
    let mut told: Vec<String> = Vec::new();
    for pair in started.iter().flat_map(Started::env) {
        let name = &pair[..=pair.find('=').unwrap_or(0)];
        if !told.iter().any(|t| t.starts_with(name)) {
            told.push(pair);
        }
    }
    told
}

/// Each `{service:part}` cited in `value`, with where it stands.
fn cited(value: &str) -> Vec<(std::ops::Range<usize>, Service, &str)> {
    let mut out = Vec::new();
    for service in Service::ALL {
        let opening = format!("{{{}:", service.name());
        for (at, _) in value.match_indices(&opening) {
            let rest = &value[at + opening.len()..];
            if let Some(end) = rest.find('}') {
                out.push((at..at + opening.len() + end + 1, service, &rest[..end]));
            }
        }
    }
    out.sort_by_key(|(range, ..)| range.start);
    out
}

/// Whether a value of `env` can be filled in when `services` are the ones started: what is wrong with it otherwise, for the
/// person who wrote it.
pub(crate) fn wrong_in(value: &str, services: &[Service]) -> Option<String> {
    cited(value).into_iter().find_map(|(_, service, part)| {
        let name = service.name();
        if !service.parts().contains(&part) {
            return Some(format!(
                "its value cites `{{{name}:{part}}}`, and the parts of {} are {}",
                service.shown(),
                service.parts().join(", ")
            ));
        }
        (!services.iter().any(|s| s.serves_as(service))).then(|| {
            format!(
                "its value cites `{{{name}:{part}}}`, and `services` under `[stack.run]` does not list `{name}`"
            )
        })
    })
}

/// Whether `value` is one cited part and nothing else, so it carries no credential whatever its name says.
pub(crate) fn only_cites(value: &str) -> bool {
    matches!(&cited(value)[..], [(range, ..)] if *range == (0..value.len()))
}

/// `value` with each part it cites filled in from the databases started.
pub(crate) fn filled(value: &str, started: &[Started]) -> String {
    let mut out = String::new();
    let mut from = 0;
    for (range, service, part) in cited(value) {
        let Some(text) = started
            .iter()
            .find(|s| s.service.serves_as(service))
            .and_then(|s| s.part(part))
        else {
            continue;
        };
        out.push_str(&value[from..range.start]);
        out.push_str(&text);
        from = range.end;
    }
    out + &value[from..]
}

/// The first database on the list that what a stopped app last printed speaks of and `services` does not name: the likeliest
/// reason it stopped. By its name, by a library's, or by the port it is reached on. pgvector is asked first, since what speaks
/// of it speaks of PostgreSQL too; and by PostgreSQL's own words for want of it, which name the extension `vector`.
pub(crate) fn spoken_of(output: &str, services: &[Service]) -> Option<Service> {
    let lower = output.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let no_vector = ["is not available", "does not exist"]
        .iter()
        .any(|end| lower.contains(end))
        && words
            .windows(2)
            .any(|pair| matches!(pair, ["extension" | "type", "vector"]));
    std::iter::once(Service::Pgvector)
        .chain(Service::ALL)
        .filter(|s| !services.iter().any(|had| had.serves_as(*s)))
        .find(|s| {
            // Both answer on PostgreSQL's port, so the port alone says only PostgreSQL.
            let port = s.port().to_string();
            let by_port = *s != Service::Pgvector && words.contains(&port.as_str());
            by_port
                || (*s == Service::Pgvector && no_vector)
                || words.iter().any(|word| s.named_by(word))
        })
}

#[cfg(test)]
#[path = "services_tests.rs"]
mod tests;
