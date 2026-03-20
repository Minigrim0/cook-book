# Cook-Book Upgrade Plan

## Current State Analysis

### Tech Stack
- **Framework:** Tauri 1.2 (desktop only)
- **Frontend:** Yew 0.21 (Rust + WASM) + Bootstrap 5.3
- **Backend:** Rust, Diesel 2.1 + SQLite
- **Build:** Trunk (WASM bundler)
- **Mobile:** None

### Recipe Parsing — Current Problems

The parser pipeline has several weaknesses:

1. **Input format is rigid.** Only reads local `recipe.json` files. The `web_parser.rs` file exists but is **empty** — there is no web scraping or URL import.
2. **NLP is regex-only.** `natural.rs` uses a single large regex to extract amount/unit/ingredient/details. It breaks on compound units ("2 cups plus 1 tbsp"), parenthetical notes ("1 can (400g) tomatoes"), free-form descriptions ("a handful of", "to taste"), and non-English strings.
3. **Unit normalisation is incomplete.** Only a handful of abbreviations are mapped. "c.", "oz.", "fl oz", "pinch", "clove" are not handled.
4. **No web format support.** The dominant online recipe format is JSON-LD `@type: Recipe` embedded in `<script>` tags, plus Microdata and proprietary APIs (e.g. Allrecipes, BBC Good Food). None of these are parsed.
5. **Unimplemented tests.** All tests call `unimplemented!()`.

---

## Upgrade Plan

The plan is split into four phases, ordered by dependency. Each phase can be developed on its own branch and merged when stable.

---

### Phase 1 — Recipe Parser Upgrade (NLP + Web Import)
**Goal:** Parse any common online recipe reliably — by URL or by paste.

#### 1.1 Web Scraper / URL Importer
- Add `reqwest` (TLS enabled) and `scraper` (HTML parser) crates to `src-tauri`.
- Implement `web_parser.rs`:
  1. Fetch HTML from URL via `reqwest::get`.
  2. Extract `<script type="application/ld+json">` blocks — this covers >80 % of food blogs.
  3. Find the node with `"@type": "Recipe"` and delegate to the existing JSON parser.
  4. Fallback: scan for Microdata `itemtype="http://schema.org/Recipe"`.
  5. Fallback: site-specific adapters (Allrecipes, BBC Good Food, Marmiton) using CSS selectors.
- Expose a new Tauri command `import_from_url(url: String) -> JobId` that runs async in the thread pool and reports progress via the existing job system.

#### 1.2 Ingredient NLP

Replace the single monolithic regex with a pipeline of small, composable steps:

```
raw string
  → normalise unicode (fractions ½ → 0.5, superscripts)
  → tokenise
  → amount extractor   (numbers, ranges, fractions, "a couple of")
  → unit classifier    (fuzzy match against unit list + synonyms)
  → parenthetical stripper  ("(approx.)" removed, stored in `details`)
  → qualifier stripper ("fresh", "chopped", "to taste" → details)
  → ingredient name    (remainder after above)
```

Implementation notes:
- Add `unicode-normalization` crate for NFC/NFKC and fraction char expansion.
- Add `rust-stemmers` or `whatlang` for optional language detection (future i18n).
- Expand the unit synonym table to cover at minimum: `c`, `c.`, `fl oz`, `fl. oz.`, `pt`, `qt`, `gal`, `pinch`, `dash`, `clove`, `slice`, `bunch`, `handful`, `sprig`, `can`, `pkg`, `stick`.
- Add a `confidence: f32` field to `RecipeIngredient` (migration needed) so the UI can flag low-confidence parses for manual correction.
- Keep the regex approach as a last-resort fallback for lines that the pipeline can't parse.

#### 1.3 Parser Tests
- Write unit tests in `src-tauri/src/tests.rs` for every parser stage.
- Add a fixture directory `tests/fixtures/` with sample ingredient strings covering edge cases.
- Implement the currently `unimplemented!()` CRUD tests using an in-memory SQLite DB (`:memory:` DSN).

**Crates to add:**
```toml
reqwest = { version = "0.12", features = ["rustls-tls", "json"] }
scraper = "0.20"
unicode-normalization = "0.1"
tokio = { version = "1", features = ["full"] }   # Tauri 2 uses tokio; pin version for Tauri 1 compat
```

---

### Phase 2 — Tauri 2 Migration
**Goal:** Move from Tauri 1.2 to Tauri 2.x, which is required for Android support.

Tauri 2 brings:
- Mobile targets (Android + iOS) via the same codebase.
- Revised capability/permission system (per-window, per-plugin).
- Plugin architecture replacing built-in APIs (`tauri-plugin-dialog`, `tauri-plugin-shell`, etc.).
- `invoke_handler` macro replaced by `generate_handler!`.

#### Migration Steps

1. **Update `Cargo.toml`**
   ```toml
   tauri = "2"
   tauri-build = "2"
   ```
   Add plugins to replace removed built-in features:
   ```toml
   tauri-plugin-dialog = "2"
   tauri-plugin-shell = "2"
   tauri-plugin-fs = "2"
   ```

2. **Update `tauri.conf.json`** to Tauri 2 schema:
   - Replace `tauri.allowlist` with `tauri.capabilities` blocks.
   - Add `bundle.iOS` and `bundle.android` sections.
   - Move `systemTray` → `trayIcon`.

3. **Update `src-tauri/src/main.rs`**
   - Replace `tauri::Builder::default().invoke_handler(...)` with the Tauri 2 builder + plugin registration.
   - Replace deprecated `AppHandle` / `State` imports.

4. **Update frontend IPC**
   - The `@tauri-apps/api` JS bridge changes in Tauri 2; since the frontend is pure Rust/WASM with `wasm-bindgen`, audit all `tauri::invoke` calls in the Yew components.

5. **Update Trunk config** if needed for the new `beforeDevCommand` / `beforeBuildCommand` fields.

6. **Verify Diesel/SQLite** still works — the database layer is not Tauri-specific and should survive unchanged.

**Estimated diff surface:** `src-tauri/` (main.rs, Cargo.toml, tauri.conf.json, commands/*.rs), `frontend/` (Tauri API calls).

---

### Phase 3 — Android Support
**Goal:** Build and run the app on Android devices.

This phase depends on Phase 2 (Tauri 2 required for mobile).

#### 3.1 Environment Setup
- Install Android SDK (API level 24+), NDK, and set `ANDROID_HOME` / `NDK_HOME`.
- Install Rust Android targets:
  ```sh
  rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
  ```
- Install `tauri-cli` v2: `cargo install tauri-cli --version "^2"`.

#### 3.2 Project Initialisation
```sh
cargo tauri android init
```
This generates `src-tauri/gen/android/` with a Gradle project. Commit this generated code.

#### 3.3 Android-Specific Adaptations

| Area | Change needed |
|---|---|
| **Database path** | `directories` crate already uses platform paths; verify the Android path resolves correctly under `getFilesDir()`. |
| **File dialog** | Replace `tauri-plugin-dialog` open-file with `tauri-plugin-fs` + Android Storage Access Framework intent. |
| **System tray** | Remove — not supported on Android; guard with `#[cfg(desktop)]`. |
| **Image loading** | Verify base64/BLOB pipeline works on Android WebView. |
| **Window size** | Add responsive CSS breakpoints; the current fixed 1200×720 window is desktop-only. |
| **Permissions** | Add `android/app/src/main/AndroidManifest.xml` entries for `INTERNET` (URL import) and `READ_EXTERNAL_STORAGE`. |

#### 3.4 CI/Android Build
- Add a GitHub Actions workflow `android.yml` that builds the APK on `ubuntu-latest` using the `tauri-action` v2 action.
- Produce a debug APK on every push to `main`; produce a release APK (signed) on tags.

#### 3.5 UI Responsiveness
- Audit all Bootstrap layout components for mobile viewports.
- Replace fixed pixel sizes with responsive Bootstrap grid / flex utilities.
- Add bottom-navigation bar for mobile (recipe list, search, import).

---

### Phase 4 — Quality & Polish
**Goal:** Address technical debt uncovered during the above phases.

1. **Real tests** — complete the skeleton in `tests.rs` with actual assertions.
2. **Error handling** — replace `unwrap()`/`expect()` in parser code with proper `Result` propagation surfaced to the UI.
3. **i18n** — add `rust-i18n` or `fluent-rs` so unit names and UI strings can be localised.
4. **Recipe export** — implement JSON-LD export so recipes can be shared back to the web format they were imported from.
5. **Performance** — profile the 8-thread loader; consider `rayon` for data-parallel image hashing.

---

## Dependency Summary

```
Phase 1 ──► Phase 2 ──► Phase 3
                │
                └──► Phase 4 (can run in parallel with Phase 3)
```

Phase 1 is fully independent and can ship before Tauri 2 migration begins.

---

## Suggested Branch Strategy

| Branch | Purpose |
|---|---|
| `feature/web-parser` | Phase 1.1 — URL import |
| `feature/ingredient-nlp` | Phase 1.2 — NLP pipeline |
| `feature/tauri-v2` | Phase 2 — Tauri migration |
| `feature/android` | Phase 3 — Android target |
| `feature/tests` | Phase 4.1 — test coverage |

---

## Quick-Start: Phase 1.1 (URL Import)

The smallest useful first step is to implement `web_parser.rs` so the user can paste a recipe URL and have it imported. This requires no breaking changes and works on Tauri 1.2.

```rust
// src-tauri/src/parser/web_parser.rs  (sketch)
pub async fn fetch_recipe_from_url(url: &str) -> Result<serde_json::Value, String> {
    let html = reqwest::get(url).await?.text().await?;
    let document = scraper::Html::parse_document(&html);
    let selector = scraper::Selector::parse("script[type='application/ld+json']").unwrap();
    for element in document.select(&selector) {
        let json: serde_json::Value = serde_json::from_str(&element.inner_html())?;
        if json["@type"] == "Recipe" || json[0]["@type"] == "Recipe" {
            return Ok(json);
        }
    }
    Err("No JSON-LD Recipe found on this page".to_string())
}
```

This, combined with a new `import_from_url` Tauri command and a simple URL input dialog in the frontend, would cover the majority of online recipe sources immediately.
