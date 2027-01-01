//! What the fuzzing targets that read an app's files share (ADR-077): which file a run's bytes go in, and the folder.
//! The first byte of an input picks the file's name from a list, and the rest is its text, so that the fuzzer can move
//! a text from one file to another as it does anything else.

use std::path::{Path, PathBuf};

/// The files `cv` reads.
pub const CV: &[&str] = &[
    "Dockerfile",
    "compose.yaml",
    "nginx.conf",
    "Caddyfile",
    "main.tf",
    "plan.json",
    "k8s/deploy.yaml",
    "templates/web.yaml",
    "values.yaml",
    "template.yaml",
    "task-definition.json",
    "traefik.yml",
    "traefik/dynamic.toml",
    "shop.service",
    ".env",
    "config/app.php",
    "shop/settings.py",
    "next.config.js",
    "config/application.rb",
    "vercel.json",
    "netlify.toml",
    "fly.toml",
    "render.yaml",
];

/// What makes `cv` read the settings of Laravel, Flask, Next.js, Rails, and a Helm chart, always in the folder.
pub const BESIDE_CV: &[(&str, &str)] = &[
    (
        "composer.json",
        r#"{"require": {"laravel/framework": "^11.0"}}"#,
    ),
    ("requirements.txt", "flask==3.0.0\n"),
    ("package.json", r#"{"dependencies": {"next": "15.0.0"}}"#),
    ("Gemfile", "gem 'rails', '~> 7.1'\n"),
    (
        "config/environments/production.rb",
        "Rails.application.configure do\nend\n",
    ),
    ("Chart.yaml", "apiVersion: v2\nname: a\nversion: 1.0.0\n"),
];

/// The files that say what an app is written in, installs, and is started by, and how its tools are set up.
pub const SCAN: &[&str] = &[
    "package.json",
    "requirements.txt",
    "pyproject.toml",
    "Pipfile",
    "setup.py",
    "Cargo.toml",
    "go.mod",
    "Gemfile",
    "composer.json",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "gradle/libs.versions.toml",
    "App.csproj",
    "Dockerfile",
    "compose.yaml",
    ".github/workflows/ci.yml",
    ".mcp.json",
    ".cursor/mcp.json",
    ".claude/settings.json",
    ".npmrc",
    ".gitignore",
    "app.py",
    "server.js",
];

/// The place in `names` of the file a test calls `name`: the same path, the same file name, or the same ending.
pub fn place_of(names: &[&str], name: &str) -> Option<u8> {
    let last = |path: &str| path.rsplit('/').next().unwrap_or(path).to_owned();
    let ending = |path: &str| last(path).rsplit_once('.').map(|(_, end)| end.to_owned());
    let same = (names.iter().position(|one| *one == name))
        .or_else(|| names.iter().position(|one| last(one) == last(name)))
        .or_else(|| {
            names
                .iter()
                .position(|one| ending(one).is_some() && ending(one) == ending(name))
        })?;
    u8::try_from(same).ok()
}

/// The file the input names, and its text.
pub fn named<'a>(names: &[&'static str], data: &'a [u8]) -> Option<(&'static str, &'a str)> {
    let (first, text) = data.split_first()?;
    let name = names.get(usize::from(*first) % names.len())?;
    Some((name, std::str::from_utf8(text).ok()?))
}

/// An app's folder that holds the same files each time, but for the one under test.
pub struct App {
    root: PathBuf,
}

impl App {
    pub fn new(what: &str, always: &[(&str, &str)]) -> App {
        // In memory where there is such a place, since each input is written out.
        let memory = Path::new("/dev/shm");
        let place = if memory.is_dir() {
            memory.to_owned()
        } else {
            std::env::temp_dir()
        };
        let root = place.join(format!("sv-fuzz-{what}-{}", std::process::id()));
        let app = App { root };
        always.iter().for_each(|(name, text)| app.write(name, text));
        app
    }

    fn write(&self, name: &str, text: &str) {
        let to = self.root.join(name);
        std::fs::create_dir_all(to.parent().expect("it is in the folder"))
            .expect("a folder can be made");
        std::fs::write(to, text).expect("a file can be written");
    }

    /// Gives the folder to `read` with `text` in the file `name`, and takes the file away again.
    pub fn with(&self, name: &str, text: &str, read: impl FnOnce(&Path)) {
        self.write(name, text);
        read(&self.root);
        std::fs::remove_file(self.root.join(name)).expect("it was written");
    }
}

/// Does the work on a stack as deep as the programs give it. A crash there ends the run as one here would.
pub fn deep(work: impl FnOnce() + Send + 'static) {
    sv_frameworks::deep_stack::run(sv_frameworks::deep_stack::MAIN, work).expect("it ends");
}
