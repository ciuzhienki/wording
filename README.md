# Wording

<!-- One-line summary of what the project does, under 120 characters, without a leading "> ". -->

Runtime text replacement by configuration, such as brand, tenant, or language, for Rust apps.

<!-- Optional brief overview before the ToC (a few lines): who it is for, the 2 to 4 distinguishing capabilities, and major platform constraints. Save motivation and how it works for Background. -->

`wording` replaces text in a Rust app at run time from JSON tables, whether for branding, tenant wording, user preferences, or languages, on a server, in the browser, and in apps that run on both:

- Tables stack in an ordered chain, so a brand or tenant table overrides only the texts it changes while falling back to a base table or the default text.
- Each server request keeps its own active chain, and components of a `dioxus` app update when the chain changes.
- A test of yours finds replacements that are missing, unused, or inconsistent with the code, so rewording a default text does not silently break its tables.
- Optional language support (`lang` and `icu` features) adds BCP 47 negotiation and a page script so servers and browsers agree on the language from the first paint.

## Table of Contents

- [Wording](#wording)
  - [Table of Contents](#table-of-contents)
  - [Background](#background)
    - [How It Works](#how-it-works)
  - [Install](#install)
  - [Usage](#usage)
    - [Mark Texts](#mark-texts)
    - [Load and Switch Tables](#load-and-switch-tables)
    - [Check the Tables](#check-the-tables)
    - [Offer Languages](#offer-languages)
    - [Serve Each Request in Its Language](#serve-each-request-in-its-language)
    - [Open a Page in the Visitor's Language](#open-a-page-in-the-visitors-language)
    - [Render and Hydrate in One Language](#render-and-hydrate-in-one-language)
    - [Upgrade](#upgrade)
    - [Troubleshoot](#troubleshoot)
  - [Contributing](#contributing)
  - [License](#license)

## Background

<!-- Why the project exists, when to choose the closest alternatives instead, and the core user-facing mental model (with a small example or diagram if helpful). Leave internal architecture to CONTRIBUTING.md. -->

Many apps vary their wording by configuration, such as white-label branding, tenant terms, role labels, or language. Hardcoding branches scatters wording rules through the code, while storing the active wording in a global variable lets one server request answer with another's text. Bundling every table into a browser app also makes visitors download wording they never see. `wording` loads JSON tables at run time, layers them in priority order, and isolates the active wording per request or runtime.

It looks a text up by the text itself, as `gettext` does, with no separate key schema, and leaves out plural forms and number or date formatting. Choose [`tr`](https://docs.rs/tr) if you need `gettext` plural forms, or [`dioxus-i18n`](https://github.com/dioxus-community/dioxus-i18n) if a `dioxus` app needs [Fluent](https://projectfluent.org) grammar. Choose [`rust-i18n`](https://github.com/longbridge/rust-i18n) if you want translations compiled into the binary by default and do not need layered runtime tables or per-request chains.

### How It Works

<!-- Explain the core mental model with a small example, and introduce the terms that Install and Usage rely on. Leave out what only those who change the project need. -->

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

## Install

<!-- Manual prerequisites in "### Dependencies" if any, then installation commands to one visible result (in its own subsection if Dependencies comes first). -->

`wording` is not yet on crates.io, so add it from Git:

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

<!-- The few common workflows in the order readers meet them, without repeating examples or listing every option; link to docs/ or help output for the rest. Add "### CLI" if applicable. -->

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

When configuration includes the visitor's language, the optional `lang` and `icu` features add BCP 47 language negotiation, cookie handling, and browser first-paint support on top of the same tables and chains. A language table is named after its BCP 47 tag, and the first supported tag is the default text, which needs no table. Enable the features for your setup:

| App | Features of `wording` |
| -------------------------------------------------- | -------------------------- |
| A server or CLI with language negotiation | `icu` |
| A single-page app with languages | `web`, `lang`, and `dioxus` if it uses that |
| A full-stack `dioxus` app | split by build, see [Full-Stack Apps](docs/full-stack.md) |

Define the supported tags and, if visitors may choose for themselves, a cookie that keeps the choice:

```rust
// The supported tags, the language of the default text first, which has no table.
const LANGUAGES: [&str; 3] = ["en", "zh-Hans", "zh-Hant"];
// Where the browser fetches the tables.
const BASE: &str = "/locales/";
// Where the visitor's choice is kept, for the server and the next visit.
const COOKIE: wording::lang::Cookie = wording::lang::Cookie {
    name: "lang",
    attributes: "path=/; max-age=31536000; samesite=lax",
};
```

What a cookie, a header, or an address says comes from the visitor, so never name a file after it. `wording::lang::choose` returns only a tag from `LANGUAGES`, adding the likely script and region so `zh-TW` matches `zh-Hant`.

### Serve Each Request in Its Language

With the `icu` feature, choose the language from the cookie and the `Accept-Language` header, then render inside a `scope`:

```rust
let saved = cookie_header.and_then(|header| COOKIE.read(header));
let tag = wording::lang::choose(&LANGUAGES, saved, accept_language_header);
let chain = if tag == LANGUAGES[0] { Vec::new() } else { vec![wording::load(dir, tag)?] };
let page = wording::scope(chain, || render());
```

To layer another configuration on top, such as a brand table, put it before the language table in `chain`.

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

### Upgrade

Run `cargo update -p wording`. If you use `src/lang.js` and the commit messages since your version say that it changed, copy it into the page again.

### Troubleshoot

- `no window.wording: add the lang.js of wording to the page`: Add the script to the `<head>`. If it is there, check the console for an earlier error, such as missing `data-languages` or `data-base`.
- Components keep the old text after a switch: Enable the `dioxus` feature, use the version of `dioxus` that [`Cargo.toml`](Cargo.toml) declares, and switch inside its runtime rather than in `spawn_local` or a JavaScript callback.
- A table fails to load on a nested route: Make `BASE` and `data-base` absolute.

## Contributing

<!-- Maintenance status, feedback channel, PR policy, and link to CONTRIBUTING.md. -->

This is a personal project maintained during spare time. Please submit questions or feedback through the issue tracker of the repository, where available. See [CONTRIBUTING.md](CONTRIBUTING.md) for the architecture, setup, and workflow. When editing this README, keep the layout adapted from [`standard-readme`](https://github.com/RichardLitt/standard-readme), which `mise run lint` checks.

## License

<!-- SPDX identifier, link to LICENSE.txt, and copyright holder. Must be last. -->

[MIT](LICENSE.txt) © 2026 Zoo
