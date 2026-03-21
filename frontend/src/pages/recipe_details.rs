use log::error;
use std::collections::HashSet;
use web_sys::window;
use yew::{classes, html, Component, Context, Html, MouseEvent, Properties};

use models::CompleteRecipe;

use super::services::load_recipe;
use crate::units::{format_amount, to_metric};

pub struct RecipeDetailsPage {
    recipe: Option<CompleteRecipe>,
    target_yield: Option<i32>,
    metric: bool,
    checked_steps: HashSet<i32>,
}

pub enum Msg {
    LoadRecipe,
    RecipeLoaded(Result<CompleteRecipe, String>),
    IncrementYield,
    DecrementYield,
    ToggleMetric,
    ToggleStep(i32),
    ResetSteps,
}

#[derive(Properties, PartialEq)]
pub struct Props {
    pub recipe_id: i32,
}

// ── localStorage helpers ────────────────────────────────────────────────────

fn steps_storage_key(recipe_id: i32) -> String {
    format!("cook-book:steps:{}", recipe_id)
}

fn load_checked_steps(recipe_id: i32) -> HashSet<i32> {
    window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item(&steps_storage_key(recipe_id)).ok().flatten())
        .map(|v| {
            v.split(',')
                .filter_map(|s| s.trim().parse::<i32>().ok())
                .collect()
        })
        .unwrap_or_default()
}

fn save_checked_steps(recipe_id: i32, steps: &HashSet<i32>) {
    if let Some(storage) = window().and_then(|w| w.local_storage().ok().flatten()) {
        if steps.is_empty() {
            let _ = storage.remove_item(&steps_storage_key(recipe_id));
        } else {
            let value: String = steps
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let _ = storage.set_item(&steps_storage_key(recipe_id), &value);
        }
    }
}

// ── Component ───────────────────────────────────────────────────────────────

impl Component for RecipeDetailsPage {
    type Message = Msg;
    type Properties = Props;

    fn create(ctx: &Context<Self>) -> Self {
        ctx.link().send_message(Msg::LoadRecipe);
        RecipeDetailsPage {
            recipe: None,
            target_yield: None,
            metric: false,
            checked_steps: HashSet::new(),
        }
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::LoadRecipe => {
                let callback = ctx.link().callback(Msg::RecipeLoaded);
                load_recipe(ctx.props().recipe_id, callback);
                false
            }
            Msg::RecipeLoaded(result) => {
                match result {
                    Ok(recipe) => {
                        self.target_yield = if recipe.yield_ > 0 {
                            Some(recipe.yield_)
                        } else {
                            None
                        };
                        self.checked_steps = load_checked_steps(recipe.id);
                        self.recipe = Some(recipe);
                    }
                    Err(e) => error!("Backend: {}", e),
                }
                true
            }
            Msg::IncrementYield => {
                if let Some(y) = self.target_yield.as_mut() {
                    *y += 1;
                }
                true
            }
            Msg::DecrementYield => {
                if let Some(y) = self.target_yield.as_mut() {
                    if *y > 1 {
                        *y -= 1;
                    }
                }
                true
            }
            Msg::ToggleMetric => {
                self.metric = !self.metric;
                true
            }
            Msg::ToggleStep(id) => {
                if self.checked_steps.contains(&id) {
                    self.checked_steps.remove(&id);
                } else {
                    self.checked_steps.insert(id);
                }
                if let Some(recipe) = &self.recipe {
                    save_checked_steps(recipe.id, &self.checked_steps);
                }
                true
            }
            Msg::ResetSteps => {
                self.checked_steps.clear();
                if let Some(recipe) = &self.recipe {
                    save_checked_steps(recipe.id, &self.checked_steps);
                }
                true
            }
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let recipe_times: (String, String) = if let Some(recipe) = &self.recipe {
            (
                if recipe.cook_time == -1 {
                    "-".to_string()
                } else {
                    recipe.cook_time.to_string()
                },
                if recipe.prep_time == -1 {
                    "-".to_string()
                } else {
                    recipe.prep_time.to_string()
                },
            )
        } else {
            ("-".to_string(), "-".to_string())
        };

        let image = if let Some(recipe) = &self.recipe {
            recipe
                .images
                .first()
                .map(|i| format!("data:image/jpeg;base64,{}", i))
                .unwrap_or_else(|| "/img/placeholder.jpg".to_string())
        } else {
            "/img/placeholder.jpg".to_string()
        };

        // Scale factor: target_yield / original_yield
        let scale: f32 = match (&self.recipe, self.target_yield) {
            (Some(r), Some(ty)) if r.yield_ > 0 => ty as f32 / r.yield_ as f32,
            _ => 1.0,
        };

        let on_increment = ctx.link().callback(|_: MouseEvent| Msg::IncrementYield);
        let on_decrement = ctx.link().callback(|_: MouseEvent| Msg::DecrementYield);
        let on_toggle_metric = ctx.link().callback(|_: MouseEvent| Msg::ToggleMetric);
        let on_reset_steps = ctx.link().callback(|_: MouseEvent| Msg::ResetSteps);

        html! {
            <div>
                <div class={classes!("row", "p-2")}>
                    if let Some(recipe) = &self.recipe {
                        <h1>{&recipe.name}</h1>
                        <small>{"cook: "}{&recipe_times.0}{" | preparation: "}{&recipe_times.1}</small>

                        // Serving scaler
                        if let Some(ty) = self.target_yield {
                            <div class="d-flex align-items-center gap-2 mt-2 mb-2">
                                <span class="text-muted">{"Servings:"}</span>
                                <button
                                    class="btn btn-outline-secondary btn-sm"
                                    onclick={on_decrement}
                                    disabled={ty <= 1}
                                >{"−"}</button>
                                <span class="fw-semibold">{ty}</span>
                                <button
                                    class="btn btn-outline-secondary btn-sm"
                                    onclick={on_increment}
                                >{"+"}</button>
                            </div>
                        }

                        <div class="d-flex flex-column">
                            <div class="d-flex justify-content-between align-items-start">
                                <div>
                                    // Ingredients header + metric toggle
                                    <div class="d-flex align-items-center gap-3 mb-1">
                                        <h2 class="mb-0">{"Ingredients"}</h2>
                                        <div class="form-check form-switch mb-0">
                                            <input
                                                class="form-check-input"
                                                type="checkbox"
                                                id="metric-toggle"
                                                checked={self.metric}
                                                onclick={on_toggle_metric}
                                            />
                                            <label class="form-check-label" for="metric-toggle">
                                                {"Metric"}
                                            </label>
                                        </div>
                                    </div>
                                    <ul class="list-group">
                                        { for recipe.ingredients.iter().map(|i| {
                                            if let Ok(ingredient) = i {
                                                let raw_amount = ingredient.amount * scale;
                                                let (display_amount, display_unit) = if self.metric {
                                                    to_metric(raw_amount, &ingredient.unit.name)
                                                } else {
                                                    (raw_amount, ingredient.unit.name.clone())
                                                };
                                                let amount_str = format_amount(display_amount);
                                                html! {
                                                    <li class="list-group-item">
                                                        if !amount_str.is_empty() {
                                                            {amount_str}{" "}
                                                        }
                                                        if !display_unit.is_empty() {
                                                            {display_unit}{" "}
                                                        }
                                                        {&ingredient.ingredient.name}
                                                        if let Some(details) = &ingredient.details {
                                                            <span class="text-muted ms-1">
                                                                {"("}{details}{")"}
                                                            </span>
                                                        }
                                                    </li>
                                                }
                                            } else {
                                                html! {
                                                    <li class="list-group-item text-danger">{"error"}</li>
                                                }
                                            }
                                        })}
                                    </ul>
                                </div>
                                <div class="ms-3">
                                    <img src={image.clone()} class="img-fluid float-end ms-3" alt="Recipe Image" />
                                </div>
                            </div>

                            // Steps
                            <div class="mt-4">
                                <h2>{"Steps"}</h2>
                                <ol class="list-group list-group-numbered">
                                    { for recipe.steps.iter().map(|step| {
                                        let id = step.id;
                                        let checked = self.checked_steps.contains(&id);
                                        let on_toggle = ctx.link().callback(move |_: MouseEvent| Msg::ToggleStep(id));
                                        html! {
                                            <li
                                                class={classes!(
                                                    "list-group-item",
                                                    "d-flex",
                                                    "align-items-start",
                                                    "gap-2",
                                                    if checked { "list-group-item-success" } else { "" }
                                                )}
                                                style="cursor:pointer;"
                                                onclick={on_toggle}
                                            >
                                                <span style={if checked { "text-decoration:line-through;" } else { "" }}>
                                                    {&step.description}
                                                </span>
                                            </li>
                                        }
                                    })}
                                </ol>
                                if !self.checked_steps.is_empty() {
                                    <button
                                        class="btn btn-link btn-sm text-muted mt-2 p-0"
                                        onclick={on_reset_steps}
                                    >
                                        {"Reset steps"}
                                    </button>
                                }
                            </div>
                        </div>
                    } else {
                        <div class={classes!("position-absolute", "top-50", "start-50", "translate-middle", "text-muted", "text-center")}>
                            {"Unable to load :/"}
                        </div>
                    }
                </div>
            </div>
        }
    }
}
