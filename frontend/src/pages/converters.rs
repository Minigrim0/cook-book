use wasm_bindgen::JsCast;
use web_sys::{EventTarget, HtmlInputElement, HtmlSelectElement};
use yew::{classes, html, Component, Context, Html, InputEvent};

use crate::units::{format_amount, to_metric};

pub struct ConvertersPage {
    amount: f32,
    unit: String,
}

pub enum Msg {
    AmountChanged(InputEvent),
    UnitChanged(InputEvent),
}

const IMPERIAL_UNITS: &[&str] = &[
    "oz", "lb", "cup", "tablespoon", "teaspoon", "fl oz",
];

impl Component for ConvertersPage {
    type Message = Msg;
    type Properties = ();

    fn create(_ctx: &Context<Self>) -> Self {
        ConvertersPage {
            amount: 1.0,
            unit: "cup".to_string(),
        }
    }

    fn update(&mut self, _ctx: &Context<Self>, msg: Self::Message) -> bool {
        match msg {
            Msg::AmountChanged(e) => {
                let target: Option<EventTarget> = e.target();
                if let Some(input) = target.and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                    self.amount = input.value().parse().unwrap_or(self.amount);
                }
                true
            }
            Msg::UnitChanged(e) => {
                let target: Option<EventTarget> = e.target();
                if let Some(select) = target.and_then(|t| {
                    t.dyn_into::<HtmlSelectElement>().ok()
                }) {
                    self.unit = select.value();
                }
                true
            }
        }
    }

    fn view(&self, ctx: &Context<Self>) -> Html {
        let on_amount = ctx.link().callback(Msg::AmountChanged);
        let on_unit = ctx.link().callback(Msg::UnitChanged);

        let (converted, metric_unit) = to_metric(self.amount, &self.unit);
        let result_str = format_amount(converted);
        let is_already_metric = metric_unit == self.unit;

        html! {
            <div class="p-4" style="max-width: 480px;">
                <h3>{"Unit Converter"}</h3>
                <p class="text-muted">{"Convert imperial cooking units to metric."}</p>

                <div class="mb-3">
                    <label class="form-label">{"Amount"}</label>
                    <input
                        type="number"
                        class="form-control"
                        min="0"
                        step="0.25"
                        value={self.amount.to_string()}
                        oninput={on_amount}
                    />
                </div>

                <div class="mb-4">
                    <label class="form-label">{"Unit"}</label>
                    <select class="form-select" oninput={on_unit}>
                        { for IMPERIAL_UNITS.iter().map(|&u| {
                            html! {
                                <option value={u} selected={u == self.unit}>{u}</option>
                            }
                        })}
                    </select>
                </div>

                <div class={classes!("alert", if is_already_metric { "alert-secondary" } else { "alert-success" })}>
                    if is_already_metric {
                        {format!("{} {} (already metric)", format_amount(self.amount), self.unit)}
                    } else {
                        {format!("{} {} = {} {}", format_amount(self.amount), self.unit, result_str, metric_unit)}
                    }
                </div>
            </div>
        }
    }
}
