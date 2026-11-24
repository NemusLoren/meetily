use log::info;
use tauri::{AppHandle, Emitter, Manager};

use super::manager::{key_for, DatabaseManager, DB_FILE, DB_LOCKED};
use crate::secure_file;
use crate::state::AppState;

/// Initialize database on app startup
/// Handles first launch detection and conditional initialization
pub async fn initialize_database_on_startup(app: &AppHandle) -> Result<(), String> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?;

    // Cartella dei file temporanei in chiaro (decifrati al volo per FFmpeg): ripulita a ogni avvio,
    // così un arresto anomalo non lascia audio in chiaro sul disco.
    secure_file::set_temp_dir(app_data_dir.join("tmp"));
    secure_file::sweep_temp_dir();

    // Lo stato dell'app esiste sempre: finché il database è cifrato e bloccato (o non c'è ancora)
    // contiene un guscio che restituisce errori normali. Il database vero viene agganciato dopo.
    let shell = DatabaseManager::shell().map_err(|e| format!("Failed to prepare database state: {}", e))?;
    app.manage(AppState { db_manager: shell });

    // Check if this is the first launch (no database exists yet)
    let is_first_launch = DatabaseManager::is_first_launch(app)
        .await
        .map_err(|e| format!("Failed to check first launch status: {}", e))?;

    if is_first_launch {
        info!("First launch detected - will notify window when ready");

        // Delay event emission to ensure window is ready and React listeners are registered
        let app_handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
            app_handle
                .emit("first-launch-detected", ())
                .expect("Failed to emit first-launch-detected event");
            info!("Emitted first-launch-detected after delay");
        });
    } else {
        let db_path = app_data_dir.join(DB_FILE);
        match key_for(&app_data_dir, &db_path) {
            Err(sqlx::Error::Configuration(msg)) if msg.to_string() == DB_LOCKED => {
                // Database cifrato: si apre dopo lo sblocco con la password master
                info!("Database cifrato: in attesa dello sblocco");
            }
            Err(e) => return Err(format!("Failed to check database protection: {}", e)),
            Ok(_) => {
                let db_manager = DatabaseManager::new_from_app_handle(app)
                    .await
                    .map_err(|e| format!("Failed to initialize database manager: {}", e))?;
                app.state::<AppState>().db_manager.attach_from(&db_manager);
                info!("Database initialized successfully");
            }
        }
    }

    Ok(())
}
