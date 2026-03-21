# Feature & Bug Fix Plan

## Current State Summary

| Area | Status |
|---|---|
| Recipe list + search by name | ✅ Working |
| Recipe detail view | ✅ Working (1 bug) |
| Multi-timer | ✅ Working (1 redundant interval) |
| Job progress tracking | ✅ Working |
| Ingredient list | ✅ Working |
| Import recipes from folder | ✅ Working |
| "By ingredient" search | ❌ Route exists, shows wrong page |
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

## Phase D — Polish

These are small but make the app feel finished.

| Item | File | Change |
|---|---|---|
| D1: Footer version | `footer.rs:11` | Read from `env!("CARGO_PKG_VERSION")` injected at build time, or hard-code the actual version |
| D2: Placeholder recipe description | `recipes_list.rs:185` | Remove `"'s description"` suffix; show author name or category if available, else nothing |
| D3: Sidebar "quit" button | `sidebar.rs` | Call `tauri::process::exit` via a new `quit_app` command |
| D4: Sidebar "backup database" | `sidebar.rs` | Wire to a new `export_database(path)` command that copies the SQLite file via `std::fs::copy` |
| D5: Converters page | `switch.rs` | Route to a standalone unit converter page (amount + unit → metric output), reuses `units.rs` from C2 |

D3 and D4 require small new backend commands. D5 reuses the unit conversion logic from C2 — no duplication.

---

## Implementation Order

```
A (bugs)  →  B (ingredient search)  →  C (recipe detail features)  →  D (polish)
```

C1/C2/C3 are independent of each other and can be done in any sub-order.
D5 (converters page) depends on C2 (units.rs must exist first).
D3/D4 are independent.

### Estimated scope per phase

| Phase | Files changed | New files | Backend changes |
|---|---|---|---|
| A | 2 | 0 | none |
| B | 5 | 2 | 1 new command + SQL |
| C | 2 | 1 | none |
| D | 4 | 1 | 2 small commands |

---

## What is deliberately out of scope

- Admin CRUD pages (create/edit/delete recipes, ingredients, units) — large effort, lower priority
- "Create recipe" tool — requires a form matching the full schema
- Duplicate finder — requires a fuzzy-match query across recipe names/ingredients
- Tauri 2 / Android migration — planned in UPGRADE_PLAN.md, after features are complete
