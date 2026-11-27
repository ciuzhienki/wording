<!-- region TEMPLATE MANAGED -->
<!-- endregion -->

# Wording

<!-- Optional. A banner and badges. -->

<!-- The project description. -->

Runtime text replacement by configuration, such as brand, tenant, or language, for Rust apps.

<!-- Optional when this is a supporting repository. The 2 to 5 ideas that the project rests on, each a plain sentence on what it does and by which means. -->

`wording`, for servers, browsers, and apps that run on both, rests on three ideas:

- In-code text serves as its own key and fallback, overridden at run time by a chain of layered JSON tables.
- Lengthy text stays in separate files whose names a table can override.
- Optional features add reactive `dioxus` chains (`dioxus`), browser fetching (`web`), and BCP 47 language negotiation with a first-paint page script (`lang`, `icu`).

<!-- Optional. Major platform constraints. -->

## Table of Contents

<!-- Update based on the headings, and add anchors for easy reference. -->

- [Wording](#wording)
  - [Table of Contents](#table-of-contents)
  - [Background](#background)
  - [Install](#install)
  - [Usage](#usage)
    - [Mark Texts](#mark-texts)
    - [Load and Switch Tables](#load-and-switch-tables)
    - [Check the Tables](#check-the-tables)
    - [Offer Languages](#offer-languages)
    - [Serve Each Request in Its Language](#serve-each-request-in-its-language)
    - [Open a Page in the Visitor's Language](#open-a-page-in-the-visitors-language)
    - [Render and Hydrate in One Language](#render-and-hydrate-in-one-language)
  - [Maintenance](#maintenance)
  - [Contributing](#contributing)

## Background

<!-- Optional when this is a supporting repository. Why the project exists, and when to choose the closest alternatives instead. -->

Many apps vary their wording by configuration, such as white-label branding, tenant terms, role labels, or language. Hardcoding branches scatters wording rules through the code, while storing the active wording in a global variable lets one server request answer with another's text. Bundling every table into a browser app also makes visitors download wording they never see. `wording` loads JSON tables at run time, layers them in priority order, and isolates the active wording per request or runtime.

It looks a text up by the text itself, as `gettext` does, with no separate key schema, and leaves out plural forms and number or date formatting. Choose [`tr`](https://docs.rs/tr) if you need `gettext` plural forms, or [`dioxus-i18n`](https://github.com/dioxus-community/dioxus-i18n) if a `dioxus` app needs [Fluent](https://projectfluent.org) grammar. Choose [`rust-i18n`](https://github.com/longbridge/rust-i18n) if you want translations compiled into the binary by default and do not need layered runtime tables or per-request chains.

<!-- How this project works. The mental model that users need, with a small example or diagram, and the terms that Install and Usage rely on. Internal architecture belongs in `CONTRIBUTING.md`. -->

You write each text in the code as it reads by default. This *default text* is also the key to its replacements, which a *table* holds. A table is a JSON file named after any configuration that changes the wording. Here, `zh-Hans.json` holds Simplified Chinese, and `brand-acme.json` holds the wording that a brand named Acme prefers:

```json
{ "Play": "播放", "Stop": "停止" }
```

```json
{ "Play": "Go" }
```

The app puts the tables that it wants in order, as a *chain*. The first table with a replacement wins, and a text that no table replaces stays as it is. Under the chain of `brand-acme` and `zh-Hans`, this happens:

```mermaid
flowchart LR
  play["Play"] --> acme["brand-acme"]
  stop["Stop"] --> acme
  pause["Pause"] --> acme
  acme -->|"Play"| go["Go"]
  acme -->|"Stop, Pause"| zh["zh-Hans"]
  zh -->|"Stop"| ting["停止"]
  zh -->|"Pause"| default["Pause"]
```

The core knows nothing of languages: choosing a brand, a tenant, a language, or a combination of them is choosing a chain. A program for one person has one chain, while a server gives each request its own.

<!-- Optional. Cite test results or other evidence under `docs/` to demonstrate the project's advantages. -->

## Install

<!-- Optional. What readers install by hand first. -->

<!-- The commands that lead to one visible result, with what confirms that they worked. Outline any security considerations, if applicable. -->

Add `wording` from Git:

```sh
cargo add wording --git https://github.com/ciuzhienki/wording.git
```

Save a table as `tables/brand-acme.json`:

```json
{ "Play": "Go" }
```

Load it, make it the chain, and mark the texts with `t!`:

```rust
use wording::t;

fn main() -> Result<(), String> {
    let acme = wording::load("tables".as_ref(), "brand-acme")?;
    wording::set(vec![acme]);
    println!("{}, {}", t!("Play"), t!("Stop"));
    Ok(())
}
```

This prints `Go, Stop`, since the table has no replacement for "Stop".

## Usage

<!-- The few common use cases in the order that readers meet them, each in a subsection if there are several. Link to `docs/` or the help output for the rest, without repeating examples or listing every option. Outline any security considerations, if applicable. -->

### Mark Texts

`t!` looks a text up and fills in the values in braces. It runs code, so it cannot set a constant. Mark the text of a constant with `n!`, and look it up with `wording::text` where it shows:

```rust
use wording::{doc, n, t};

const MUTE: &str = n!("Mute");
let title = t!("Play");
let volume = t!("volume {level}%", level = shown);
let label = wording::text(MUTE);
```

A help page is too long for a table. Keep it in a file of its own, and let a table replace the name of the file. `doc!("help.md")` returns that name, for `wording::read` or, in the browser, `wording::web::read`:

```json
{
	"Play": "Go",
	"volume {level}%": "gain {level}%",
	"help.md": "help.acme.md"
}
```

### Load and Switch Tables

No optional feature is needed to load tables and switch chains on a server or in a CLI app. Load tables from disk with `wording::load(dir, name)` or from memory with `wording::insert(name, json)`, then render each server request inside `wording::scope` so requests never share a chain:

```rust
let acme = wording::load(dir, "brand-acme")?;
let base = wording::load(dir, "formal")?;
let page = wording::scope(vec![acme, base], || render());
```

Inside a scope, `wording::set` changes the chain of that request alone. Do not call `wording::set` while serving a request outside a scope, since it changes the global chain. Load any asynchronous data before entering `scope`, because the scope covers only what the closure runs immediately, not a returned future.

Enable the optional features below as your environment needs them:

| Capability | Feature |
| -------------------------------------------------- | ------- |
| Reactive per-runtime chains in `dioxus` | `dioxus` |
| Fetching tables (`web::load`) and documents (`web::read`) in the browser | `web` |
| Language negotiation, cookies, and the page script | `lang` |
| Language negotiation with ICU4X outside the browser (enables `lang`) | `icu` |

With `dioxus`, each runtime keeps its own chain as a signal, so calling `wording::set` updates subscribed components. With `web`, call `wording::web::load(base, name).await` to fetch a table and `wording::web::read(base, path).await` to fetch a document in the browser.

### Check the Tables

A reworded text loses its replacements without an error, so compare the tables with the code in a test. The closure tells which tables must replace every text. Here, base tables must, while override tables such as `brand-acme` need not:

```rust
#[test]
fn tables_have_every_text() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let report = wording::check::check(&root.join("src"), &root.join("public/locales")).unwrap();
    let problems = report.problems(|table| !table.starts_with("brand-"));
    assert!(problems.is_empty(), "{problems:#?}");
}
```

### Offer Languages

A language table is named after its BCP 47 tag, and the first supported tag is the default text, which needs no table. Enable `icu` on a server or CLI, `web` and `lang` (plus `dioxus` if used) in a single-page app, or split features by build in a [full-stack app](docs/full-stack.md).

Define the supported tags and, if visitors may choose for themselves, a cookie that keeps the choice:

```rust
const LANGUAGES: [&str; 3] = ["en", "zh-Hans", "zh-Hant"];
const BASE: &str = "/locales/";
const COOKIE: wording::lang::Cookie = wording::lang::Cookie {
    name: "lang",
    attributes: "path=/; max-age=31536000; samesite=lax",
};
```

Visitor inputs (cookies, headers, addresses) are untrusted, so never name a file after them. `wording::lang::choose` returns only a tag from `LANGUAGES`, adding the likely script and region so `zh-TW` matches `zh-Hant`.

### Serve Each Request in Its Language

With the `icu` feature, choose the language from the cookie and the `Accept-Language` header, then render inside a `scope` (putting any brand or tenant table earlier in `chain`):

```rust
let saved = cookie_header.and_then(|header| COOKIE.read(header));
let tag = wording::lang::choose(&LANGUAGES, saved, accept_language_header);
let chain = if tag == LANGUAGES[0] { Vec::new() } else { vec![wording::load(dir, tag)?] };
let page = wording::scope(chain, || render());
```

### Open a Page in the Visitor's Language

A browser judges a page's language as it loads, before Rust starts, so a single-page app that offers languages can copy [`src/lang.js`](src/lang.js) unchanged into the `<head>` of `index.html` as an inline script:

```html
<script data-languages="en zh-Hans zh-Hant" data-base="/locales/" data-cookie="lang">
  // the contents of src/lang.js, as they are
</script>
```

The script chooses the language by the same rule as `wording::lang::choose`, sets `<html lang>`, and starts fetching the table. With `web` and `lang`, wait for that pending request before launching the app:

```rust
wasm_bindgen_futures::spawn_local(async {
    if let Err(err) = wording::web::start().await {
        web_sys::console::warn_1(&err.into());
    }
    dioxus::launch(App);
});
```

Compare the attributes of the script against the app's constants in a test, since a mismatch makes the page switch language after loading:

```rust
#[test]
fn the_page_script_has_the_values_of_the_app() {
    let script = wording::check::page_script(include_str!("../index.html")).unwrap();
    assert_eq!(script.languages, LANGUAGES);
    assert_eq!(script.base.as_deref(), Some(BASE));
    assert_eq!(script.cookie.as_deref(), Some(COOKIE.name));
}
```

To switch the language later, call `wording::web::switch(BASE, &LANGUAGES, tag).await` inside the app, and save the choice with `COOKIE.save(tag)`. Both `start` and `switch` set the language table as the whole chain; to layer another table first, load it with `wording::web::load` and call `wording::set` with it before `wording::table(tag)`.

### Render and Hydrate in One Language

A full-stack `dioxus` app must render in the browser what the server rendered, or hydration fails. [Full-Stack Apps](docs/full-stack.md) shows how to send the table with the page, which needs no page script.

## Maintenance

<!-- Maintenance status. By default, write: "This is a personal project maintained during spare time." -->

This is a personal project maintained during spare time.

<!-- region TEMPLATE MANAGED -->
## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines and engineering details.
<!-- endregion -->
