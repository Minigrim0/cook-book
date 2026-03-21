# Feature & Bug Fix Plan

## Current State Summary

| Area | Status |
|---|---|
| Recipe list + search by name | ✅ Working |
| Recipe detail view | ✅ Working (1 bug) |
| Multi-timer | ✅ Working (1 redundant interval) |
| Job progress tracking | ✅ Working |
| Ingredient list | ✅ Working |
| Import recipes from folder (local JSON) | ✅ Working |
| "By ingredient" search | ❌ Route exists, shows wrong page |
| Import recipe from URL | ❌ `web_parser.rs` is empty |
| Ingredient NLP parsing | ⚠️ Single regex, breaks on many real inputs |
| Admin CRUD | ❌ All pages are stubs |
| Serving scaling | ❌ Not implemented |
| Unit conversion | ❌ Not implemented |
| Checkable steps | ❌ Not implemented |
| Settings sidebar buttons | ❌ Dead (backup, quit, app settings) |
| Converters page | ❌ Stub |
| Create/duplicate recipe tools | ❌ Stubs |

---

## Phase A — Bug Fixes (do first, no new features)

### A1 · prep_time display shows cook_time
**File:** `frontend/src/pages/recipe_details.rs` ~line 59
**Bug:** Both time fields branch on `recipe.cook_time` and render `recipe.cook_time`. The prep_time row should branch on `recipe.prep_time` and render `recipe.prep_time`.
**Fix:** One-line change.

### A2 · Redundant 500 ms timer interval
**File:** `frontend/src/pages/timer.rs` ~line 29
**Bug:** `TimerPage` creates its own 500 ms `Interval` that sends `Msg::Tick` on top of the app-level 1000 ms interval in `main.rs`. This causes double-tick rendering on the timer page.
**Fix:** Remove the interval from `TimerPage`. The page receives timer state through props/callbacks from the parent `App` already; the app-level tick is sufficient.

---

## Phase B — "Search by Ingredients I Have"

The most useful missing feature. The sidebar already has a "by ingredient" link; it currently routes to the plain ingredient list, which is wrong.

### B1 · Backend: new Tauri command `find_recipes_by_ingredients`

**New SQL query** (via `diesel::sql_query` or query builder):

```sql
SELECT
    r.id,
    r.name,
    COUNT(DISTINCT CASE WHEN ri.ingredient_id IN (?) THEN ri.ingredient_id END) AS have_count,
    COUNT(DISTINCT ri.ingredient_id) AS total_count
FROM recipe r
JOIN recipe_ingredient ri ON r.id = ri.recipe_id
GROUP BY r.id
HAVING have_count > 0
ORDER BY (CAST(have_count AS REAL) / total_count) DESC
LIMIT 50
```

Returns recipes ranked by what fraction of their ingredients the user has.

**New shared model** in `models/src/shared.rs`:
```rust
pub struct RecipeMatch {
    pub id: i32,
    pub name: String,
    pub have_count: i32,
    pub total_count: i32,
}
```

**New command** in `src-tauri/src/commands/recipes.rs`:
```rust
#[tauri::command]
pub fn find_recipes_by_ingredients(
    ingredient_ids: Vec<i32>,
    pool: State<DbPool>,
) -> Result<Vec<RecipeMatch>, String>
```

Register in `main.rs` handler list.

### B2 · Frontend: new `FromIngredientsPage` component

**New file:** `frontend/src/pages/from_ingredients.rs`

**UI layout:**
```
Search ingredients:  [ carrot _________________ ]
Selected: [carrot ×]  [egg ×]  [onion ×]

──────────────────────────────────────────────

Matching recipes                   (3 of 47 recipes)

Carrot soup          ████████░░  4/5 ingredients
Omelette             ██████████  3/3 ingredients
Stir fry             ██████░░░░  3/6 ingredients
```

**Component state:**
```
selected: Vec<(i32, String)>   // (ingredient_id, name) pairs
search_query: String            // live search input
search_results: Vec<Ingredient> // typeahead results from filter_ingredients
matches: Vec<RecipeMatch>       // returned by find_recipes_by_ingredients
```

**Behaviour:**
- Type in the search box → calls existing `filter_ingredients` command (already implemented) with debounce
- Click a result → adds to `selected`, clears search box, calls `find_recipes_by_ingredients`
- Click `×` on a chip → removes from selected, re-calls backend
- Clicking a recipe card navigates to its detail page
- Progress bar color: green ≥ 80%, yellow ≥ 50%, red < 50%

**Glue + service additions:**
- Add `find_recipes_by_ingredients(ids: Vec<i32>)` to `glue.rs`
- Add wrapper in `services.rs`

**Route fix:** `switch.rs` — change `RecipeRoute::FromIngredients` to render `FromIngredientsPage` instead of `IngredientsPage`.

---

## Phase C — Recipe Detail Enhancements

These all touch `frontend/src/pages/recipe_details.rs` and are additive (no DB changes).

### C1 · Serving scaling

**New component state:**
```
target_yield: Option<i32>   // None until recipe loads, then = recipe.yield_
```

**UI** — shown only when `recipe.yield_ > 0`, inserted below recipe metadata:
```
Servings:  [ − ]  4  [ + ]
```

**Scale factor:** `target_yield / recipe.yield_` applied to every `ingredient.amount` before rendering.

**Amount formatting:** `format!("{:.2}", amount).trim_end_matches('0').trim_end_matches('.')` to strip trailing zeros (0.50 → "0.5", 1.00 → "1").

**Messages:** `IncrementYield`, `DecrementYield` — clamp minimum at 1.

### C2 · Imperial → Metric conversion

**New file:** `frontend/src/units.rs`

```rust
pub fn to_metric(amount: f32, unit: &str) -> (f32, &'static str) { ... }
```

Conversion table (inline match, no crates needed):

| Input unit | Output unit | Factor |
|---|---|---|
| oz | g | 28.3495 |
| lb | kg | 0.453592 |
| cup | ml | 236.588 |
| tablespoon | ml | 14.787 |
| teaspoon | ml | 4.929 |
| fl oz | ml | 29.5735 |
| everything else | unchanged | 1.0 |

**New component state:** `metric: bool` (default false)

**UI** — Bootstrap form-switch toggle next to "Ingredients" heading:
```
Ingredients    [ ○ / ● Metric ]
```

**Render order:** scale first (C1), then convert (C2). Both are display-only; stored amounts never change.

### C3 · Checkable steps (localStorage)

**New component state:** `checked_steps: HashSet<i32>`

**localStorage key:** `cook-book:steps:{recipe_id}`
**Value format:** comma-separated step IDs, e.g. `"1,3,5"` — no new crates needed (split on `','`, parse each as `i32`).

**web-sys change** — `frontend/Cargo.toml`: add `"Storage"` and `"Window"` to the `web-sys` features list.

**Lifecycle:**
- `Msg::RecipeLoaded`: read key from localStorage, parse into `HashSet<i32>`
- `Msg::ToggleStep(id)`: flip membership, write updated CSV string back to localStorage

**UI per step:**
- Unchecked: `<li class="list-group-item d-flex gap-2">` + faint circle prefix
- Checked: add `list-group-item-success` + `text-decoration-line-through` + `✓` prefix
- "Reset all" link at bottom of list when any step is checked → clears localStorage key, empties set

**Messages:** `ToggleStep(i32)`, `ResetSteps`

---

## Phase D — Recipe Import from URL + NLP Parser

This fills in `web_parser.rs` (currently empty) and replaces the brittle single-regex ingredient parser in `natural.rs`.

### New crates required

Added via `cargo add` in `src-tauri/`:
```sh
cargo add reqwest --features rustls-tls,json
cargo add scraper
```

`reqwest` provides async HTTP. `scraper` provides CSS-selector-based HTML parsing (no heavy HTML5 parser needed). Both are standard, widely-used crates with no transitive bloat concerns.

### D1 · `web_parser.rs` — URL importer

**Flow:**
1. `reqwest::get(url)` → raw HTML string
2. Parse with `scraper::Html`
3. Select all `<script type="application/ld+json">` elements
4. `serde_json::from_str` each; find node where `@type == "Recipe"` (or inside a `@graph` array)
5. Hand the JSON value to the existing `json_parser.rs` logic — no duplication

**Fallback chain** when no JSON-LD found:
1. Look for Microdata `itemtype="http://schema.org/Recipe"` via CSS selectors
2. Return an error explaining the site is not supported — the user can still import via local JSON

**New Tauri command** `import_from_url(url: String) -> Result<JobId, String>`:
- Spawns an async task in the existing thread pool
- Returns a `JobId` immediately; frontend polls `get_job_status` (already implemented) for progress
- On success the recipe is persisted to the DB exactly like a folder import

**New glue + service entry** in frontend for the new command.

**New UI entry point** — a URL import button/modal. Two options for placement:
- Option A: inside the existing "Load path" flow (an extra tab: "From folder" / "From URL")
- Option B: a separate button in the sidebar or tools menu

### D2 · `natural.rs` — Improved ingredient NLP

Replace the single monolithic regex with a pipeline of small, composable functions. No new crates needed — pure Rust string manipulation.

**Current regex (single shot, fails on):**
- Compound units: "2 cups plus 1 tbsp"
- Parentheticals: "1 can (400g) tomatoes"
- Descriptors before quantity: "a large handful of spinach"
- Unitless: "3 cloves garlic", "2 eggs"
- Ranges: "1-2 tbsp" (partially handled, brittle)

**New pipeline** (`parse_ingredient(s: &str) -> ParsedIngredient`):

```
Step 1 · Unicode normalise
  Replace fraction chars: ½→0.5, ¼→0.25, ¾→0.75, ⅓→0.333, ⅔→0.667
  Trim, collapse whitespace

Step 2 · Strip parentheticals
  Remove (...) content, store in `details` field

Step 3 · Amount extraction
  Match leading number patterns: integer, decimal, fraction (1/2), range (1-2 → take midpoint or lower bound)
  "a" / "an" → 1.0
  "a couple" → 2.0
  "a few" → 3.0
  "to taste" / "as needed" → amount = 0.0, set a flag

Step 4 · Unit classification
  Fuzzy match next token against expanded synonym table:
  cups/cup/c/c. → "cup"
  tablespoon/tablespoons/tbsp/tbs/T → "tablespoon"
  teaspoon/teaspoons/tsp/ts/t → "teaspoon"
  ounce/ounces/oz/oz. → "oz"
  pound/pounds/lb/lbs → "lb"
  gram/grams/g → "g"
  kilogram/kilograms/kg → "kg"
  milliliter/milliliters/ml/mL → "ml"
  liter/liters/l/L → "l"
  fluid ounce/fl oz/fl. oz. → "fl oz"
  pinch/pinches → "pinch"
  dash/dashes → "dash"
  clove/cloves → "clove"
  slice/slices → "slice"
  can/cans → "can"
  package/packages/pkg → "pkg"
  bunch/bunches → "bunch"
  handful → "handful"
  sprig/sprigs → "sprig"
  stick/sticks → "stick"
  If no unit match: unit = "" (unitless ingredient)

Step 5 · Qualifier strip
  Remove leading qualifiers from remainder: fresh, frozen, dried, chopped,
  diced, minced, sliced, grated, peeled, cooked, raw, large, small, medium
  Store stripped qualifiers in `details` (append to any parenthetical content)

Step 6 · Ingredient name
  Remainder after steps 3-5 is the ingredient name
  Trim punctuation
```

**New `ParsedIngredient` struct** (internal to parser, not persisted):
```rust
struct ParsedIngredient {
    amount: f32,
    unit: String,
    name: String,
    details: Option<String>,
    to_taste: bool,
}
```

**Backwards compatibility:** the pipeline returns the same fields that `RecipeIngredient` stores (`amount`, `unit_id` resolved via DB lookup, `ingredient_id`, `details`). No DB migration needed.

**Unit resolution:** after parsing, look up the normalised unit name in the `unit` table. If not found, insert it (existing behaviour preserved).

---

## Phase E — Polish

These are small but make the app feel finished.

| Item | File | Change |
|---|---|---|
| E1: Footer version | `footer.rs:11` | Hard-code actual version or inject via `env!("CARGO_PKG_VERSION")` |
| E2: Placeholder recipe description | `recipes_list.rs:185` | Remove `"'s description"` suffix; show author/category if available, else nothing |
| E3: Sidebar "quit" button | `sidebar.rs` | Call `tauri::process::exit` via a new `quit_app` command |
| E4: Sidebar "backup database" | `sidebar.rs` | Wire to a new `export_database(path)` command that copies the SQLite file via `std::fs::copy` |
| E5: Converters page | `switch.rs` | Route to a standalone unit converter page (reuses `units.rs` from C2) |

E3 and E4 require small new backend commands. E5 reuses the unit conversion logic from C2 — no duplication.

---

## Implementation Order

```
A (bugs)  →  B (ingredient search)  →  C (recipe detail features)  →  D (URL import + NLP)  →  E (polish)
```

- C1/C2/C3 are independent of each other within Phase C
- D1 (URL import) and D2 (NLP) are independent of each other within Phase D
- E5 (converters page) depends on C2 (`units.rs` must exist first)
- E3/E4 are independent of everything

### Estimated scope per phase

| Phase | Files changed | New files | New crates | Backend changes |
|---|---|---|---|---|
| A | 2 | 0 | none | none |
| B | 5 | 2 | none | 1 new command + SQL |
| C | 2 | 1 | none (web-sys feature flag only) | none |
| D | 3 | 1 | `reqwest`, `scraper` (src-tauri only) | 1 new command + parser rewrite |
| E | 4 | 0 | none | 2 small commands |

---

## What is deliberately out of scope

- Admin CRUD pages (create/edit/delete recipes, ingredients, units) — large effort, lower priority
- "Create recipe" tool — requires a form matching the full schema
- Duplicate finder — requires a fuzzy-match query across recipe names/ingredients
- Tauri 2 / Android migration — planned in UPGRADE_PLAN.md, after all features are complete
