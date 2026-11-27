# Contributing

Follow the guides in [`docs/style/`](docs/style/).

## Architecture

<!-- Trace one typical operation across the main parts and why they are split; add a diagram if it makes the flow clearer than prose. Do not repeat the README. -->

The README explains [tables and chains](README.md#how-it-works). The crate has a small language-agnostic *core* for runtime text replacement, surrounded by optional modules for reactive runtimes, browser loading, static checking, and language negotiation.

In a typical text replacement, the app loads or inserts JSON tables into the core, sets an active chain for the current context, and reads texts through `t!` or `doc!`. When the core looks up a text, it finds the active chain from the narrowest context to the widest. A new `dioxus` runtime starts from the global chain:

```mermaid
flowchart LR
  text["Look up a text"] --> scope{"In a scope?"}
  scope -->|"yes"| request["Chain of the scope,<br>such as a request"]
  scope -->|"no"| runtime{"In a dioxus<br>runtime?"}
  runtime -->|"yes"| app["Chain of the runtime"]
  runtime -->|"no"| global["Global chain"]
```

The core knows nothing of languages, so it serves a brand, tenant, or feature table in the same way as a language table. The *browser module* (`web`) connects the core to browser `fetch` and `JSON.parse` for loading tables and long documents. The *check* stands apart: it runs in an app's tests and compares source code and tables as text.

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

### Decisions

<!-- The few choices a newcomer would question: problem, rejected alternative, and trade-off. Do not re-explain Architecture. -->

Tables are never freed, so a lookup can return `'static` text whether it comes from a table or from the code. The price is that each table name is loaded once, and changing a file requires a restart.

A table never changes, so all requests share it. A chain does change, and a shared one would let one request alter another's wording. Without `dioxus`, a thread-local scope holds the chain while a request renders. With `dioxus`, the runtime holds it in a signal, which both isolates each request and re-renders subscribed components when the chain changes.

Where a runtime exists, setting the chain must differ between a server and the browser. A server must leave the global chain alone, since other requests would see it, whereas the browser runs one app and sets the global chain too. Being built for `wasm32` is not enough to identify the browser, because a server may target `wasm32`, so `wording` treats a build as the browser only when it also enables `web`.

Language negotiation is an optional feature (`lang`), with ICU4X behind `icu`, so apps that only replace text by brand, tenant, or other configuration pay no cost for BCP 47 negotiation, cookies, or locale data.

When an app does offer languages in a single-page app, the page's language must be settled before Rust loads, so the page script repeats the negotiation rule in JavaScript. An app embeds a copy of the script and configures it through HTML attributes so nobody edits the script itself.

The negotiation rule adds the likely script and region to each tag, then matches language and script, and region if possible, so `zh-TW` finds `zh-Hant`. The browser uses `Intl.Locale` and a server uses ICU4X. Both tests read the same cases from `src/lang.cases.json`, so any divergence surfaces there.

Rewording a default text breaks its table entries, because the text is also the key and no compiler checks JSON tables. The check finds mismatches by scanning source files, so it recognizes only plain string literals.

### Invariants

<!-- Short list of rules that a change could break silently without a test failing, and what breaks. -->

- Inside a runtime or a scope, a server does not set the global chain. A `cfg` that mistakes a `wasm32` server for the browser would let requests mix wording.
- The page script and the Rust negotiation choose alike. Otherwise a page switches language as it loads. Both tests share `src/lang.cases.json`, and no test compares `navigator.languages` with the `Accept-Language` header.
- The browser parses a table as a server does, although each uses its own parser and no test runs the browser's `JSON.parse` path. Otherwise a table works on one side only.

### Code Map

<!-- A few lines on where to start reading and the main entry points by Architecture's names; omit standard layout from general.md. -->

Start with `src/lib.rs`, the language-agnostic core. The runtime chain (`dioxus`) is in `src/dioxus_runtime.rs`, the browser module (`web`) in `src/web.rs`, and the table check in `src/check.rs` (whose `page_script` helper is behind `lang`). The optional language negotiation (`lang`) is in `src/lang.rs`, with the page script beside it in `src/lang.js`.

## Development

### Setup

<!-- Prerequisites, commands, and security notes beyond README Install. -->

Install Rust with `rustup`, and [mise](https://mise.jdx.dev), which manages the other tools including Node.js. Activate mise in your shell, then run in each clone:

```sh
rustup target add wasm32-unknown-unknown   # for the check of `web`
rustup component add llvm-tools-preview    # for coverage only
mise trust && mise install
mise run init                              # once per clone: the Git hooks and the Vale styles
```

### Workflow

<!-- One ordinary change from local testing through checks and pull request to release, naming only project-specific steps. -->

To try a change in an app, let the app use your clone with `cargo add wording --path <clone>`. While you work, run the checks and the tests:

```sh
mise run check   # Clippy with every feature, with none, and for the browser; secrets, the template, and the version
mise run test    # the Rust tests with every feature, the documentation tests, and the page script
```

A change to the language negotiation rule goes into both `src/lang.rs` and `src/lang.js`, with a case in `src/lang.cases.json`, which both tests read. Say in the commit message when `src/lang.js` changes, since apps using it must copy it again.

No test runs a browser, so after changing `src/web.rs` or `src/lang.js`, verify a single-page app and a full-stack app with a non-default table or language. The first paint should show the expected wording, a switch should update the text (and `<html lang>` in a single-page app using `lang`), a reload should keep the choice, and hydration should report no mismatch.

The pre-commit hook formats and lints what you commit. Before pushing, run everything on the committed state, and on `main`, release it:

```sh
mise run ci        # fmt, no diff, lint, check, build, and test
mise run release   # run ci, then set, commit, and tag the next version
git push --follow-tags
```

Change files that come from the [Copier template](https://github.com/ciuzhienki/template) there, since `mise run check` compares them. Then merge them with `mise run template:update`.
