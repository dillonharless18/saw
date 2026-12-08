use std::path::{Path, PathBuf};

const LISTENS_ON_A_NETWORK: [&str; 5] = ["TcpListener", "UdpSocket", "TcpSocket", "tauri-plugin-localhost", "transport-streamable-http-server"];

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn files_in(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().map(Result::unwrap) {
        let path = entry.path();
        if path.is_dir() {
            files_in(&path, found);
        } else if path.extension().is_some_and(|ending| ending == "rs" || ending == "toml") {
            found.push(path);
        }
    }
}

fn sources() -> Vec<PathBuf> {
    let mut found = vec![workspace().join("src-tauri").join("Cargo.toml")];
    files_in(&workspace().join("src-tauri").join("src"), &mut found);
    for krate in std::fs::read_dir(workspace().join("crates")).unwrap().map(Result::unwrap) {
        found.push(krate.path().join("Cargo.toml"));
        files_in(&krate.path().join("src"), &mut found);
    }
    found
}

#[test]
fn nothing_in_saw_listens_on_a_network_address() {
    let sources = sources();
    let listening: Vec<String> = sources
        .iter()
        .flat_map(|file| {
            let text = std::fs::read_to_string(file).unwrap();
            LISTENS_ON_A_NETWORK.iter().filter(move |word| text.contains(*word)).map(move |word| format!("{} uses {word}", file.display())).collect::<Vec<_>>()
        })
        .collect();

    assert!(sources.len() > 50, "the scan found SAW's sources");
    assert_eq!(listening, Vec::<String>::new());
}
