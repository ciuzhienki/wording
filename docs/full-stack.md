# Full-Stack Apps

A full-stack `dioxus` app renders each page twice, first on the server and then in the browser, which takes the page over by hydration. The first render of the browser must show the same text, so the server sends the table with the page, and the browser renders from it. The example below uses the constants of the [README](../README.md#offer-languages).

The app is compiled once for each side. In its `Cargo.toml`, enable `wording/dioxus` in both its `server` and its `web` feature, `wording/icu` in `server`, and `wording/web` and `wording/lang` in `web`.

The root component chooses the language, loads its table with a server function, and sets the chain while it renders. The result of the loader travels with the page, as the table that the browser starts from. `wording::insert` adds the table to those that the program knows. On the server, `cookie_header` and `accept_language_header` are the headers of the request:

```rust
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Table { tag: String, json: String }

#[get("/api/l10n/{tag}")]
async fn table(tag: String) -> Result<Option<Table>, ServerFnError> {
    // Only a supported tag names a file.
    let Some(&tag) = LANGUAGES[1..].iter().find(|t| **t == tag) else { return Ok(None) };
    let json = std::fs::read_to_string(format!("public/locales/{tag}.json")).map_err(ServerFnError::new)?;
    Ok(Some(Table { tag: tag.to_owned(), json }))
}

#[component]
fn Layout() -> Element {
    let lang = use_signal(|| {
        #[cfg(feature = "server")]
        return wording::lang::choose(&LANGUAGES, cookie_header.and_then(|h| COOKIE.read(h)), accept_language_header);
        #[cfg(not(feature = "server"))]
        wording::web::choose(&LANGUAGES, COOKIE.read_page().as_deref())
    });
    let table = use_loader(move || table(lang().to_owned()))?;
    let chain = table.read().as_ref().and_then(|t| wording::insert(&t.tag, &t.json).ok());
    wording::set(chain.into_iter().collect());
    rsx! { Outlet::<Route> {} }
}
```

Write to `lang` to switch the language, and keep the choice with `COOKIE.save(tag)`, which the server reads on the next visit. `COOKIE.forget()` lets the languages of the browser decide again. While the table of the new language is loading, the old language stays, because the chain follows the table that has loaded rather than `lang`. A table that cannot be read leaves the page in the default text, so [check the tables](../README.md#check-the-tables) in a test. The example leaves the `lang` attribute of the page to the app.

A server function may run outside the runtime of the app, so look text up in it inside `wording::scope`, after the last `await`.

If hydration fails, check that both sides read the same cookie and offer the same languages. After a change to a table file, restart the server too, since it reads a table once.
