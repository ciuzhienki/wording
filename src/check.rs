//! Checks of a project's tables against its code, for the project's tests.
//!
//! ```no_run
//! let report = wording::check::check("src".as_ref(), "public/locales".as_ref()).unwrap();
//! let problems = report.problems(|_table| true);
//! assert!(problems.is_empty(), "{problems:#?}");
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::safe_path;

/// What [`check`] found.
#[derive(Debug, Default)]
pub struct Report {
    pub texts: BTreeSet<String>,
    pub docs: BTreeSet<String>,
    pub missing_docs: Vec<String>,
    pub tables: BTreeMap<String, TableReport>,
}

/// What [`check`] found in one table.
#[derive(Debug, Default)]
pub struct TableReport {
    pub missing: Vec<String>,
    pub unused: Vec<String>,
    pub placeholders: Vec<String>,
    pub missing_docs: Vec<String>,
}

impl Report {
    /// Describes each problem. Tables for which `complete` is true must have every marked text, as language tables do; others, such as a brand's, may have some.
    pub fn problems(&self, complete: impl Fn(&str) -> bool) -> Vec<String> {
        let mut out: Vec<String> = self
            .missing_docs
            .iter()
            .map(|doc| format!("doc!(\"{doc}\") has no file"))
            .collect();
        for (name, table) in &self.tables {
            if complete(name) {
                out.extend(
                    table
                        .missing
                        .iter()
                        .map(|t| format!("{name} lacks \"{t}\"")),
                );
            }
            out.extend(
                table
                    .unused
                    .iter()
                    .map(|t| format!("{name} has unused \"{t}\"")),
            );
            out.extend(
                table
                    .placeholders
                    .iter()
                    .map(|t| format!("{name}: the {{names}} of \"{t}\" differ")),
            );
            out.extend(
                table
                    .missing_docs
                    .iter()
                    .map(|f| format!("{name} maps to missing file \"{f}\"")),
            );
        }
        out
    }
}

/// Compares the texts that `src` marks with the tables (`*.json`) and files in `tables`.
pub fn check(src: &Path, tables: &Path) -> Result<Report, String> {
    let mut report = Report::default();
    scan(src, &mut report)?;
    for doc in &report.docs {
        if safe_path(doc).is_err() || !tables.join(doc).is_file() {
            report.missing_docs.push(doc.clone());
        }
    }
    let entries =
        fs::read_dir(tables).map_err(|err| format!("read {}: {err}", tables.display()))?;
    for entry in entries {
        let path = entry.map_err(|err| err.to_string())?.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let json =
            fs::read_to_string(&path).map_err(|err| format!("read {}: {err}", path.display()))?;
        let texts: BTreeMap<String, String> =
            serde_json::from_str(json.strip_prefix('\u{feff}').unwrap_or(&json))
                .map_err(|err| format!("read {}: {err}", path.display()))?;
        report
            .tables
            .insert(name, check_table(&report, tables, &texts));
    }
    Ok(report)
}

fn check_table(report: &Report, dir: &Path, texts: &BTreeMap<String, String>) -> TableReport {
    let has = |key: &String| texts.get(key).is_some_and(|t| !t.is_empty());
    let marked = |key: &String| report.texts.contains(key) || report.docs.contains(key);
    let mut table = TableReport {
        missing: report
            .texts
            .iter()
            .chain(&report.docs)
            .filter(|k| !has(k))
            .cloned()
            .collect(),
        unused: texts.keys().filter(|k| !marked(k)).cloned().collect(),
        ..TableReport::default()
    };
    for (key, text) in texts.iter().filter(|(k, t)| marked(k) && !t.is_empty()) {
        if report.docs.contains(key) {
            if safe_path(text).is_err() || !dir.join(text).is_file() {
                table.missing_docs.push(text.clone());
            }
        } else if placeholders(key) != placeholders(text) {
            table.placeholders.push(key.clone());
        }
    }
    table
}

/// Collects the literals right after `t!(`, `n!(`, and `doc!(` in the `.rs` files under `dir`. Only plain string literals count, not raw ones.
fn scan(dir: &Path, report: &mut Report) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|err| format!("read {}: {err}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|err| err.to_string())?.path();
        if path.is_dir() {
            scan(&path, report)?;
            continue;
        }
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let source =
            fs::read_to_string(&path).map_err(|err| format!("read {}: {err}", path.display()))?;
        for (marker, docs) in [("t!(", false), ("n!(", false), ("doc!(", true)] {
            for (start, _) in source.match_indices(marker) {
                // Skips `format!(`, `println!(`, and the like.
                if source[..start].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let rest = source[start + marker.len()..].trim_start();
                if let Some(literal) = rest.strip_prefix('"') {
                    let set = if docs {
                        &mut report.docs
                    } else {
                        &mut report.texts
                    };
                    set.insert(rust_string(literal));
                }
            }
        }
    }
    Ok(())
}

/// Reads a Rust string literal up to its closing quote, with its escapes, as the compiler does.
fn rust_string(source: &str) -> String {
    let mut out = String::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            // The compiler reads a CRLF line ending as LF.
            '\r' if chars.peek() == Some(&'\n') => {}
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('0') => out.push('\0'),
                Some('x') => {
                    let hex: String = chars.by_ref().take(2).collect();
                    out.extend(u8::from_str_radix(&hex, 16).ok().map(char::from));
                }
                Some('u') => {
                    let hex: String = chars.by_ref().skip(1).take_while(|&c| c != '}').collect();
                    let code = u32::from_str_radix(&hex.replace('_', ""), 16).ok();
                    out.extend(code.and_then(char::from_u32));
                }
                // A backslash at the end of a line skips the line break and the indentation after it.
                Some('\n' | '\r') => while chars.next_if(char::is_ascii_whitespace).is_some() {},
                Some(c) => out.push(c),
                None => break,
            },
            c => out.push(c),
        }
    }
    out
}

fn placeholders(text: &str) -> BTreeSet<&str> {
    text.split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}').map(|(name, _)| name))
        .filter(|name| !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .collect()
}

/// The parameters of `lang.js` in a page, which a test compares with those of the app, so that the server, the page, and the app agree.
#[cfg(feature = "lang")]
#[derive(Debug, PartialEq, Eq)]
pub struct PageScript {
    /// The tags of `data-languages`.
    pub languages: Vec<String>,
    /// `data-base`, where the tables are.
    pub base: Option<String>,
    /// `data-cookie`, the name of the cookie that keeps the choice, if any.
    pub cookie: Option<String>,
}

/// Returns the parameters of the first tag in `html` that has a `data-languages` attribute, as `lang.js` reads them.
#[cfg(feature = "lang")]
pub fn page_script(html: &str) -> Option<PageScript> {
    let at = html.find("data-languages=")?;
    let start = html[..at].rfind('<')?;
    let tag = &html[start..at + html[at..].find('>')?];
    Some(PageScript {
        languages: attribute(tag, "data-languages")?
            .split_whitespace()
            .map(String::from)
            .collect(),
        base: attribute(tag, "data-base").map(String::from),
        cookie: attribute(tag, "data-cookie").map(String::from),
    })
}

/// Returns the quoted value of attribute `name` in `tag`.
#[cfg(feature = "lang")]
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let rest = tag
        .match_indices(name)
        .filter(|(i, _)| tag[..*i].ends_with(char::is_whitespace))
        .find_map(|(i, _)| tag[i + name.len()..].strip_prefix('='))?;
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let (value, _) = rest[1..].split_once(quote)?;
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_each_problem() {
        let root = std::env::temp_dir().join(format!("wording-check-{}", std::process::id()));
        let (src, tables) = (root.join("src"), root.join("locales"));
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&tables).unwrap();
        // Spelled in parts, so that this file's own text is no marker.
        let marked = [
            "t",
            "!(\"Play\"); wording::t",
            "!(\n  \"volume {level}%\", level);",
        ]
        .concat()
            + &[
                "format",
                "!(\"x\"); n",
                "!(\"Mute\"); doc",
                "!(\"help.md\"); doc",
                "!(\"gone.md\");",
            ]
            .concat();
        fs::write(src.join("main.rs"), marked).unwrap();
        fs::write(tables.join("help.md"), "Help").unwrap();
        fs::write(tables.join("help.zh-Hans.md"), "帮助").unwrap();
        fs::write(
            tables.join("zh-Hans.json"),
            r#"{"Play": "播放", "volume {level}%": "音量 {value}%", "Mute": "",
                "help.md": "help.zh-Hans.md", "gone.md": "../x.md", "Old": "旧"}"#,
        )
        .unwrap();
        fs::write(tables.join("acme.json"), "\u{feff}{\"Play\": \"Go\"}").unwrap();

        let report = check(&src, &tables).unwrap();
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(
            report.texts,
            BTreeSet::from(["Play", "volume {level}%", "Mute"].map(String::from))
        );
        assert_eq!(report.missing_docs, ["gone.md"]);
        let zh = &report.tables["zh-Hans"];
        assert_eq!(zh.missing, ["Mute"]);
        assert_eq!(zh.unused, ["Old"]);
        assert_eq!(zh.placeholders, ["volume {level}%"]);
        assert_eq!(zh.missing_docs, ["../x.md"]);
        let problems = report.problems(|name| name != "acme");
        assert!(
            !problems.iter().any(|p| p.starts_with("acme lacks")),
            "{problems:#?}"
        );
        assert!(
            problems.contains(&"zh-Hans lacks \"Mute\"".to_string()),
            "{problems:#?}"
        );
    }

    #[test]
    fn reads_escapes_as_the_compiler_does() {
        let source = "a\\u{e9}\\x41\\t\\0\\\"b\\\r\n    c\r\nd\" t!(\"next\")";
        assert_eq!(rust_string(source), "a\u{e9}A\t\0\"bc\nd");
    }

    #[cfg(feature = "lang")]
    #[test]
    fn reads_the_page_script() {
        let html = "<p data-base=\"no\"></p>\n<script data-database='x' data-languages=\"en\n  zh-Hans\" data-base=\"/l10n/\"\n  data-cookie='site-lang'>";
        assert_eq!(
            page_script(html),
            Some(PageScript {
                languages: vec!["en".into(), "zh-Hans".into()],
                base: Some("/l10n/".into()),
                cookie: Some("site-lang".into()),
            })
        );
        let bare = page_script("<script data-languages='en'>").unwrap();
        assert_eq!((bare.base, bare.cookie), (None, None));
        assert_eq!(page_script("<p>none</p>"), None);
        assert_eq!(page_script("<script data-languages=en>"), None);
    }
}
