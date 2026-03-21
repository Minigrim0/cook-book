use log::error;
use regex::Regex;
use serde_json::json;
use lazy_static::lazy_static;

use models::SharedDatabasePool;

use models::insertables::{
    NewIngredient, NewRecipeIngredient, NewUnit, DBWrapped,
};

// ── Unicode fraction normalisation ──────────────────────────────────────────

fn normalise_unicode_fractions(s: &str) -> String {
    s.replace('½', "1/2")
     .replace('⅓', "1/3")
     .replace('⅔', "2/3")
     .replace('¼', "1/4")
     .replace('¾', "3/4")
     .replace('⅕', "1/5")
     .replace('⅖', "2/5")
     .replace('⅗', "3/5")
     .replace('⅘', "4/5")
     .replace('⅙', "1/6")
     .replace('⅛', "1/8")
     .replace('⅜', "3/8")
     .replace('⅝', "5/8")
     .replace('⅞', "7/8")
}

// ── Unit normalisation table ─────────────────────────────────────────────────

fn normalize_units(unit: &str) -> String {
    match unit.to_lowercase().trim() {
        "tbsp" | "tbs" | "tbsps" | "tablespoons" => "tablespoon".to_string(),
        "tsp" | "tsps" | "teaspoons" => "teaspoon".to_string(),
        "c" | "c." | "cups" => "cup".to_string(),
        "oz." | "ounce" | "ounces" => "oz".to_string(),
        "lb" | "lbs" | "pound" | "pounds" => "lb".to_string(),
        "g" | "gram" | "grams" => "g".to_string(),
        "kg" | "kilogram" | "kilograms" => "kg".to_string(),
        "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" => "ml".to_string(),
        "l" | "liter" | "liters" | "litre" | "litres" => "l".to_string(),
        "dl" | "deciliter" | "deciliters" => "dl".to_string(),
        "fl oz" | "fl. oz." | "fluid ounce" | "fluid ounces" => "fl oz".to_string(),
        "pt" | "pint" | "pints" => "pt".to_string(),
        "qt" | "quart" | "quarts" => "qt".to_string(),
        "gal" | "gallon" | "gallons" => "gal".to_string(),
        "pinch" | "pinches" => "pinch".to_string(),
        "dash" | "dashes" => "dash".to_string(),
        "clove" | "cloves" => "clove".to_string(),
        "slice" | "slices" => "slice".to_string(),
        "can" | "cans" => "can".to_string(),
        "pkg" | "package" | "packages" | "packet" | "packets" => "pkg".to_string(),
        "bunch" | "bunches" => "bunch".to_string(),
        "handful" | "handfuls" => "handful".to_string(),
        "sprig" | "sprigs" => "sprig".to_string(),
        "stick" | "sticks" => "stick".to_string(),
        "head" | "heads" => "head".to_string(),
        other => other.to_string(),
    }
}

// Qualifiers to strip from the beginning or end of the ingredient name.
const QUALIFIERS: &[&str] = &[
    "fresh", "freshly", "frozen", "dried", "dry", "ground", "whole", "raw",
    "cooked", "chopped", "finely chopped", "roughly chopped", "diced",
    "minced", "sliced", "thinly sliced", "grated", "peeled", "pitted",
    "canned", "drained", "rinsed", "softened", "melted", "beaten",
    "large", "medium", "small", "extra-large", "extra large",
    "heaping", "heaped", "packed", "lightly packed",
];

fn strip_leading_qualifiers(name: &str) -> (String, Vec<String>) {
    let mut remaining = name.trim().to_string();
    let mut stripped = Vec::new();
    let lower = remaining.to_lowercase();
    for &q in QUALIFIERS {
        let prefix = format!("{} ", q);
        if lower.starts_with(&prefix) {
            stripped.push(q.to_string());
            remaining = remaining[prefix.len()..].trim().to_string();
            break; // one qualifier at a time
        }
    }
    (remaining, stripped)
}

// ── Regex ─────────────────────────────────────────────────────────────────

lazy_static! {
    static ref INGREDIENT_REGEX: Regex = Regex::new(
        r"^((?:\d+(?:\.\d+)?|\d+\/\d+)\s*(?:-\s*(?:\d+(?:\.\d+)?|\d+\/\d+)\s*)?)?(\w+(?:\s+\w+)?)?\s*(.+?)(?:,\s*(.+))?$"
    ).unwrap();

    static ref PARENTHETICAL_RE: Regex = Regex::new(r"\(([^)]*)\)").unwrap();

    static ref TO_TASTE_RE: Regex = Regex::new(
        r"(?i)^(.*?)\s*(?:to taste|as needed|as desired|optional)$"
    ).unwrap();
}

// ── Parsed ingredient ─────────────────────────────────────────────────────

#[derive(Debug)]
struct ParsedIngredient {
    original: String,
    amount: Option<f32>,
    unit: Option<String>,
    name: Option<String>,
    details: Option<String>,
}

fn parse_ingredient(raw: &str) -> ParsedIngredient {
    let original = raw.trim().to_string();

    // Step 1: Unicode fraction normalisation
    let s = normalise_unicode_fractions(&original);

    // Step 2: Detect "to taste" / "as needed" — treat as 0 amount, keep name
    let (s, to_taste_note) = if let Some(caps) = TO_TASTE_RE.captures(&s) {
        let base = caps.get(1).map_or("", |m| m.as_str()).trim().to_string();
        (base, Some("to taste".to_string()))
    } else {
        (s, None)
    };

    // Step 3: Strip parentheticals and collect as extra details
    let mut paren_notes: Vec<String> = Vec::new();
    let s = PARENTHETICAL_RE.replace_all(&s, |caps: &regex::Captures| {
        let note = caps.get(1).map_or("", |m| m.as_str()).trim().to_string();
        if !note.is_empty() {
            paren_notes.push(note);
        }
        " ".to_string()
    }).trim().to_string();

    // Step 4: Run through the main regex
    let mut parsed = if let Some(captures) = INGREDIENT_REGEX.captures(&s) {
        let raw_unit = captures.get(2).map(|m| m.as_str().to_lowercase());
        let unit = raw_unit.as_deref().map(normalize_units);

        ParsedIngredient {
            original: original.clone(),
            amount: captures.get(1).and_then(|m| parse_amount(m.as_str())),
            unit,
            name: captures.get(3).map(|m| m.as_str().trim().to_string()),
            details: captures.get(4).map(|m| m.as_str().trim().to_string()),
        }
    } else {
        ParsedIngredient {
            original: original.clone(),
            amount: None,
            unit: None,
            name: Some(s.clone()),
            details: None,
        }
    };

    // Step 5: Strip leading qualifiers from ingredient name
    if let Some(name) = parsed.name.take() {
        let (clean_name, qualifiers) = strip_leading_qualifiers(&name);
        parsed.name = Some(clean_name);
        if !qualifiers.is_empty() {
            let qual_str = qualifiers.join(", ");
            parsed.details = match parsed.details {
                Some(d) => Some(format!("{}, {}", qual_str, d)),
                None => Some(qual_str),
            };
        }
    }

    // Step 6: Merge parenthetical notes + "to taste" into details
    if !paren_notes.is_empty() {
        let note = paren_notes.join("; ");
        parsed.details = match parsed.details {
            Some(d) => Some(format!("{} ({})", d, note)),
            None => Some(note),
        };
    }
    if let Some(tt) = to_taste_note {
        parsed.amount = Some(0.0);
        parsed.details = match parsed.details {
            Some(d) => Some(format!("{}, {}", d, tt)),
            None => Some(tt),
        };
    }

    parsed
}

fn parse_amount(amount: &str) -> Option<f32> {
    let amount = amount.trim();
    if amount.is_empty() {
        return None;
    }
    if amount.contains('-') {
        let parts: Vec<&str> = amount.splitn(2, '-').collect();
        if parts.len() == 2 {
            let lo = parse_fraction(parts[0]);
            let hi = parse_fraction(parts[1]);
            return Some((lo + hi) / 2.0);
        }
    }
    Some(parse_fraction(amount))
}

fn parse_fraction(s: &str) -> f32 {
    let s = s.trim();
    if s.contains('/') {
        let parts: Vec<&str> = s.splitn(2, '/').collect();
        if parts.len() == 2 {
            let num: f32 = parts[0].trim().parse().unwrap_or(0.0);
            let den: f32 = parts[1].trim().parse().unwrap_or(1.0);
            return if den != 0.0 { num / den } else { 0.0 };
        }
    }
    s.parse().unwrap_or(0.0)
}

// ── DB helpers ───────────────────────────────────────────────────────────────

pub fn get_or_create_ingredient(
    name: Option<&str>,
    unit: Option<&str>,
    pool: &SharedDatabasePool,
) -> Option<i32> {
    let new_ingredient = NewIngredient::new(&json!({
        "unit": unit,
        "name": name
    }));

    if let Some(id) = new_ingredient.exists(pool) {
        Some(id)
    } else {
        match new_ingredient.save(pool) {
            Ok(id) => Some(id),
            Err(e) => {
                error!(
                    "Error while creating new ingredient '{}': {}",
                    new_ingredient.name, e
                );
                None
            }
        }
    }
}

fn get_or_create_unit(
    name: Option<&str>,
    unit: Option<&str>,
    pool: &SharedDatabasePool,
) -> Option<i32> {
    let new_unit = NewUnit::new(&json!({
        "name": name.unwrap_or(""),
        "unit": unit.unwrap_or("")
    }));

    if let Some(id) = new_unit.exists(pool) {
        Some(id)
    } else {
        match new_unit.save(pool) {
            Ok(id) => Some(id),
            Err(e) => {
                error!("Error while creating new unit '{}': {}", new_unit.name, e);
                None
            }
        }
    }
}

pub fn parse_natural_ingredient(
    line: &str,
    r_id: i32,
    pool: &SharedDatabasePool,
) -> Option<NewRecipeIngredient> {
    let parsed = parse_ingredient(line);

    let ingredient_id =
        get_or_create_ingredient(parsed.name.as_deref(), parsed.unit.as_deref(), pool)
            .unwrap_or(-1);
    let unit_id =
        get_or_create_unit(parsed.name.as_deref(), parsed.unit.as_deref(), pool)
            .unwrap_or(-1);

    let recipe_ingredient = NewRecipeIngredient::new(&json!({
        "r_id": r_id,
        "i_id": ingredient_id,
        "u_id": unit_id,
        "amount": parsed.amount,
        "details": parsed.details,
        "full": parsed.original,
    }));

    Some(recipe_ingredient)
}
