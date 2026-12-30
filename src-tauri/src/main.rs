#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod agents;
mod backup;
mod commands;
mod datapackage;
mod desktop;
mod extensions;
#[cfg(windows)]
mod https;
mod library;
mod quota;
mod resources;
mod storage;
mod update;
mod usage;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--claude-statusline") {
        if let Err(error) = quota::claude::statusline() {
            eprintln!("AgentDeck status line: {error:?}");
            std::process::exit(1)
        }
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--verify-install") {
        if std::env::args().nth(2).as_deref() != Some(env!("CARGO_PKG_VERSION")) {
            std::process::exit(1);
        }
        return;
    }
    let api = commands::bindings();
    if std::env::args().nth(1).as_deref() == Some("--export") {
        api.export(
            specta_typescript::Typescript::default(),
            concat!(env!("CARGO_MANIFEST_DIR"), "/../src/generated/bindings.ts"),
        )
        .unwrap();
        return;
    }
    desktop::run(api);
}
