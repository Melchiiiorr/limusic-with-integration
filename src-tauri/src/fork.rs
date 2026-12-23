//! What must stay true of this fork after every merge from upstream (FORK.md). Tests only.

use std::path::{Path, PathBuf};

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs" || e == "ts" || e == "svelte") {
            found.push(path);
        }
    }
}

/// Upstream's releases would replace this fork, and its issues are not for this fork's bugs.
#[test]
fn no_official_update_or_issue_address_is_left() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![root.join("tauri.conf.json"), root.join("tauri.windows.conf.json")];
    sources(&root.join("src"), &mut files);
    sources(&root.join("../ui/src"), &mut files);
    assert!(files.len() > 100, "found the sources");
    // In two halves, so this file does not find itself.
    let repo = concat!("SimoHypers", "/limusic/").to_lowercase();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap().to_lowercase();
        for page in ["releases", "issues"] {
            assert!(
                !text.contains(&format!("{repo}{page}")),
                "{} has {repo}{page}",
                file.display()
            );
        }
    }
}

/// Anything signed with upstream's key must be refused.
#[test]
fn updates_are_not_checked_with_the_official_key() {
    let conf = include_str!("../tauri.conf.json");
    let conf: serde_json::Value = serde_json::from_str(conf).unwrap();
    let key = conf["plugins"]["updater"]["pubkey"].as_str().unwrap();
    // The key id's end of upstream's public key.
    assert!(!key.contains(concat!("UldSVUpQ", "QmFCY01NbEN")), "that is upstream's key");
    assert_eq!(conf["identifier"], "com.limusic.desktop", "the installed app's profile");
}
