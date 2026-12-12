<!-- region TEMPLATE MANAGED -->

# Contributing

Follow the style guides in [`docs/style/`](docs/style/).
<!-- endregion -->

<!-- The channels for contributions and communication. By default, write: "Open an issue before adding a feature; pull requests are welcome for other changes." -->

Please submit questions or feedback through the issue tracker of the repository, where available. Fixes, and changes that make the existing features simpler or more reliable, are welcome.

<!-- Optional. Some exceptions. -->

## Table of Contents

<!-- Update based on the headings, and add anchors for easy reference. -->

- [Contributing](#contributing)
  - [Table of Contents](#table-of-contents)
  - [Architecture](#architecture)
  - [Development Setup](#development-setup)
  - [Workflow](#workflow)
  - [Decisions](#decisions)

## Architecture

<!-- The project hierarchy with text or diagrams and key concepts. -->

The README explains [tables and chains](README.md#background). The crate has a small language-agnostic *core* for runtime text replacement, surrounded by optional modules for reactive runtimes, browser loading, static checking, and language negotiation.

In a typical text replacement, the app loads or inserts JSON tables into the core, sets an active chain for the current context, and reads texts through `t!` or `doc!`. When the core looks up a text, it finds the active chain from the narrowest context to the widest. A new `dioxus` runtime starts from the global chain:

```mermaid
flowchart LR
  text["Look up a text"] --> scope{"In a scope?"}
  scope -->|"yes"| request["Chain of the scope,<br>such as a request"]
  scope -->|"no"| runtime{"In a dioxus<br>runtime?"}
  runtime -->|"yes"| app["Chain of the runtime"]
  runtime -->|"no"| global["Global chain"]
```

The *browser module* (`web`) connects the core to browser `fetch` and `JSON.parse` for loading tables and long documents. The *check* stands apart: it runs in an app's tests and compares source code and tables as text.

Language support sits on top of the core behind the optional `lang` feature (and `icu` for ICU4X). On a server, the *negotiation* compares the cookie and `Accept-Language` header with the supported tags in Rust, and the app passes the resulting table to the core. In a single-page app, the *page script* (`src/lang.js`) runs before any Rust loads, chooses the language, sets `<html lang>`, and starts fetching the table; the browser module's `lang` helpers then take over the pending request and set the chain in the core:

```mermaid
sequenceDiagram
  participant Page as Page script
  participant Files as Server of the tables
  participant Browser as Browser module
  participant Core
  Page->>Page: choose zh-Hans
  Page->>Files: request its table
  Note over Browser: the app loads and starts
  Browser->>Page: take the pending request
  Files-->>Browser: table
  Browser->>Core: add the table, set the chain
  Note over Core: the app launches and looks up its texts
```

<!-- Optional. The code map. Where to start reading, and the main entry points by the names of Architecture, without the layout that `general.md` gives. -->

Start with `src/lib.rs`, the language-agnostic core. The runtime chain (`dioxus`) is in `src/dioxus_runtime.rs`, the browser module (`web`) in `src/web.rs`, and the table check in `src/check.rs` (whose `page_script` helper is behind `lang`). The optional language negotiation (`lang`) is in `src/lang.rs`, with the page script beside it in `src/lang.js`.

## Development Setup

<!-- Optional. What developers install by hand first. -->

Install Rust with `rustup`, and [mise](https://mise.jdx.dev), which manages the other tools including Node.js. Activate mise in your shell.

<!-- The commands that lead to one visible result, with what confirms that they worked. Outline any security considerations, if applicable. -->

Run in each clone:

```sh
rustup target add wasm32-unknown-unknown   # for the check of `web`
rustup component add llvm-tools-preview    # for the tests, which run with coverage
mise trust && mise install
mise run init                              # once per clone: the Git hooks and the Vale styles
```

## Workflow

<!-- One ordinary change from local testing through checks and pull request to release, naming only the steps of this project. -->

To try a change in an app, let the app use your clone with `cargo add wording --path <clone>`. While you work, run the checks and the tests:

```sh
mise run check
mise run test
```

A change to the language negotiation rule goes into both `src/lang.rs` and `src/lang.js`, with a case in `src/lang.cases.json`. Note in the commit message when `src/lang.js` changes, since apps using it must copy it again.

No test runs a browser, so after changing `src/web.rs` or `src/lang.js`, verify a single-page app and a full-stack app with a non-default table or language. The first paint should show the expected wording, a switch should update the text (and `<html lang>` in a single-page app using `lang`), a reload should keep the choice, and hydration should report no mismatch.

CI on GitHub runs `mise run ci` once for each tree of files. To release, on `main`, run `mise run bump && git push && mise run release`, then push the tag that it names. Change template-managed files in the [Copier template](https://github.com/ciuzhienki/template), then merge them with `mise run update:template`.

<!-- Optional. The rules that a change could break without a test failing, and what breaks. -->

- Inside a runtime or a scope, a server must not set the global chain, or concurrent requests mix wording.
- The page script and Rust negotiation must choose alike, or a page switches language as it loads. Both tests share `src/lang.cases.json`, and no test compares `navigator.languages` with `Accept-Language`.
- The browser and server parsers must accept the same table JSON; no test runs the browser's `JSON.parse` path.

## Decisions

<!-- The few choices that a newcomer would question, each with its problem, the rejected alternative, and the trade-off. By default, write: "There are none so far." -->

Plural forms and number formatting are out of scope, keeping the crate lightweight and language-agnostic.

Tables are never freed, so a lookup can return `'static` text whether it comes from a table or from the code. The price is that each table name is loaded once, and changing a file requires a restart.
