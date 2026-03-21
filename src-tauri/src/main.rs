// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use log::info;
use tauri::Manager;
use tauri::tray::{TrayIconBuilder, TrayIconEvent, MouseButton, MouseButtonState};
use simplelog::{Config, LevelFilter, SimpleLogger};
use std::error::Error;
use models::SharedDatabasePool;
use std::sync::Arc;

mod commands;
mod loader;
mod parser;

#[cfg(test)]
mod tests;

fn main() -> Result<(), Box<dyn Error>> {
    let _ = SimpleLogger::init(LevelFilter::Info, Config::default());
    info!("Starting Cook Book");

    // Initialize the SQLite connection pool
    let db_pool: SharedDatabasePool = Arc::new(models::database::get_connection_pool()
        .expect("Failed to create pool"));

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(db_pool)
        .setup(|app| {
            let app_handle = app.handle().clone();
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .on_tray_icon_event(move |_tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(window) = app_handle.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::load_path,
            commands::import_from_url,
            commands::recipe_meta,
            commands::filter_recipes,
            commands::load_recipe,
            commands::find_recipes_by_ingredients,
            commands::filter_ingredients,
            commands::reset_database,
            commands::quit_app,
            commands::backup_database,
            commands::get_job_status,
            commands::get_recipe_image,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");

    Ok(())
}
