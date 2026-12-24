pub mod commands;
pub mod db;
pub mod dictionaries;
pub mod export;
pub mod i18n;
pub mod images;
pub mod models;
pub mod queries;
pub mod report;
pub mod settings;
pub mod text;

pub fn run() {
    use db::{AppPaths, AppState};
    use std::sync::{Arc, Mutex, RwLock};
    use tauri::Manager;
    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let config_dir = app.path().app_config_dir()?;
            let paths = AppPaths {
                data_dir,
                config_dir,
            };
            let _ = std::fs::create_dir_all(&paths.data_dir);
            let _ = std::fs::create_dir_all(paths.images_dir());
            let lang = settings::read_lang(&paths.config_dir);
            match db::open_database(&paths.db_path(), lang) {
                Ok(conn) => {
                    let state = AppState {
                        db: Arc::new(Mutex::new(conn)),
                        lang: Arc::new(RwLock::new(lang)),
                        paths,
                    };
                    app.manage(state);
                }
                Err(err) => {
                    let message = err.message;
                    let handle = app.handle().clone();
                    let _ = std::thread::spawn(move || {
                        handle
                            .dialog()
                            .message(message)
                            .title("Rack")
                            .kind(MessageDialogKind::Error)
                            .blocking_show();
                    })
                    .join();
                    std::process::exit(1);
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_language,
            commands::backup_database,
            commands::list_stock,
            commands::create_item,
            commands::update_item,
            commands::delete_item,
            commands::preview_image,
            commands::replenish_item,
            commands::issue_items,
            commands::list_operations,
            commands::cancel_operation,
            commands::search_dictionary,
            commands::search_items,
            commands::search_recipients,
            commands::search_suppliers,
            commands::search_positions,
            commands::list_dictionary,
            commands::rename_dictionary_entry,
            commands::delete_dictionary_entry,
            commands::get_report,
            commands::export_excel,
        ]);

    builder
        .run(tauri::generate_context!())
        .expect("error while running Rack");
}

#[cfg(test)]
pub mod test_util {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    pub fn temp_test_dir(tag: &str) -> PathBuf {
        let index = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("rack-test-{tag}-{}-{index}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp test dir");
        path
    }
}
