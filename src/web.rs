//! Tables and long text in the browser.
//!
//! [`load`] fetches tables and [`read`] fetches long text. With the `lang` feature, `lang.js`, inline in the page's `<head>`, picks the language before the app loads and starts fetching its table; `start` waits for it.

#[cfg(target_arch = "wasm32")]
use std::collections::HashMap;

use js_sys::Reflect;
#[cfg(target_arch = "wasm32")]
use js_sys::{JSON, Object};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

#[cfg(feature = "lang")]
use crate::lang::Cookie;
#[cfg(feature = "lang")]
use crate::set;
use crate::{Table, insert, safe_path};

/// Fetches table `name` from `<base><name>.json` and keeps it, unless it is kept already.
pub async fn load(base: &str, name: &str) -> Result<&'static Table, String> {
    if let Some(found) = crate::table(name) {
        return Ok(found);
    }
    let json = read(base, &format!("{}.json", safe_path(name)?)).await?;
    insert(name, &json)
}

/// Makes the language that `lang.js` picked the active chain. Call it before the app launches, so that nothing shows in the default language first. On failure the page stays in the default language.
#[cfg(feature = "lang")]
pub async fn start() -> Result<(), String> {
    let window = web_sys::window().ok_or("no window")?;
    let early = Reflect::get(&window, &"wording".into())
        .ok()
        .filter(JsValue::is_object)
        .ok_or("no window.wording: add the lang.js of wording to the page")?;
    let field = |name: &str| Reflect::get(&early, &name.into()).ok();
    let tag = field("lang")
        .and_then(|v| v.as_string())
        .unwrap_or_default();
    let default = field("default")
        .and_then(|v| v.as_string())
        .unwrap_or_default();
    let Some(request) = field("texts").and_then(|v| v.dyn_into::<js_sys::Promise>().ok()) else {
        return Ok(());
    };
    let loaded = async { insert(&tag, &body(request).await?) }.await;
    match loaded {
        Ok(table) => {
            set(vec![table]);
            Ok(())
        }
        Err(err) => {
            set_page_lang(&default);
            Err(format!("load language {tag}: {err}"))
        }
    }
}

/// Switches to language `tag` from `supported`, whose first tag is the default text's, fetching its table from `<base><tag>.json` if needed, and sets the page's `lang`. Keeping the choice for the next visit is the app's, such as with [`Cookie::save`].
#[cfg(feature = "lang")]
pub async fn switch(base: &str, supported: &[&str], tag: &str) -> Result<(), String> {
    if !supported.contains(&tag) {
        return Err(format!("unsupported language: {tag}"));
    }
    let chain = if tag == supported[0] {
        Vec::new()
    } else {
        vec![load(base, tag).await?]
    };
    set(chain);
    set_page_lang(tag);
    Ok(())
}

/// Returns the tag in `supported` for the visitor, as `lang.js` picks it: the language that the app kept, `saved`, if supported, then those of the browser.
#[cfg(all(feature = "lang", any(target_arch = "wasm32", feature = "icu")))]
pub fn choose<'a>(supported: &[&'a str], saved: Option<&str>) -> &'a str {
    let browser = web_sys::window().map_or_else(Vec::new, |w| {
        let languages = w.navigator().languages();
        languages.iter().filter_map(|tag| tag.as_string()).collect()
    });
    let ranges = saved.map(String::from).into_iter().chain(browser);
    crate::lang::negotiate(supported, ranges, crate::lang::maximize)
}

#[cfg(feature = "lang")]
impl Cookie<'_> {
    /// Returns the value of this cookie in the page. It is untrusted: pass it to `choose`.
    pub fn read_page(&self) -> Option<String> {
        let cookies = document()
            .ok()
            .and_then(|d| d.dyn_into::<web_sys::HtmlDocument>().ok())
            .and_then(|d| d.cookie().ok())
            .unwrap_or_default();
        self.read(&cookies).map(String::from)
    }

    /// Keeps `tag` in this cookie, so that the next visit, and the server, start in it.
    pub fn save(&self, tag: &str) -> Result<(), String> {
        // A tag goes into the cookie string as it is, so it may hold no `;` or `=` of its own.
        if tag.is_empty() || !tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(format!("not a language tag: {tag}"));
        }
        self.write(tag, "")
    }

    /// Forgets the kept language, so that the browser's languages decide again. It writes the same attributes as [`Cookie::save`], so that the browser drops the same cookie.
    pub fn forget(&self) -> Result<(), String> {
        // The last `max-age` wins over one in the attributes.
        self.write("", "; max-age=0")
    }

    fn write(&self, value: &str, last: &str) -> Result<(), String> {
        let name = self.name;
        if name.is_empty() || name.contains(|c: char| c == ';' || c == '=' || c.is_whitespace()) {
            return Err(format!("not a cookie name: {name}"));
        }
        let attributes = match self.attributes {
            "" => String::new(),
            attributes => format!("; {attributes}"),
        };
        let document: web_sys::HtmlDocument = document()?.unchecked_into();
        document
            .set_cookie(&format!("{name}={value}{attributes}{last}"))
            .map_err(describe)
    }
}

/// Reads long text `path`, as `doc!` gives it, from `<base><path>`.
pub async fn read(base: &str, path: &str) -> Result<String, String> {
    fetch(&address(base, path)?).await
}

/// Returns the URL of long text `path`, which comes from a table.
fn address(base: &str, path: &str) -> Result<String, String> {
    Ok(format!("{base}{}", safe_path(path)?))
}

/// Reads a table: a JSON object of strings, parsed by the browser.
#[cfg(target_arch = "wasm32")]
pub(crate) fn parse(json: &str) -> Result<HashMap<String, String>, String> {
    let value = JSON::parse(json).map_err(describe)?;
    if !value.is_object() || js_sys::Array::is_array(&value) {
        return Err("not a JSON object".into());
    }
    Object::entries(value.unchecked_ref())
        .iter()
        .map(|entry| {
            let key = Reflect::get_u32(&entry, 0).ok().and_then(|k| k.as_string());
            let text = Reflect::get_u32(&entry, 1).ok().and_then(|t| t.as_string());
            match (key, text) {
                (Some(key), Some(text)) => Ok((key, text)),
                (key, _) => Err(format!("not a string: {}", key.unwrap_or_default())),
            }
        })
        .collect()
}

async fn fetch(url: &str) -> Result<String, String> {
    let window = web_sys::window().ok_or("no window")?;
    body(window.fetch_with_str(url))
        .await
        .map_err(|err| format!("fetch {url}: {err}"))
}

async fn body(request: js_sys::Promise) -> Result<String, String> {
    let response: web_sys::Response = JsFuture::from(request)
        .await
        .map_err(describe)?
        .unchecked_into();
    if !response.ok() {
        return Err(format!("HTTP {}", response.status()));
    }
    let text = JsFuture::from(response.text().map_err(describe)?)
        .await
        .map_err(describe)?;
    Ok(text.as_string().unwrap_or_default())
}

#[cfg(feature = "lang")]
fn document() -> Result<web_sys::Document, String> {
    web_sys::window()
        .and_then(|w| w.document())
        .ok_or_else(|| "no document".into())
}

#[cfg(feature = "lang")]
fn set_page_lang(tag: &str) {
    if let Some(root) = document().ok().and_then(|d| d.document_element()) {
        let _ = root.set_attribute("lang", tag);
    }
}

fn describe(err: JsValue) -> String {
    Reflect::get(&err, &"message".into())
        .ok()
        .and_then(|m| m.as_string())
        .unwrap_or_else(|| format!("{err:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetches_no_file_out_of_the_folder() {
        assert_eq!(address("/docs/", "help.md").unwrap(), "/docs/help.md");
        assert!(address("/docs/", "../help.md").is_err());
    }

    #[cfg(feature = "lang")]
    #[test]
    fn saves_only_language_tags() {
        let cookie = Cookie {
            name: "lang",
            attributes: "path=/",
        };
        for tag in ["", "en; domain=example.com", "zh Hans", "a=b"] {
            assert_eq!(
                cookie.save(tag),
                Err(format!("not a language tag: {tag}")),
                "{tag}"
            );
        }
        for name in ["", "a=b", "lang; domain=example.com"] {
            let cookie = Cookie {
                name,
                attributes: "",
            };
            assert_eq!(cookie.forget(), Err(format!("not a cookie name: {name}")));
        }
    }
}
