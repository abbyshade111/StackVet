//! The databases `sv` can start beside the app, when `services` under `[stack.run]` names them (ADR-177, backlog 0889):
//! `sv`'s own short list, each fenced and hardened as every helper is, empty at the start, with its data in memory and
//! gone when the run ends. What the app is told of each is here, and what `env` may cite of it.

use crate::docker::{POSTGRES_IMAGE, REDIS_IMAGE};

/// A database on `sv`'s list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Service {
    Postgres,
    Redis,
}

/// PostgreSQL's one account and its one database, for the run alone.
const USER: &str = "sv";
const DATABASE: &str = "app";

impl Service {
    pub const ALL: [Service; 2] = [Service::Postgres, Service::Redis];

    /// As stackvet.toml names it.
    pub fn name(self) -> &'static str {
        match self {
            Service::Postgres => "postgres",
            Service::Redis => "redis",
        }
    }

    /// As a person knows it.
    pub fn shown(self) -> &'static str {
        match self {
            Service::Postgres => "PostgreSQL",
            Service::Redis => "Redis",
        }
    }

    pub fn image(self) -> &'static str {
        match self {
            Service::Postgres => POSTGRES_IMAGE,
            Service::Redis => REDIS_IMAGE,
        }
    }

    fn port(self) -> u16 {
        match self {
            Service::Postgres => 5432,
            Service::Redis => 6379,
        }
    }

    /// The parts of its address `env` may cite, as `{postgres:host}`.
    fn parts(self) -> &'static [&'static str] {
        match self {
            Service::Postgres => &["url", "host", "port", "user", "password", "database"],
            Service::Redis => &["url", "host", "port"],
        }
    }

    /// Whether a word of a program's output, in lower case, is this database or a library that talks to nothing else.
    fn named_by(self, word: &str) -> bool {
        match self {
            Service::Postgres => {
                word.starts_with("postgres") || word.starts_with("psycopg") || word == "asyncpg"
            }
            Service::Redis => matches!(word, "redis" | "ioredis" | "aioredis" | "rediserror"),
        }
    }

    /// The question, asked inside its own container, that it answers once an app can use it. PostgreSQL is asked over the
    /// network rather than its socket: while it sets itself up it answers on the socket alone, then stops and starts again.
    pub(crate) fn ready_command(self) -> &'static [&'static str] {
        match self {
            Service::Postgres => &[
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
        }
    }
}

/// The databases `names` asks for, each once, in the list's own order; or the first name that is not on the list.
pub fn asked_for(names: &[String]) -> Result<Vec<Service>, String> {
    let on_the_list = |name: &str| Service::ALL.into_iter().find(|s| s.name() == name);
    if let Some(other) = names.iter().find(|n| on_the_list(n).is_none()) {
        return Err(other.clone());
    }
    Ok(Service::ALL
        .into_iter()
        .filter(|s| names.iter().any(|n| n == s.name()))
        .collect())
}

/// One started for a run.
pub(crate) struct Started {
    pub service: Service,
    /// Its container's name, which is its address on the fenced network.
    pub host: String,
    /// New every run. Redis has none.
    pub password: String,
}

impl Started {
    fn part(&self, part: &str) -> Option<String> {
        let (host, port) = (&self.host, self.service.port());
        self.service
            .parts()
            .contains(&part)
            .then(|| match (self.service, part) {
                (Service::Postgres, "url") => {
                    format!(
                        "postgresql://{USER}:{}@{host}:{port}/{DATABASE}",
                        self.password
                    )
                }
                (Service::Redis, "url") => format!("redis://{host}:{port}/0"),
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
            Service::Postgres => &[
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
            Service::Postgres => {
                args.extend([
                    "--user",
                    "postgres",
                    "--tmpfs",
                    "/var/lib/postgresql:uid=70,gid=70,mode=700,size=512m",
                    "--tmpfs",
                    "/var/run/postgresql:uid=70,gid=70,mode=700,size=1m",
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
                    POSTGRES_IMAGE,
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
        };
        (args.into_iter().map(str::to_owned).collect(), secrets)
    }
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
        (!services.contains(&service)).then(|| {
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
            .find(|s| s.service == service)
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
/// reason it stopped. By its name, by a library's, or by the port it is reached on.
pub(crate) fn spoken_of(output: &str, services: &[Service]) -> Option<Service> {
    let lower = output.to_lowercase();
    Service::ALL
        .into_iter()
        .filter(|s| !services.contains(s))
        .find(|s| {
            let port = s.port().to_string();
            lower
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|word| word == port || s.named_by(word))
        })
}

#[cfg(test)]
#[path = "services_tests.rs"]
mod tests;
