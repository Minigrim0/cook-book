//! Fetch a recipe from a URL and import it into the database.
//! Supports JSON-LD `@type: Recipe` (the dominant format for food blogs).

use log::{info, warn};
use serde_json::Value;

use models::SharedDatabasePool;
use models::insertables::{NewRecipe, DBWrapped};

use super::parsers::{parse_author, parse_category, parse_ingredients, parse_instructions, parse_rating};

/// Download HTML from `url` and extract a JSON-LD Recipe node.
pub async fn fetch_recipe_json(url: &str) -> Result<Value, String> {
    info!("Fetching recipe from URL: {}", url);

    let html = reqwest::get(url)
        .await
        .map_err(|e| format!("Network error: {}", e))?
        .text()
        .await
        .map_err(|e| format!("Failed to read response: {}", e))?;

    extract_recipe_json(&html)
        .ok_or_else(|| "No JSON-LD Recipe found on this page. \
            The site may not use Schema.org markup.".to_string())
}

/// Parse `html` and return the first JSON-LD node whose `@type` is `"Recipe"`.
fn extract_recipe_json(html: &str) -> Option<Value> {
    use scraper::{Html, Selector};

    let document = Html::parse_document(html);
    let selector = Selector::parse("script[type='application/ld+json']").ok()?;

    for element in document.select(&selector) {
        let text = element.text().collect::<String>();
        if let Ok(json) = serde_json::from_str::<Value>(&text) {
            if let Some(recipe) = find_recipe_node(json) {
                return Some(normalise_recipe(recipe));
            }
        }
    }
    None
}

/// Recursively search a JSON-LD value for a node with `@type == "Recipe"`.
fn find_recipe_node(value: Value) -> Option<Value> {
    match &value {
        Value::Object(map) => {
            let type_matches = map.get("@type").map_or(false, |t| match t {
                Value::String(s) => s == "Recipe",
                Value::Array(arr) => arr.iter().any(|v| v.as_str() == Some("Recipe")),
                _ => false,
            });
            if type_matches {
                return Some(value);
            }
            // Search inside a @graph wrapper (common in many food sites)
            if let Some(Value::Array(graph)) = map.get("@graph") {
                for item in graph {
                    if let Some(found) = find_recipe_node(item.clone()) {
                        return Some(found);
                    }
                }
            }
            None
        }
        Value::Array(arr) => {
            for item in arr {
                if let Some(found) = find_recipe_node(item.clone()) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

/// Normalise a raw JSON-LD Recipe node so it matches the structure
/// the existing parsers already understand. Flattens HowToStep/HowToSection
/// objects in `recipeInstructions` to plain strings.
fn normalise_recipe(mut recipe: Value) -> Value {
    if let Some(instructions) = recipe.get("recipeInstructions").cloned() {
        let flat: Vec<Value> = flatten_instructions(&instructions);
        recipe["recipeInstructions"] = Value::Array(flat);
    }
    recipe
}

fn flatten_instructions(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(arr) => {
            let mut out = Vec::new();
            for item in arr {
                match item {
                    Value::String(_) => out.push(item.clone()),
                    Value::Object(map) => {
                        let type_ = map.get("@type").and_then(|v| v.as_str()).unwrap_or("");
                        if type_ == "HowToSection" {
                            if let Some(nested) = map.get("itemListElement") {
                                out.extend(flatten_instructions(nested));
                            }
                        } else {
                            // HowToStep or unknown: grab text/name/description
                            let text = map.get("text")
                                .or_else(|| map.get("name"))
                                .or_else(|| map.get("description"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            if !text.is_empty() {
                                out.push(Value::String(text));
                            }
                        }
                    }
                    _ => {}
                }
            }
            out
        }
        Value::String(_) => vec![value.clone()],
        _ => vec![],
    }
}

/// Import a recipe from `url` into the database. Returns the recipe name.
pub async fn import_recipe_from_url(url: &str, pool: SharedDatabasePool) -> Result<String, String> {
    let recipe_json = fetch_recipe_json(url).await?;
    save_recipe_json(&recipe_json, &pool)
}

/// Persist a normalised JSON-LD Recipe value to the database (no local images).
pub fn save_recipe_json(recipe_json: &Value, pool: &SharedDatabasePool) -> Result<String, String> {
    let author_id = parse_author(recipe_json, pool);
    let rating_id = parse_rating(recipe_json, pool);
    let cat_id    = parse_category(recipe_json, pool);

    let mut recipe = NewRecipe::new(recipe_json);
    if let Some(id) = author_id { recipe.author_id = id; }
    if let Some(id) = rating_id { recipe.rating_id = id; }
    if let Some(id) = cat_id   { recipe.category_id = id; }

    let recipe_name = recipe.name.clone();
    let recipe_id = recipe.exists(pool)
        .ok_or(())
        .or_else(|_| recipe.save(pool))
        .map_err(|e| format!("Unable to save recipe '{}': {}", recipe_name, e))?;

    if let Some(ingredients) = recipe_json.get("recipeIngredient") {
        parse_ingredients(ingredients, recipe_id, pool);
    } else {
        warn!("No recipeIngredient field for '{}'", recipe_name);
    }

    if let Some(steps) = recipe_json.get("recipeInstructions") {
        parse_instructions(steps, recipe_id, pool);
    } else {
        warn!("No recipeInstructions field for '{}'", recipe_name);
    }

    Ok(recipe_name)
}
