pub mod app_state;
pub mod application;
pub mod commands;
pub mod domain;
pub mod infrastructure;

use specta_typescript::Typescript;
use tauri::Manager;
use tauri_specta::{Builder, collect_commands, collect_events};

use crate::app_state::AppState;
use crate::commands::events::DataChanged;
use crate::commands::settings::{get_settings, update_settings};

fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![get_settings, update_settings])
        .events(collect_events![DataChanged])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    builder
        .export(Typescript::default(), "../src/lib/bindings.ts")
        .expect("Failed to export TypeScript bindings");

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;

            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("resolve macOS app_data_dir");
            let state = AppState::initialize(&app_data_dir)
                .expect("initialize Morrow database and application state");
            app.manage(state);

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_typescript_bindings() {
        let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let out_path = manifest_dir.join("../src/lib/bindings.ts");
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).expect("create src/lib dir");
        }
        specta_builder()
            .export(Typescript::default(), out_path)
            .expect("export TypeScript bindings");
    }
}
