use log::info;
use models::SharedDatabasePool;

use crate::parser::web_parser::import_recipe_from_url;

#[tauri::command]
/// Fetches a recipe from a URL, extracts JSON-LD Schema.org Recipe data,
/// and saves it to the database. Returns the imported recipe name on success.
pub async fn import_from_url(
    state: tauri::State<'_, SharedDatabasePool>,
    url: String,
) -> Result<String, String> {
    info!("Importing recipe from URL: {}", url);
    let pool = state.inner().clone();
    import_recipe_from_url(&url, pool).await
}
