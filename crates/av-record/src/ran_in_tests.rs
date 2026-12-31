//! The folder each command of a line runs in (backlog 1084), held to a real shell: whatever folder this says, the shell
//! was there.

use super::*;

/// Each line, with `here` for a command that says where it is, and the folder of each by its last part: `?` for one the
/// words do not tell. The line starts in `app`, which is in `top`, with `app/web`, `other`, and `home` made ready.
const LINES: &[(&str, &[&str])] = &[
    ("here", &["app"]),
    ("cd web && here", &["web"]),
    ("cd ./web/ && here", &["web"]),
    ("cd ../other && here", &["other"]),
    ("cd web/../../other; here", &["other"]),
    ("cd web\nhere", &["web"]),
    ("cd web && cd .. && here", &["app"]),
    ("here; cd web && here", &["app", "web"]),
    ("(cd web && here) && here", &["web", "app"]),
    ("(cd web; (here)); (here)", &["web", "app"]),
    (
        "cd web && (here; cd ../../other && here); here",
        &["web", "other", "web"],
    ),
    ("((cd web); here)", &["app"]),
    ("x=$(cd web && here); here", &["web", "app"]),
    ("cd web && x=$(here)", &["web"]),
    ("{ cd web; here; }", &["web"]),
    ("cd web | true; here", &["app"]),
    ("true | cd web; here", &["app"]),
    ("cd web & here", &["app"]),
    ("cd web || exit 1; here", &["web"]),
    ("false && cd web; here", &["app"]),
    ("true || cd web; here", &["app"]),
    ("cd web > /dev/null && here", &["web"]),
    ("cd -- web && here", &["web"]),
    ("command cd web && here", &["web"]),
    ("cd && here", &["home"]),
    ("cd ~ && here", &["home"]),
    ("cd \"$HOME\" && here", &["home"]),
    ("cd ~/deep && here", &["deep"]),
    ("cd web && cd - && here", &["?"]),
    ("D=web; cd $D && here", &["?"]),
    ("cd $(echo web) && here", &["?"]),
    ("cd w* && here", &["?"]),
    ("D=web; cd $D; cd ~ && here", &["home"]),
    ("D=web; cd $D; cd .. && here", &["?"]),
    ("if true; then cd web; fi; here", &["?"]),
    ("false || cd web; here", &["?"]),
    ("echo cd web; here", &["app"]),
    // All of what is joined was left running, in a shell of its own.
    ("cd web && here & here", &["web", "app"]),
    ("cd web; cd .. && here & here", &["app", "web"]),
    ("(true) | cd web; here", &["app"]),
    // What a block did is not told where it may not have run, or ran in a shell of its own.
    ("if true; then true && cd web; fi; here", &["?"]),
    ("if true; then here; fi; cd web; here", &["app", "web"]),
    ("for d in web; do cd $d; here; done; here", &["?", "?"]),
    ("{ cd web; here; } | cat; here", &["web", "?"]),
    ("{ cd web; } & here", &["?"]),
    ("true | { cd web; here; }; here", &["?", "?"]),
];

struct Laid {
    top: sv_frameworks::scratch::Scratch,
}

impl Laid {
    fn new() -> Laid {
        let top = sv_frameworks::scratch::Scratch::new("av-ran-in");
        for folder in ["app/web", "other", "home/deep"] {
            std::fs::create_dir_all(top.path().join(folder)).unwrap();
        }
        Laid { top }
    }

    fn at(&self, folder: &str) -> PathBuf {
        self.top.path().join(folder)
    }
}

fn last(folder: Option<&Path>) -> String {
    folder.map_or("?".to_owned(), |f| {
        f.file_name().unwrap().to_string_lossy().into_owned()
    })
}

/// The commands of `line` that say where they are, by name, and the folder read for each.
fn heres(laid: &Laid, line: &str) -> Vec<(String, Option<PathBuf>)> {
    let (app, home) = (laid.at("app"), laid.at("home"));
    let start = Start {
        folder: &app,
        home: Some(&home),
    };
    let parts = crate::shell::parts(line);
    let never = crate::shell::never_run(&parts);
    parts
        .iter()
        .zip(folders(&parts, &never, &start))
        .filter_map(|(part, folder)| {
            let name = part.words.iter().find(|w| w.starts_with("here"))?;
            Some((name.clone(), folder))
        })
        .collect()
}

#[test]
fn a_line_s_cd_is_followed_as_a_shell_follows_it() {
    let laid = Laid::new();
    let mut wrong = Vec::new();
    for (line, must) in LINES {
        let is: Vec<String> = heres(&laid, line)
            .iter()
            .map(|(_, f)| last(f.as_deref()))
            .collect();
        if is != *must {
            wrong.push(format!("{line}: {is:?}, and not {must:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[cfg(unix)]
#[test]
fn a_real_shell_was_in_the_folder_said() {
    let laid = Laid::new();
    let mut held = 0;
    for (line, _) in LINES {
        // Each by a name of its own: what is left running says where it is whenever it comes to it.
        let mut numbered = String::new();
        for (n, piece) in line.split("here").enumerate() {
            if n > 0 {
                numbered.push_str(&format!("here{n}"));
            }
            numbered.push_str(piece);
        }
        let names: String = (1..4)
            .map(|n| format!("here{n}() {{ echo \"here{n} $(pwd -P)\" >&2; }}\n"))
            .collect();
        let out = std::process::Command::new("sh")
            .args(["-c", &format!("{names}{numbered}\nwait")])
            .current_dir(laid.at("app"))
            .env("HOME", laid.at("home"))
            .output()
            .expect("the setup: sh runs");
        let out = String::from_utf8_lossy(&out.stderr).into_owned();
        let shell: BTreeMap<&str, &str> = out.lines().filter_map(|l| l.split_once(' ')).collect();
        let said = heres(&laid, &numbered);
        assert_eq!(shell.len(), said.len(), "the setup: {line}: {out}");
        for (name, folder) in said {
            if let Some(folder) = folder {
                let shell = shell.get(name.as_str()).expect("the setup: it ran");
                assert_eq!(real(&folder), real(Path::new(shell)), "{line}: {name}");
                held += 1;
            }
        }
    }
    assert!(held > 30, "the setup: {held}");
}

#[cfg(unix)]
#[test]
fn a_link_is_followed_to_where_it_leads() {
    let laid = Laid::new();
    let app = laid.at("app");
    std::os::unix::fs::symlink(laid.at("other"), app.join("out")).unwrap();
    std::os::unix::fs::symlink(&app, laid.at("way-in")).unwrap();
    assert!(!is_within(&app.join("out"), &app));
    assert!(is_within(&laid.at("way-in/web"), &app));
    // One that is not there is read as far as it is.
    assert!(is_within(&laid.at("way-in/gone/deeper"), &app));
    assert!(!is_within(&laid.at("gone/deeper"), &app));
    // A name that only begins as the app's does is another folder.
    assert!(!is_within(&laid.at("app-two"), &app));
}
