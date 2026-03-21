/// Convert an amount + unit name from imperial to metric.
/// Returns `(converted_amount, metric_unit_name)`.
/// Units not in the table are returned unchanged.
pub fn to_metric(amount: f32, unit: &str) -> (f32, String) {
    match unit.to_lowercase().trim() {
        "oz" | "oz." | "ounce" | "ounces" => (amount * 28.3495, "g".to_string()),
        "lb" | "lbs" | "pound" | "pounds" => (amount * 453.592, "g".to_string()),
        "cup" | "cups" | "c" | "c." => (amount * 236.588, "ml".to_string()),
        "tablespoon" | "tablespoons" | "tbsp" | "tbs" | "tbsps" => (amount * 14.787, "ml".to_string()),
        "teaspoon" | "teaspoons" | "tsp" | "tsps" => (amount * 4.929, "ml".to_string()),
        "fl oz" | "fl. oz." | "fluid ounce" | "fluid ounces" => (amount * 29.5735, "ml".to_string()),
        _ => (amount, unit.to_string()),
    }
}

/// Format a float amount, stripping unnecessary trailing zeros.
/// Examples: 1.0 → "1", 1.50 → "1.5", 0.333 → "0.33"
pub fn format_amount(amount: f32) -> String {
    if amount == 0.0 {
        return String::new();
    }
    let s = format!("{:.2}", amount);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}
