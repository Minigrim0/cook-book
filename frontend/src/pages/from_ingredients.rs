use log::error;
use wasm_bindgen::JsCast;
use web_sys::{EventTarget, HtmlInputElement};
use yew::{classes, html, Component, Context, Html, InputEvent};
use yew_router::prelude::Link;

use models::models::Ingredient;
use models::{PaginatedIngredients, RecipeMatch};

use crate::routes::RecipeRoute;
use super::services::{find_recipes_by_ingredients, search_ingredients};

pub struct FromIngredientsPage {
    selected: Vec<(i32, String)>,
    search_query: String,
    suggestions: Vec<Ingredient>,
    show_suggestions: bool,
    matches: Vec<RecipeMatch>,
}

pub enum Msg {
    SearchChanged(InputEvent),
    SuggestionsLoaded(Result<PaginatedIngredients, String>),
    AddIngredient(i32, String),
    RemoveIngredient(i32),
    MatchesLoaded(Result<Vec<RecipeMatch>, String>),
    HideSuggestions,
}

impl Component for FromIngredientsPage {
    type Message = Msg;
    type Properties = ();

    fn create(_ctx: &Context<Self>) -> Self {
        FromIngredientsPage {
            selected: Vec::new(),
            search_query: String::new(),
            suggestions: Vec::new(),
            show_suggestions: false,
            matches: Vec::new(),
        }
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::SearchChanged(e) => {
                let target: Option<EventTarget> = e.target();
                let input = target.and_then(|t| t.dyn_into::<HtmlInputElement>().ok());
                if let Some(input) = input {
                    self.search_query = input.value();
                    if self.search_query.is_empty() {
                        self.suggestions.clear();
                        self.show_suggestions = false;
                    } else {
                        let cb = ctx.link().callback(Msg::SuggestionsLoaded);
                        search_ingredients(self.search_query.clone(), cb);
                        self.show_suggestions = true;
                    }
                }
                true
            }
            Msg::SuggestionsLoaded(result) => {
                match result {
                    Ok((ingredients, _, _)) => {
                        // Filter out already-selected ingredients
                        let selected_ids: std::collections::HashSet<i32> =
                            self.selected.iter().map(|(id, _)| *id).collect();
                        self.suggestions = ingredients
                            .into_iter()
                            .filter(|i| !selected_ids.contains(&i.id))
                            .collect();
                    }
                    Err(e) => error!("Suggestions error: {}", e),
                }
                true
            }
            Msg::AddIngredient(id, name) => {
                if !self.selected.iter().any(|(sid, _)| *sid == id) {
                    self.selected.push((id, name));
                    self.search_query.clear();
                    self.suggestions.clear();
                    self.show_suggestions = false;
                    let ids: Vec<i32> = self.selected.iter().map(|(id, _)| *id).collect();
                    let cb = ctx.link().callback(Msg::MatchesLoaded);
                    find_recipes_by_ingredients(ids, cb);
                }
                true
            }
            Msg::RemoveIngredient(id) => {
                self.selected.retain(|(sid, _)| *sid != id);
                if self.selected.is_empty() {
                    self.matches.clear();
                } else {
                    let ids: Vec<i32> = self.selected.iter().map(|(id, _)| *id).collect();
                    let cb = ctx.link().callback(Msg::MatchesLoaded);
                    find_recipes_by_ingredients(ids, cb);
                }
                true
            }
            Msg::MatchesLoaded(result) => {
                match result {
                    Ok(matches) => self.matches = matches,
                    Err(e) => error!("Matches error: {}", e),
                }
                true
            }
            Msg::HideSuggestions => {
                self.show_suggestions = false;
                true
            }
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let on_input = ctx.link().callback(Msg::SearchChanged);

        html! {
            <div class="p-3">
                <h2>{"What can I make?"}</h2>
                <p class="text-muted">{"Add the ingredients you have and we'll find matching recipes."}</p>

                // Search box + suggestions
                <div class="position-relative mb-3" style="max-width: 420px;">
                    <div class="input-group">
                        <span class="input-group-text">{"Ingredient"}</span>
                        <input
                            type="text"
                            class="form-control"
                            placeholder="e.g. carrot, egg, flour…"
                            value={self.search_query.clone()}
                            oninput={on_input}
                        />
                    </div>
                    if self.show_suggestions && !self.suggestions.is_empty() {
                        <ul class="list-group position-absolute w-100 shadow-sm" style="z-index:1000; top:100%;">
                            { for self.suggestions.iter().map(|i| {
                                let id = i.id;
                                let name = i.name.clone();
                                let on_click = ctx.link().callback(move |_| Msg::AddIngredient(id, name.clone()));
                                html! {
                                    <li
                                        class="list-group-item list-group-item-action"
                                        style="cursor:pointer;"
                                        onclick={on_click}
                                    >
                                        {&i.name}
                                    </li>
                                }
                            })}
                        </ul>
                    }
                </div>

                // Selected ingredient chips
                if !self.selected.is_empty() {
                    <div class="d-flex flex-wrap gap-2 mb-4">
                        { for self.selected.iter().map(|(id, name)| {
                            let id = *id;
                            let on_remove = ctx.link().callback(move |_| Msg::RemoveIngredient(id));
                            html! {
                                <span class="badge bg-primary d-flex align-items-center gap-1 fs-6 fw-normal px-3 py-2">
                                    {name}
                                    <button
                                        type="button"
                                        class="btn-close btn-close-white ms-1"
                                        style="font-size:0.6rem;"
                                        onclick={on_remove}
                                        aria-label="Remove"
                                    />
                                </span>
                            }
                        })}
                    </div>
                }

                // Results
                if !self.selected.is_empty() {
                    <h4 class="mb-3">
                        {"Matching recipes "}
                        <span class="badge bg-secondary">{self.matches.len()}</span>
                    </h4>
                    if self.matches.is_empty() {
                        <p class="text-muted">{"No recipes found with those ingredients."}</p>
                    } else {
                        <div class="list-group" style="max-width: 640px;">
                            { for self.matches.iter().map(|m| {
                                let pct = (m.have_count as f32 / m.total_count as f32 * 100.0) as u32;
                                let bar_class = if pct >= 80 { "bg-success" } else if pct >= 50 { "bg-warning" } else { "bg-danger" };
                                html! {
                                    <Link<RecipeRoute>
                                        classes={classes!("list-group-item", "list-group-item-action")}
                                        to={RecipeRoute::RecipeDetails { id: m.id }}
                                    >
                                        <div class="d-flex justify-content-between align-items-center mb-1">
                                            <span class="fw-semibold">{&m.name}</span>
                                            <small class="text-muted">{m.have_count}{"/"}{m.total_count}{" ingredients"}</small>
                                        </div>
                                        <div class="progress" style="height: 6px;">
                                            <div
                                                class={classes!("progress-bar", bar_class)}
                                                style={format!("width: {}%", pct)}
                                            />
                                        </div>
                                    </Link<RecipeRoute>>
                                }
                            })}
                        </div>
                    }
                }
            </div>
        }
    }
}
