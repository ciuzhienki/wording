//! Text that varies by configuration, such as the language.
//!
//! The default text is its own key. `t!("Play")` looks it up in each table of the active chain in turn and gives the first match, or "Play" when no table has it. A table is a JSON object from default text to the text that replaces it; with the `lang` feature, `lang` picks language tables, and other tables, such as a brand's, can go before them in the chain.
//!
//! Long text keeps its own files: `doc!("help.md")` gives the file that the chain maps "help.md" to, or "help.md" itself, and [`read`] loads it.
//!
//! The active chain is that of the innermost [`scope`] on this thread, else, with the `dioxus` feature, that of the current `dioxus` runtime, else the global one.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::{Display, Write};
use std::sync::RwLock;

pub mod check;
#[cfg(feature = "dioxus")]
mod dioxus_runtime;
#[cfg(feature = "lang")]
pub mod lang;
#[cfg(feature = "web")]
pub mod web;

/// Texts that replace default texts.
#[derive(Debug)]
pub struct Table {
    name: String,
    texts: HashMap<String, String>,
}

impl Table {
    pub fn name(&'static self) -> &'static str {
        &self.name
    }

    pub fn get(&'static self, default: &str) -> Option<&'static str> {
        self.texts.get(default).map(String::as_str)
    }
}

/// Tables kept for the life of the program, so that lookups give `'static` text. Each name is read once.
static TABLES: RwLock<Vec<&'static Table>> = RwLock::new(Vec::new());

/// The global chain, which each new `dioxus` runtime starts from.
static SHARED: RwLock<Vec<&'static Table>> = RwLock::new(Vec::new());

thread_local! {
    static SCOPED: RefCell<Option<Vec<&'static Table>>> = const { RefCell::new(None) };
}

/// Returns the table named `name`, if it was inserted.
pub fn table(name: &str) -> Option<&'static Table> {
    TABLES
        .read()
        .unwrap()
        .iter()
        .copied()
        .find(|t| t.name == name)
}

/// Reads table `name` from `json`, a JSON object of strings, and keeps it; a table that is already kept is not read again. Empty texts are left out.
pub fn insert(name: &str, json: &str) -> Result<&'static Table, String> {
    if let Some(found) = table(name) {
        return Ok(found);
    }
    let mut texts = parse(json).map_err(|err| format!("read table {name}: {err}"))?;
    texts.retain(|_, text| !text.is_empty());
    let mut tables = TABLES.write().unwrap();
    if let Some(found) = tables.iter().copied().find(|t| t.name == name) {
        return Ok(found);
    }
    let table: &'static Table = Box::leak(Box::new(Table {
        name: name.to_string(),
        texts,
    }));
    tables.push(table);
    Ok(table)
}

#[cfg(not(all(feature = "web", target_arch = "wasm32")))]
fn parse(json: &str) -> Result<HashMap<String, String>, String> {
    // The browser drops a byte order mark as it reads the response.
    serde_json::from_str(json.strip_prefix('\u{feff}').unwrap_or(json))
        .map_err(|err| err.to_string())
}

#[cfg(all(feature = "web", target_arch = "wasm32"))]
fn parse(json: &str) -> Result<HashMap<String, String>, String> {
    web::parse(json)
}

/// Makes `chain` the chain that [`text`] looks in: that of the innermost [`scope`], else that of the current `dioxus` runtime, whose components then show the new text, else the global one. A scope forgets it at its end. A component may call it while it renders, before its children; the same chain changes nothing.
///
/// In the browser, which runs one app, it sets the global chain too, except in a scope. The browser is a build with the `web` feature for `wasm32`; any other build counts as a server, even one for `wasm32`, such as for WASI or a JavaScript host. A server sets no global chain inside a runtime or a scope, so that requests never mix.
pub fn set(chain: Vec<&'static Table>) {
    if SCOPED.with_borrow(Option::is_some) {
        SCOPED.set(Some(chain));
        return;
    }
    #[cfg(feature = "dioxus")]
    if dioxus_runtime::active() {
        dioxus_runtime::set(&chain);
        if cfg!(not(all(feature = "web", target_arch = "wasm32"))) {
            return;
        }
    }
    *SHARED.write().unwrap() = chain;
}

/// Runs `f` with `chain` as the active chain on this thread, as for a request that renders without a `dioxus` runtime. It covers only the code that `f` runs at once, not a future that `f` returns.
pub fn scope<T>(chain: Vec<&'static Table>, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Vec<&'static Table>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            SCOPED.set(self.0.take());
        }
    }
    let _restore = Restore(SCOPED.replace(Some(chain)));
    f()
}

/// Returns the names of the active chain's tables.
pub fn chain() -> Vec<&'static str> {
    with_chain(|chain| chain.iter().map(|t| t.name()).collect())
}

/// Returns the text that replaces `default` in the active chain, or `default`.
pub fn text(default: &'static str) -> &'static str {
    with_chain(|chain| chain.iter().find_map(|t| t.get(default)).unwrap_or(default))
}

fn with_chain<T>(f: impl FnOnce(&[&'static Table]) -> T) -> T {
    let mut f = Some(f);
    let scoped =
        SCOPED.with_borrow(|scoped| scoped.as_deref().map(|chain| f.take().unwrap()(chain)));
    let Some(f) = f else {
        return scoped.unwrap();
    };
    #[cfg(feature = "dioxus")]
    if dioxus_runtime::active() {
        return dioxus_runtime::with(f);
    }
    f(&SHARED.read().unwrap())
}

/// Replaces each `{name}` in `text` with its value, in one pass, so that a value's own braces stay as they are.
pub fn fill(text: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let found = after.find('}').and_then(|close| {
            let name = &after[..close];
            let value = values.iter().find(|(n, _)| *n == name)?.1;
            Some((close, value))
        });
        match found {
            Some((close, value)) => {
                let _ = write!(out, "{value}");
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Checks that `path`, a file name from a table, stays inside its folder.
pub fn safe_path(path: &str) -> Result<&str, String> {
    let unsafe_part = path.is_empty()
        || path.starts_with(['/', '\\'])
        || path.contains([':', '%']) // A URL decodes `%2e%2e` to `..`.
        || path.contains(|c: char| c.is_ascii_control()) // A URL drops tabs and line breaks.
        || path.split(['/', '\\']).any(|part| part == "..");
    if unsafe_part {
        Err(format!("unsafe file name: {path}"))
    } else {
        Ok(path)
    }
}

/// Reads long text `path`, as `doc!` gives it, from folder `dir`.
#[cfg(not(all(feature = "web", target_arch = "wasm32")))]
pub fn read(dir: &std::path::Path, path: &str) -> Result<String, String> {
    let file = dir.join(safe_path(path)?);
    std::fs::read_to_string(&file).map_err(|err| format!("read {}: {err}", file.display()))
}

/// Reads table `name` from `dir/<name>.json` and keeps it, unless it is kept already.
#[cfg(not(all(feature = "web", target_arch = "wasm32")))]
pub fn load(dir: &std::path::Path, name: &str) -> Result<&'static Table, String> {
    if let Some(found) = table(name) {
        return Ok(found);
    }
    let json = read(dir, &format!("{}.json", safe_path(name)?))?;
    insert(name, &json)
}

/// Gives text in the active chain: `t!("Play")`, or with values, `t!("volume {level}%", level = shown)`, where a lone name, as in `t!("added {url}", url)`, takes the variable of that name.
#[macro_export]
macro_rules! t {
    (@value $name:ident) => {
        $name
    };
    (@value $name:ident $value:expr) => {
        $value
    };
    ($text:literal) => {
        $crate::text($text)
    };
    ($text:literal, $($name:ident $(= $value:expr)?),+ $(,)?) => {
        $crate::fill(
            $crate::text($text),
            &[$((
                stringify!($name),
                &$crate::t!(@value $name $($value)?) as &dyn ::std::fmt::Display,
            )),+],
        )
    };
}

/// Marks default text that is stored before it shows, as in a constant; [`text`] gives it in the active chain where it shows. The mark lets [`check`] find it.
#[macro_export]
macro_rules! n {
    ($text:literal) => {
        $text
    };
}

/// Gives the file of long text in the active chain, for [`read`] or `web::read`.
#[macro_export]
macro_rules! doc {
    ($path:literal) => {
        $crate::text($path)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_values_by_name() {
        let level = 40;
        assert_eq!(t!("volume {level}%", level), "volume 40%");
        assert_eq!(t!("{a} – {b}", a = "x", b = 2.5), "x – 2.5");
        assert_eq!(t!("{a} {b}", a = "{b}", b = "x"), "{b} x");
        assert_eq!(t!("{{a}} {c}", a = 1), "{1} {c}");
    }

    #[test]
    fn rejects_paths_out_of_the_folder() {
        assert!(safe_path("help/intro.zh-Hans.md").is_ok());
        for path in [
            "",
            "/etc/passwd",
            "../x",
            "a/../../x",
            "C:x",
            "https://example.com/x",
            "%2e%2e/a",
            ".\t./a",
            ".\n./a",
        ] {
            assert!(safe_path(path).is_err(), "{path}");
        }
    }

    #[cfg(not(all(feature = "web", target_arch = "wasm32")))]
    #[test]
    fn reads_no_file_out_of_the_folder() {
        let root = std::env::temp_dir().join(format!("wording-read-{}", std::process::id()));
        let dir = root.join("locales");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(root.join("outside.json"), "{}").unwrap();
        std::fs::write(dir.join("inside.json"), "{}").unwrap();
        assert_eq!(read(&dir, "inside.json").unwrap(), "{}");
        assert!(read(&dir, "../outside.json").is_err());
        assert!(load(&dir, "../outside").is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn keeps_each_table_once() {
        let first = insert("keeps-once", r#"{"Play": "播放", "Stop": ""}"#).unwrap();
        let again = insert("keeps-once", r#"{"Play": "other"}"#).unwrap();
        assert!(std::ptr::eq(first, again));
        assert_eq!(first.get("Play"), Some("播放"));
        assert_eq!(
            first.get("Stop"),
            None,
            "empty text falls back to the default"
        );
        let marked = insert("byte-order-mark", "\u{feff}{\"Play\": \"播放\"}").unwrap();
        assert_eq!(marked.get("Play"), Some("播放"));
        assert!(insert("not-strings", r#"{"Play": 1}"#).is_err());
        assert!(insert("not-object", "[]").is_err());
    }

    /// The global chain of the tests, which only "Quit" reads, so that tests running at once agree.
    pub(crate) fn set_global() {
        set(vec![insert("global", r#"{"Quit": "退出"}"#).unwrap()]);
    }

    #[test]
    fn sets_the_global_chain() {
        set_global();
        assert_eq!(t!("Quit"), "退出");
        assert_eq!(scope(Vec::new(), || t!("Quit")), "Quit", "a scope wins");
    }

    #[test]
    fn scopes_nest_and_restore() {
        let zh = insert("zh-Hans-scope", r#"{"Play": "播放", "Stop": "停止"}"#).unwrap();
        let acme = insert("acme-scope", r#"{"Play": "Go"}"#).unwrap();
        scope(vec![zh], || {
            assert_eq!(t!("Play"), "播放");
            scope(vec![acme, zh], || {
                assert_eq!(chain(), ["acme-scope", "zh-Hans-scope"]);
                assert_eq!((t!("Play"), t!("Stop")), ("Go", "停止"));
            });
            assert_eq!(t!("Play"), "播放");
            set(vec![acme]);
            assert_eq!(t!("Play"), "Go", "set changes the scope");
        });
        assert_eq!(t!("Play"), "Play", "and nothing outside it");
        let _ = std::panic::catch_unwind(|| scope(vec![zh], || panic!("in scope")));
        assert_eq!(t!("Play"), "Play", "restored after a panic");
    }
}
