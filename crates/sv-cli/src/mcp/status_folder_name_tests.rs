//! `stackvet_status` gives the folder's own name apart from the app's (backlog 0829): before stackvet.toml is written
//! the app has no name, and a person reading `appName` saw nothing. The folder's name is never put in `appName`, so
//! nothing reads it as the name the app gives itself.

use super::tests::{call, text};
use super::*;

fn status_of(root: &Path) -> Value {
    let server = Server::new(root).unwrap();
    call(&server, "stackvet_status", json!({}))
}

#[test]
fn a_folder_with_no_stackvet_toml_gives_its_own_name_and_no_app_name() {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-mcp-folder-name-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&root).ok();
    let folder = root.join("watch-later");
    std::fs::create_dir_all(&folder).unwrap();
    let result = status_of(&folder);
    let data = &result["structuredContent"];
    assert!(data["appName"].is_null(), "{data}");
    assert_eq!(data["folderName"], "watch-later", "{data}");
    assert!(
        text(&result).contains("the app has no name here until one is written there"),
        "{}",
        text(&result)
    );
}

#[test]
fn a_named_app_keeps_its_own_name_and_the_folder_its_own() {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-mcp-folder-named-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&root).ok();
    let folder = root.join("wl");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"Watch Later\"\n[stack]\nlanguages = [\"python\"]\n",
    )
    .unwrap();
    let data = status_of(&folder)["structuredContent"].clone();
    assert_eq!(data["appName"], "Watch Later", "{data}");
    assert_eq!(data["folderName"], "wl", "{data}");
}
