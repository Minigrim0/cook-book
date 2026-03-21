use log::{info, warn};
use wasm_bindgen::JsCast;
use web_sys::{EventTarget, HtmlInputElement};
use yew::{classes, html, Component, Context, Html, InputEvent};
use gloo_timers::callback::Interval;
use models::JobWithLogs;

use crate::glue::{import_from_url, recipe_load_path, get_job_status};

pub enum Msg {
    FolderSelect,
    UrlChanged(InputEvent),
    UrlImport,
    UrlImportDone(Result<String, String>),
    AddJobId(i32),
    UpdateJobs,
    SetJobs(Vec<JobWithLogs>),
}

pub struct LoaderPage {
    job_ids: Vec<i32>,
    jobs: Vec<JobWithLogs>,
    url_input: String,
    url_status: Option<Result<String, String>>,
    _interval: Interval,
}

impl Component for LoaderPage {
    type Message = Msg;
    type Properties = ();

    fn create(ctx: &Context<Self>) -> Self {
        let link = ctx.link().clone();
        let interval = Interval::new(500, move || link.send_message(Msg::UpdateJobs));
        Self {
            job_ids: Vec::new(),
            jobs: Vec::new(),
            url_input: String::new(),
            url_status: None,
            _interval: interval,
        }
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::FolderSelect => {
                info!("Loading from a folder");
                ctx.link().send_future(async {
                    match recipe_load_path().await {
                        Ok(response) => {
                            let id: i32 = match serde_wasm_bindgen::from_value(response)
                                .map_err(|e| format!("Conversion error: {}", e))
                            {
                                Ok(id) => id,
                                Err(e) => {
                                    warn!("Error loading recipe: {}", e);
                                    return Msg::AddJobId(-1);
                                }
                            };
                            Msg::AddJobId(id)
                        }
                        Err(err) => {
                            warn!("{:?}", err);
                            Msg::AddJobId(-1)
                        }
                    }
                });
                false
            }
            Msg::UrlChanged(e) => {
                let target: Option<EventTarget> = e.target();
                if let Some(input) = target.and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                    self.url_input = input.value();
                }
                self.url_status = None;
                true
            }
            Msg::UrlImport => {
                let url = self.url_input.trim().to_string();
                if url.is_empty() {
                    return false;
                }
                self.url_status = None;
                ctx.link().send_future(async move {
                    match import_from_url(url).await {
                        Ok(v) => {
                            let name: String = serde_wasm_bindgen::from_value(v)
                                .unwrap_or_else(|_| "Recipe".to_string());
                            Msg::UrlImportDone(Ok(name))
                        }
                        Err(e) => {
                            let msg: String = serde_wasm_bindgen::from_value(e)
                                .unwrap_or_else(|_| "Unknown error".to_string());
                            Msg::UrlImportDone(Err(msg))
                        }
                    }
                });
                true
            }
            Msg::UrlImportDone(result) => {
                self.url_status = Some(result);
                true
            }
            Msg::AddJobId(id) => {
                if id != -1 {
                    self.job_ids.push(id);
                    ctx.link().send_message(Msg::UpdateJobs);
                }
                true
            }
            Msg::UpdateJobs => {
                let job_ids = self.job_ids.clone();
                ctx.link().send_future(async move {
                    let mut jobs = Vec::new();
                    for id in job_ids {
                        if let Ok(response) = get_job_status(id).await {
                            if let Ok(job) = serde_wasm_bindgen::from_value(response) {
                                jobs.push(job);
                            }
                        }
                    }
                    Msg::SetJobs(jobs)
                });
                false
            }
            Msg::SetJobs(jobs) => {
                self.jobs = jobs;
                true
            }
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let on_folder_select = ctx.link().callback(|_| Msg::FolderSelect);
        let on_url_change = ctx.link().callback(Msg::UrlChanged);
        let on_url_import = ctx.link().callback(|_| Msg::UrlImport);

        html! {
            <div class={classes!("p-4")}>
                <h3>{"Load Recipes"}</h3>
                <p class="text-muted">{"Import recipes from a folder or a URL."}</p>

                // Folder import
                <div class="mb-4">
                    <h5>{"From folder"}</h5>
                    <p class="text-muted small">{"Select a folder containing recipe.json files."}</p>
                    <button class="btn btn-primary" onclick={on_folder_select}>
                        <i class="bi bi-folder2-open me-2"></i>{"Select folder"}
                    </button>
                </div>

                // URL import
                <div class="mb-4">
                    <h5>{"From URL"}</h5>
                    <p class="text-muted small">
                        {"Paste a recipe URL. The page must include JSON-LD Schema.org Recipe markup \
                        (supported by most food blogs)."}
                    </p>
                    <div class="input-group" style="max-width: 600px;">
                        <input
                            type="url"
                            class="form-control"
                            placeholder="https://example.com/chocolate-cake"
                            value={self.url_input.clone()}
                            oninput={on_url_change}
                        />
                        <button
                            class="btn btn-primary"
                            onclick={on_url_import}
                            disabled={self.url_input.trim().is_empty()}
                        >
                            {"Import"}
                        </button>
                    </div>
                    if let Some(status) = &self.url_status {
                        <div class={classes!("mt-2", "alert", if status.is_ok() { "alert-success" } else { "alert-danger" })}>
                            {match status {
                                Ok(name) => format!("Imported: \"{}\"", name),
                                Err(e) => format!("Error: {}", e),
                            }}
                        </div>
                    }
                </div>

                // Active jobs
                if !self.job_ids.is_empty() {
                    <div>
                        <h5>{"Active Jobs"}</h5>
                        {for self.jobs.iter().map(|job| {
                            let last_log = job.logs.last();
                            html! {
                                <div class="card mb-2" style="max-width: 600px;">
                                    <div class="card-body">
                                        <div class="d-flex justify-content-between">
                                            <span>{"Job #"}{job.job.id}</span>
                                            <span class="badge bg-secondary">{&job.job.status}</span>
                                        </div>
                                        <div class="progress mt-2">
                                            <div
                                                class="progress-bar"
                                                role="progressbar"
                                                style={format!("width: {}%", job.job.progress * 100.0)}
                                            >
                                                {format!("{:.0}%", job.job.progress * 100.0)}
                                            </div>
                                        </div>
                                        if let Some(log) = last_log {
                                            <small class="text-muted mt-1 d-block">{&log.log_entry}</small>
                                        }
                                    </div>
                                </div>
                            }
                        })}
                    </div>
                }
            </div>
        }
    }
}
