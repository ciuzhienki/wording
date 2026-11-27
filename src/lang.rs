//! Choosing a language table by BCP 47 language tag.
//!
//! A table named by its language tag holds that language's texts; the first supported tag is the language of the default text and has no table. The match follows RFC 4647 Lookup on tags that have their likely script and region added (Unicode UTS #35), so `zh-TW` matches `zh-Hant` and `zh` matches `zh-Hans`: a language range matches the supported tag with the same language, script, and region, or else the same language and script.

/// A cookie that keeps the chosen language tag, with the name and the attributes that the app gives it. Give `name` to `lang.js` as `data-cookie` too, so that the page reads the same cookie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cookie<'a> {
    pub name: &'a str,
    /// The attributes that `web` writes after the value, such as `path=/; max-age=31536000; samesite=lax`.
    pub attributes: &'a str,
}

impl Cookie<'_> {
    /// Returns the value of this cookie in a `Cookie` header or `document.cookie`. It is untrusted: pass it to `choose` or [`negotiate`], which return only a supported tag.
    pub fn read<'h>(&self, header: &'h str) -> Option<&'h str> {
        header
            .split(';')
            .filter_map(|c| c.trim().split_once('='))
            .find(|(name, _)| *name == self.name)
            .map(|(_, value)| value)
    }
}

/// A language tag with its likely script and region added, as `Intl.Locale.prototype.maximize` or ICU4X's `LocaleExpander` gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Likely {
    pub language: String,
    pub script: String,
    pub region: String,
}

/// Returns the tag in `supported` that the first matching range in `ranges` matches, or `supported[0]` when none matches. `maximize` adds the likely script and region, or gives `None` for a range that is no language tag or names no language, as `und` does. Earlier tags in `supported` win ties.
pub fn negotiate<'a, R: AsRef<str>>(
    supported: &[&'a str],
    ranges: impl IntoIterator<Item = R>,
    maximize: impl Fn(&str) -> Option<Likely>,
) -> &'a str {
    assert!(!supported.is_empty(), "no supported language");
    let likely: Vec<(Likely, &str)> = supported
        .iter()
        .filter_map(|&tag| Some((maximize(tag)?, tag)))
        .collect();
    for range in ranges {
        let Some(wanted) = maximize(range.as_ref()) else {
            continue;
        };
        let same_script = |l: &Likely| l.language == wanted.language && l.script == wanted.script;
        let found = likely
            .iter()
            .find(|(l, _)| same_script(l) && l.region == wanted.region)
            .or_else(|| likely.iter().find(|(l, _)| same_script(l)));
        if let Some((_, tag)) = found {
            return tag;
        }
    }
    supported[0]
}

/// Returns the language ranges of an `Accept-Language` header (RFC 9110), most preferred first; ranges with `q=0` and `*` are left out.
pub fn accept_language(header: &str) -> Vec<&str> {
    let mut ranges: Vec<(&str, f32)> = header
        .split(',')
        .filter_map(|item| {
            let mut parts = item.split(';').map(str::trim);
            let range = parts.next().filter(|r| !r.is_empty() && *r != "*")?;
            let q = parts
                .find_map(|p| p.strip_prefix("q="))
                .map_or(Some(1.0), |q| q.parse::<f32>().ok())?;
            (q > 0.0 && q <= 1.0).then_some((range, q))
        })
        .collect();
    // A stable sort keeps the header's order among equal weights.
    ranges.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranges.into_iter().map(|(range, _)| range).collect()
}

/// Adds the likely script and region with the browser's `Intl.Locale`.
#[cfg(all(feature = "web", target_arch = "wasm32"))]
pub fn maximize(tag: &str) -> Option<Likely> {
    let locale = js_sys::Intl::Locale::new(tag).ok()?;
    if locale.language() == "und" {
        return None;
    }
    let likely = locale.maximize();
    let text = |s: Option<js_sys::JsString>| s.map(String::from).unwrap_or_default();
    Some(Likely {
        language: likely.language().into(),
        script: text(likely.script()),
        region: text(likely.region()),
    })
}

/// Adds the likely script and region with ICU4X, to a tag in its canonical form, as `Intl.Locale` has it, so that `iw` is `he`.
#[cfg(all(feature = "icu", not(all(feature = "web", target_arch = "wasm32"))))]
pub fn maximize(tag: &str) -> Option<Likely> {
    use icu_locale::{Locale, LocaleCanonicalizer, LocaleExpander};

    let mut locale: Locale = tag.parse().ok()?;
    if locale.id.language.is_unknown() {
        return None;
    }
    LocaleCanonicalizer::new_extended().canonicalize(&mut locale);
    let mut id = locale.id;
    LocaleExpander::new_extended().maximize(&mut id);
    Some(Likely {
        language: id.language.to_string(),
        script: id.script.map(|s| s.to_string()).unwrap_or_default(),
        region: id.region.map(|r| r.to_string()).unwrap_or_default(),
    })
}

/// Returns the tag in `supported` for a request: the language that the app kept for the visitor, `saved`, if supported, then those of the `Accept-Language` header.
#[cfg(any(feature = "icu", all(feature = "web", target_arch = "wasm32")))]
pub fn choose<'a>(
    supported: &[&'a str],
    saved: Option<&str>,
    accept_language_header: Option<&str>,
) -> &'a str {
    let ranges = saved.into_iter().chain(
        accept_language_header
            .map(accept_language)
            .unwrap_or_default(),
    );
    negotiate(supported, ranges, maximize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_ranges_by_weight() {
        assert_eq!(
            accept_language("fr-CH, fr;q=0.9, en;q=0.8, de;q=0.7, *;q=0.5"),
            ["fr-CH", "fr", "en", "de"]
        );
        assert_eq!(accept_language("en;q=0.5, ja, ko;q=0"), ["ja", "en"]);
        assert_eq!(accept_language("ja;q=x, de"), ["de"]);
        assert_eq!(accept_language("ja;q=NaN, ko;q=inf, fr;q=1.5, de"), ["de"]);
        assert!(accept_language("").is_empty());
    }

    #[test]
    fn reads_the_cookie_that_the_app_names() {
        let cookie = Cookie {
            name: "site-lang",
            attributes: "",
        };
        assert_eq!(cookie.read("lang=ja; site-lang=zh-Hant"), Some("zh-Hant"));
        assert_eq!(cookie.read("lang=de"), None);
        assert_eq!(cookie.read("site-lang=zh-Hant=x"), Some("zh-Hant=x"));
    }

    // Shares `lang.cases.json` with `lang.test.mjs`.
    #[cfg(feature = "icu")]
    #[test]
    fn negotiates_by_likely_subtags() {
        #[derive(Debug)]
        struct Case<'a> {
            ranges: Vec<&'a str>,
            cookie: &'a str,
            want: &'a str,
        }
        fn strings(value: &serde_json::Value) -> Vec<&str> {
            let items = value.as_array().unwrap();
            items.iter().map(|item| item.as_str().unwrap()).collect()
        }
        let file: serde_json::Value =
            serde_json::from_str(include_str!("lang.cases.json")).unwrap();
        let supported = strings(&file["supported"]);
        let cookie = Cookie {
            name: "lang",
            attributes: "",
        };
        let cases = file["cases"].as_array().unwrap().iter().map(|case| Case {
            ranges: strings(&case[0]),
            cookie: case[1].as_str().unwrap(),
            want: case[2].as_str().unwrap(),
        });
        for case in cases {
            let saved = cookie.read(case.cookie);
            let ranges = saved.into_iter().chain(case.ranges.iter().copied());
            assert_eq!(
                negotiate(&supported, ranges, maximize),
                case.want,
                "{case:?}"
            );
        }
    }

    #[cfg(feature = "icu")]
    #[test]
    fn chooses_the_saved_language_before_the_header() {
        let supported = ["en", "zh-Hant", "ja"];
        assert_eq!(choose(&supported, Some("zh-Hant"), Some("ja")), "zh-Hant");
        assert_eq!(choose(&supported, Some("../x"), Some("sv, ja;q=0.5")), "ja");
        assert_eq!(choose(&supported, None, None), "en");
    }
}
