use log::{error, trace};
use models::{CompleteRecipe, PaginatedIngredients, PaginatedRecipe, RecipeMatch};
use wasm_bindgen_futures::spawn_local;
use yew::Callback;

use crate::{errors::RecipeError, glue};

/// Spawns a future on the yew runtime to filter the list of ingredients from the backend
pub fn filter_ingredients(
    pattern: String,
    page: i32,
    callback: Callback<Result<PaginatedIngredients, RecipeError>>,
) {
    spawn_local(async move {
        match glue::filter_ingredients(pattern, 24, page * 24).await {
            Ok(response) => {
                let data: Result<PaginatedIngredients, RecipeError> =
                    serde_wasm_bindgen::from_value(response)
                        .map_err(|_| RecipeError::DeserializationFailed);
                callback.emit(data);
            }
            Err(e) => {
                callback.emit(Err(serde_wasm_bindgen::from_value(e).unwrap()));
            }
        }
    });
}

/// Spawns a future on the yew runtime to filter the list of recipes from the backend
pub fn filter_recipes(
    pattern: String,
    page: i32,
    callback: Callback<Result<PaginatedRecipe, RecipeError>>,
) {
    spawn_local(async move {
        match glue::filter_recipes(pattern, 24, page * 24).await {
            Ok(response) => {
                trace!("Successfully loaded recipe list, converting");
                let data: Result<PaginatedRecipe, RecipeError> =
                    serde_wasm_bindgen::from_value(response)
                        .map_err(|_| RecipeError::DeserializationFailed);
                callback.emit(data);
            }
            Err(e) => callback.emit(Err(serde_wasm_bindgen::from_value(e).unwrap())),
        }
    });
}

/// Spawns a future on the yew runtime to load a recipe from the backend
pub fn load_recipe(recipe_id: i32, callback: Callback<Result<CompleteRecipe, String>>) {
    spawn_local(async move {
        match glue::load_recipe(recipe_id).await {
            Ok(response) => {
                trace!("Successfully loaded recipe, converting");
                let data: Result<CompleteRecipe, String> = serde_wasm_bindgen::from_value(response)
                    .map_err(|e| format!("Conversion error: {}", e.to_string()));
                callback.emit(data);
            }
            Err(e) => {
                error!("Error calling load_recipe: {:?}", e);
                callback.emit(Err(serde_wasm_bindgen::from_value(e).unwrap()));
            }
        }
    });
}

/// Spawns a future on the yew runtime to search ingredients (small limit, for typeahead)
pub fn search_ingredients(
    pattern: String,
    callback: Callback<Result<PaginatedIngredients, String>>,
) {
    spawn_local(async move {
        match glue::filter_ingredients(pattern, 8, 0).await {
            Ok(response) => {
                let data: Result<PaginatedIngredients, String> =
                    serde_wasm_bindgen::from_value(response)
                        .map_err(|e| format!("Conversion error: {}", e));
                callback.emit(data);
            }
            Err(e) => callback.emit(Err(serde_wasm_bindgen::from_value(e).unwrap())),
        }
    });
}

/// Spawns a future on the yew runtime to find recipes matching a set of ingredient IDs
pub fn find_recipes_by_ingredients(
    ingredient_ids: Vec<i32>,
    callback: Callback<Result<Vec<RecipeMatch>, String>>,
) {
    spawn_local(async move {
        let js_ids = serde_wasm_bindgen::to_value(&ingredient_ids).unwrap();
        match glue::find_recipes_by_ingredients(js_ids).await {
            Ok(response) => {
                let data: Result<Vec<RecipeMatch>, String> =
                    serde_wasm_bindgen::from_value(response)
                        .map_err(|e| format!("Conversion error: {}", e));
                callback.emit(data);
            }
            Err(e) => callback.emit(Err(serde_wasm_bindgen::from_value(e).unwrap())),
        }
    });
}

/// Spawns a future on the yew runtime to load a recipe image from the backend
pub fn get_recipe_image(recipe_id: i32, callback: Callback<(i32, Result<String, RecipeError>)>) {
    spawn_local(async move {
        match glue::get_recipe_image(recipe_id).await {
            Ok(response) => callback.emit((
                recipe_id,
                serde_wasm_bindgen::from_value(response)
                    .map_err(|_| RecipeError::DeserializationFailed),
            )),
            Err(e) => callback.emit((recipe_id, Err(serde_wasm_bindgen::from_value(e).unwrap()))),
        };
    });
}

