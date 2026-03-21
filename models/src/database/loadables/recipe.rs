use log::warn;
use diesel::prelude::*;
use std::collections::HashMap;

use crate::models::Recipe;
use crate::database::SharedDatabasePool;
use crate::RecipeMatch;

pub fn get_recipe(recipe_id: i32, pool: &SharedDatabasePool) -> Result<Recipe, String> {
    use crate::schema::recipe::dsl::*;

    let conn = &mut pool.get().map_err(|e| e.to_string())?;
    match recipe
        .select(Recipe::as_select())
        .find(recipe_id)
        .first(conn)
        .optional() {
            Ok(Some(r)) => Ok(r),
            Ok(None) => Err("No recipe found".to_string()),
            Err(e) => Err(format!("Unable to load recipe: {}", e.to_string()))
        }
}

pub fn count_recipes(pool: &SharedDatabasePool) -> Result<usize, String> {
    use crate::schema::recipe::dsl::*;

    let conn = &mut pool.get().map_err(|e| e.to_string())?;

    match recipe
        .select(Recipe::as_select())
        .load(conn) {
            Ok(data) => Ok(data.len()),
            Err(e) => {
                warn!("Unable to load recipes: {}", e.to_string());
                Err(format!("Unable to load recipe: {}", e.to_string()))
            }
        }
}

/// Returns recipes ranked by what fraction of `ingredient_ids` they use.
/// Only recipes that use at least one of the supplied ingredients are included.
pub fn find_recipes_by_ingredients(
    ingredient_ids: &[i32],
    pool: &SharedDatabasePool,
) -> Result<Vec<RecipeMatch>, String> {
    use crate::schema::recipe_ingredient::dsl as ri;
    use crate::schema::recipe::dsl as r;

    if ingredient_ids.is_empty() {
        return Ok(Vec::new());
    }

    let ids_set: std::collections::HashSet<i32> = ingredient_ids.iter().copied().collect();
    let conn = &mut pool.get().map_err(|e| e.to_string())?;

    // Load (recipe_id, ingredient_id) pairs for all recipes
    let pairs: Vec<(i32, i32)> = ri::recipe_ingredient
        .select((ri::recipe_id, ri::ingredient_id))
        .load::<(i32, i32)>(conn)
        .map_err(|e| e.to_string())?;

    // Count have/total per recipe
    let mut counts: HashMap<i32, (i32, i32)> = HashMap::new();
    for (recipe_id, ingredient_id) in &pairs {
        let entry = counts.entry(*recipe_id).or_insert((0, 0));
        entry.1 += 1;
        if ids_set.contains(ingredient_id) {
            entry.0 += 1;
        }
    }

    // Filter to recipes with at least one match, sort by ratio desc, limit 50
    let mut matches: Vec<(i32, i32, i32)> = counts
        .into_iter()
        .filter(|(_, (have, _))| *have > 0)
        .map(|(rid, (have, total))| (rid, have, total))
        .collect();
    matches.sort_by(|a, b| {
        let ra = a.1 as f32 / a.2 as f32;
        let rb = b.1 as f32 / b.2 as f32;
        rb.partial_cmp(&ra).unwrap_or(std::cmp::Ordering::Equal)
    });
    matches.truncate(50);

    // Load recipe names for the matched IDs
    let match_ids: Vec<i32> = matches.iter().map(|(rid, _, _)| *rid).collect();
    let recipes: Vec<Recipe> = r::recipe
        .select(Recipe::as_select())
        .filter(r::id.eq_any(&match_ids))
        .load(conn)
        .map_err(|e| e.to_string())?;

    let recipe_map: HashMap<i32, String> = recipes.into_iter().map(|rec| (rec.id, rec.name)).collect();

    let result = matches
        .into_iter()
        .filter_map(|(rid, have, total)| {
            recipe_map.get(&rid).map(|name| RecipeMatch {
                id: rid,
                name: name.clone(),
                have_count: have,
                total_count: total,
            })
        })
        .collect();

    Ok(result)
}

pub fn filter_recipes(pattern: String, pool: &SharedDatabasePool) -> Result<Vec<Recipe>, String> {
    use crate::schema::recipe::dsl::*;

    let conn = &mut pool.get().map_err(|e| e.to_string())?;

    match recipe
        .select(Recipe::as_select())
        .filter(name.like(format!("%{}%", pattern)))
        .load(conn)
    {
        Ok(data) => Ok(data),
        Err(e) => {
            warn!("unable to filter recipes: {}", e.to_string());
            Err(format!("unable to filter recipes: {}", e.to_string()))
        }
    }
}
