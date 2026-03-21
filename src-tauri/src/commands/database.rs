use diesel::RunQueryDsl;
use log::{info, error};

use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use models::SharedDatabasePool;

#[tauri::command]
/// Quit the application.
pub fn quit_app(app: tauri::AppHandle) {
    info!("Quitting application");
    app.exit(0);
}

#[tauri::command]
/// Copy the SQLite database file to a timestamped backup in the user's home directory.
/// Returns the path of the created backup file.
pub fn backup_database() -> Result<String, String> {
    use std::path::PathBuf;

    let db_path: PathBuf = models::database::database_url()?.into();
    if !db_path.exists() {
        return Err("Database file not found".to_string());
    }

    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| db_path.parent().unwrap_or(std::path::Path::new(".")).to_path_buf());

    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let backup_name = format!("cookbook_backup_{}.db", timestamp);
    let backup_path = home.join(&backup_name);

    std::fs::copy(&db_path, &backup_path)
        .map_err(|e| format!("Failed to copy database: {}", e))?;

    info!("Database backed up to {:?}", backup_path);
    Ok(backup_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn reset_database(app: tauri::AppHandle, state: tauri::State<SharedDatabasePool>) -> Result<(), String> {
    info!("Asking confirmation to reset the database");
    let pool = state.inner().clone();

    app.dialog()
        .message("Are you sure you want to reset the database?")
        .title("Reset database")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancel)
        .show(move |answer| {
            if answer {
                info!("Resetting database");
                let conn = &mut match pool.get() {
                    Ok(conn) => conn,
                    Err(e) => {
                        error!("Failed to get database connection: {}", e);
                        return;
                    }
                };

                let tables = ["recipe_ingredient", "step", "ingredient", "recipe", "image_blobs"];
                for table in &tables {
                    if let Err(e) = diesel::sql_query(format!("DELETE FROM {};", table))
                        .execute(conn)
                    {
                        error!("Failed to delete from {}: {}", table, e);
                        return;
                    }
                }
                info!("Database reset");
            } else {
                info!("Database reset cancelled");
            }
        });

    Ok(())
}
