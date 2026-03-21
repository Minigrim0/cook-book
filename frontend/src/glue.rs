use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/public/glue.js")]
extern "C" {
    #[wasm_bindgen(js_name = recipe_load_path, catch)]
    pub async fn recipe_load_path() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = get_recipe_meta_information, catch)]
    pub async fn get_recipe_meta() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = filter_ingredients, catch)]
    pub async fn filter_ingredients(
        pattern: String,
        limit: i32,
        offset: i32,
    ) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = filter_recipes, catch)]
    pub async fn filter_recipes(
        pattern: String,
        limit: i32,
        offset: i32,
    ) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = load_recipe, catch)]
    pub async fn load_recipe(
        recipe_id: i32,
    ) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = reset_database, catch)]
    pub async fn reset_database() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = get_job_status, catch)]
    pub async fn get_job_status(job_id: i32) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = get_recipe_image, catch)]
    pub async fn get_recipe_image(recipe_id: i32) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = import_from_url, catch)]
    pub async fn import_from_url(url: String) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = quit_app, catch)]
    pub async fn quit_app() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = backup_database, catch)]
    pub async fn backup_database() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = find_recipes_by_ingredients, catch)]
    pub async fn find_recipes_by_ingredients(ingredient_ids: JsValue) -> Result<JsValue, JsValue>;
}
