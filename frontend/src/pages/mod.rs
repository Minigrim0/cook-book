mod admin;
mod converters;
mod default;
mod from_ingredients;
mod ingredients_list;
mod loader;
mod recipe_details;
mod recipes_list;
mod services;
mod timer;

pub use converters::ConvertersPage;
pub use default::DefaultPage;
pub use from_ingredients::FromIngredientsPage;
pub use ingredients_list::IngredientsPage;
pub use loader::LoaderPage;
pub use recipe_details::RecipeDetailsPage;
pub use recipes_list::RecipesPage;
pub use timer::TimerPage;
pub mod admin_pages {
    pub use super::admin::AdminIngredientDetail;
    pub use super::admin::AdminIngredientList;
    pub use super::admin::AdminRecipeList;
    pub use super::admin::AdminRoot;
    pub use super::admin::AdminUnitList;
}
