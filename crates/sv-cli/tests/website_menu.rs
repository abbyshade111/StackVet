//! The menu at the top of stackvet.dev (backlog 0915, part 2; ADR-132, Later, 25 December 2026). It had nine entries
//! and wrapped onto two lines, and the pages under What it checks showed a different menu, so a reader who opened one
//! lost the site's. Now every page has the same six links; a page with no entry of its own lights the entry it is
//! under; and what left the menu is still reached from every page.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The site, built into a folder of its own.
fn built(tag: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-website-menu-{tag}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    let out = Command::new("python3")
        .arg("-I")
        .arg(repo().join("tools/website.py"))
        .arg("--out")
        .arg(&*dir)
        .output()
        .expect("python3 runs");
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    dir
}

fn read(dir: &Path, page: &str) -> String {
    std::fs::read_to_string(dir.join(page)).unwrap_or_else(|e| panic!("{page}: {e}"))
}

/// The first `<nav>` of a page: the names of its links, in order, and the name of the one that is lit.
fn menu(page: &str) -> (Vec<String>, Vec<String>) {
    let at = page.find("<nav>").expect("a page has a menu") + 5;
    let nav = &page[at..at + page[at..].find("</nav>").unwrap()];
    let (mut names, mut lit) = (Vec::new(), Vec::new());
    for link in nav.split("<a ").skip(1) {
        let name = &link[link.find('>').unwrap() + 1..link.find("</a>").unwrap()];
        names.push(name.to_owned());
        if link[..link.find('>').unwrap()].contains("class=here") {
            lit.push(name.to_owned());
        }
    }
    (names, lit)
}

const MENU: [&str; 6] = [
    "How it works",
    "What it checks",
    "The report",
    "Check a project",
    "Companion tools",
    "GitHub",
];

#[test]
fn every_page_has_the_same_six_links_and_lights_the_one_it_is_under() {
    let dir = built("same");
    for (page, lit) in [
        ("index.html", None),
        ("how-it-works.html", Some("How it works")),
        ("standards/index.html", Some("What it checks")),
        ("standards/asvs.html", Some("What it checks")),
        ("standards/aisvs.html", Some("What it checks")),
        ("standards/secure-by-design.html", Some("What it checks")),
        ("reports.html", Some("The report")),
        ("check-a-project.html", Some("Check a project")),
        ("configvet.html", Some("Companion tools")),
        ("agentvet.html", Some("Companion tools")),
        ("checks-itself.html", None),
        ("credits.html", None),
        ("how-a-build-goes.html", None),
    ] {
        let (names, here) = menu(&read(&dir, page));
        assert_eq!(names, MENU, "{page}'s menu");
        assert_eq!(
            here,
            lit.map(str::to_owned).into_iter().collect::<Vec<_>>(),
            "{page}: which entry is lit"
        );
    }
    std::fs::remove_dir_all(&*dir).ok();
}

#[test]
fn what_left_the_menu_is_still_reached_from_every_page() {
    let dir = built("reached");
    // The menu's entry for the two companions opens the home page's section on them, which links to each.
    let home = read(&dir, "index.html");
    assert!(
        home.contains(r#"href="index.html#companion-tools""#),
        "the menu does not open the home page's section on the companions"
    );
    let at = home
        .find(r#"id="companion-tools""#)
        .expect("the home page has the section the menu's entry opens");
    let section = &home[at..at + home[at..].find("</section>").unwrap()];
    for link in [
        r#"href="configvet.html">ConfigVet</a>"#,
        r#"href="agentvet.html">AgentVet</a>"#,
    ] {
        assert!(section.contains(link), "the section lacks {link}");
    }
    // StackVet checks itself and the credits: the foot of every page, one folder up from a page in a folder.
    for (page, up) in [
        ("index.html", ""),
        ("agentvet.html", ""),
        ("reports/notes-with-users/compliance.html", "../../"),
        // The pages under What it checks have a foot of their own, drawn by `tools/framework_pages.py`: the live
        // site showed it had neither link (25 December 2026).
        ("standards/index.html", "../"),
        ("standards/asvs.html", "../"),
        ("standards/aisvs.html", "../"),
        ("standards/secure-by-design.html", "../"),
    ] {
        let text = read(&dir, page);
        let foot = &text[text.find("<footer>").expect("a page has a foot")..];
        for file in ["checks-itself.html", "credits.html"] {
            assert!(
                foot.contains(&format!(r#"href="{up}{file}""#)),
                "{page}'s foot does not link to {file}"
            );
        }
    }
    // The pages under What it checks keep their own three links, on a line of their own under the site's menu.
    let asvs = read(&dir, "standards/asvs.html");
    let under = &asvs[asvs
        .find(r#"<div class="under">"#)
        .expect("the standards' own links")..];
    let under = &under[..under.find("</nav>").unwrap()];
    for own in ["asvs.html", "aisvs.html", "secure-by-design.html"] {
        assert!(
            under.contains(&format!(r#"href="{own}""#)),
            "{own} is not under the menu"
        );
    }
    assert!(
        read(&dir, "standards/index.html").contains(r#"href="../index.html#companion-tools""#),
        "a page in a folder does not reach the site's pages one folder up"
    );
    std::fs::remove_dir_all(&*dir).ok();
}
