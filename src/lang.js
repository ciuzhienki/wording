// Inline in `<head>` with `data-languages` (default first), `data-base`, and optional `data-cookie`.
// Picks the language before the app loads, sets `<html lang>`, and starts fetching its table for `wording::web::start`.
(() => {
	const params = document.currentScript.dataset;
	const LANGUAGES = (params.languages ?? "").split(/\s+/).filter(Boolean);
	const BASE = params.base;
	if (LANGUAGES.length === 0 || BASE === undefined) {
		throw new Error(
			"wording: give the script of lang.js a data-languages and a data-base",
		);
	}
	const likely = (tag) => {
		try {
			const locale = new Intl.Locale(tag);
			// Undetermined, which would otherwise become the most likely language.
			return locale.language === "und" ? null : locale.maximize();
		} catch {
			return null; // Not a language tag, as a cookie may hold.
		}
	};
	const supported = LANGUAGES.map((tag) => [likely(tag), tag]).filter(
		([l]) => l,
	);
	const match = (range) => {
		const wanted = likely(range);
		if (!wanted) return undefined;
		const sameScript = ([l]) =>
			l.language === wanted.language && l.script === wanted.script;
		const found =
			supported.find((s) => sameScript(s) && s[0].region === wanted.region) ??
			supported.find(sameScript);
		return found?.[1];
	};
	// Split at the first "=", as wording::lang::Cookie::read does, rather than matched with a RegExp, so that the name needs no escaping.
	const saved =
		params.cookie &&
		document.cookie
			.split(";")
			.map((c) => c.trim())
			.filter((c) => c.includes("="))
			.map((c) => [c.slice(0, c.indexOf("=")), c.slice(c.indexOf("=") + 1)])
			.find(([name]) => name === params.cookie)?.[1];
	const ranges = saved ? [saved, ...navigator.languages] : navigator.languages;
	const lang = ranges.map(match).find(Boolean) ?? LANGUAGES[0];
	document.documentElement.lang = lang;
	window.wording = {
		lang,
		default: LANGUAGES[0],
		texts: lang === LANGUAGES[0] ? null : fetch(`${BASE}${lang}.json`),
	};
})();
