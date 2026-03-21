use tauri;
use tauri_plugin_dialog::DialogExt;
use log::{info, warn};

use models::insertables::{NewJob, DBWrapped};
use models::database::job;
use models::models::Updateable;
use crate::loader;
use models::SharedDatabasePool;

#[tauri::command]
pub fn load_path(app: tauri::AppHandle, state: tauri::State<SharedDatabasePool>) -> Option<i32> {
    info!("Invoking dialog to load a folder");
    let db_pool = state.inner().clone();

    // Create a new job to load the folder
    let job = NewJob {
        status: "picking folder".to_string(),
        progress: 0.0,
        details: Some("waiting for the user to pick a folder".to_string()),
        created_at: chrono::Utc::now().naive_utc(),
        updated_at: chrono::Utc::now().naive_utc(),
    };
    let job_id = job.save(&db_pool).ok();

    app.dialog().file().pick_folder(move |folder| match folder {
        Some(folder_path) => {
            let path = match folder_path.into_path() {
                Ok(p) => p,
                Err(e) => {
                    warn!("Invalid folder path: {}", e);
                    return;
                }
            };

            // Update job status
            if let Some(id) = job_id {
                let job = job::get_job(id, &db_pool).ok();

                if let Some(mut job) = job {
                    job.status = "loading".to_string();
                    job.details = Some("loading recipes".to_string());
                    job.update(&db_pool).unwrap();
                }
            }

            loader::load_folder(path, job_id, db_pool);
        }
        None => warn!("Canceled folder loading"),
    });

    job_id
}
