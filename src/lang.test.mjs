// Runs lang.js with stand-ins for the page, against the same cases as wording::lang::negotiate.
import { readFileSync } from "node:fs";

const source = readFileSync(new URL("lang.js", import.meta.url), "utf8");
// Shared with the test of wording::lang::negotiate.
const { supported, cases } = JSON.parse(
	readFileSync(new URL("lang.cases.json", import.meta.url), "utf8"),
);
const params = {
	languages: supported.join(" "),
	base: "locales/",
	cookie: "lang",
};

// Runs lang.js as an inline script with these attributes, and returns the language it picked and the URL it fetched.
const run = (dataset, ranges, cookie) => {
	const document = {
		cookie,
		currentScript: { dataset },
		documentElement: { lang: "" },
	};
	const window = {};
	let fetched = null;
	const fetch = (url) => {
		fetched = url;
		return Promise.resolve();
	};
	new Function("navigator", "document", "window", "fetch", source)(
		{ languages: ranges },
		document,
		window,
		fetch,
	);
	if (document.documentElement.lang !== window.wording.lang) {
		throw new Error(`the page's lang ${document.documentElement.lang} differs`);
	}
	return [window.wording.lang, fetched];
};

let failed = 0;
const fail = (message) => {
	failed++;
	console.error(`E ${message}`);
};
for (const [ranges, cookie, want] of cases) {
	const [lang, fetched] = run(params, ranges, cookie);
	const wantFetch = want === "en" ? null : `locales/${want}.json`;
	if (lang !== want || fetched !== wantFetch) {
		fail(
			`${JSON.stringify(ranges)} ${cookie}: got ${lang}, fetched ${fetched}`,
		);
	}
}

// Inline, a closing script tag would end the script, even in a comment.
if (/<\/script/i.test(source)) fail("lang.js has a closing script tag");

// The parameters: data-base, spaces around the tags, the cookie that data-cookie names or none, and a script that lacks a required one.
const pick = (dataset, ranges, cookie) =>
	run(dataset, ranges, cookie).join(" ");
for (const [dataset, ranges, cookie, want] of [
	[
		{ languages: "  en\n  zh-Hans ", base: "/l10n/" },
		["zh"],
		"",
		"zh-Hans /l10n/zh-Hans.json",
	],
	[
		{ ...params, cookie: "site-lang" },
		["ja"],
		"lang=de; site-lang=zh-Hant",
		"zh-Hant locales/zh-Hant.json",
	],
	[
		{ ...params, cookie: undefined },
		["ja"],
		"lang=zh-Hant",
		"ja locales/ja.json",
	],
	[params, ["ja"], "lang=zh-Hant=x", "ja locales/ja.json"],
]) {
	const got = pick(dataset, ranges, cookie);
	if (got !== want) fail(`${JSON.stringify(dataset)} ${cookie}: got ${got}`);
}
for (const dataset of [{}, { languages: " ", base: "" }, { languages: "en" }]) {
	try {
		run(dataset, ["en"], "");
		fail(`${JSON.stringify(dataset)}: ran without a required parameter`);
	} catch (err) {
		if (!err.message.includes("data-languages and a data-base")) {
			fail(`${JSON.stringify(dataset)}: ${err.message}`);
		}
	}
}

console.log(
	`${failed ? "failed" : "passed"}: ${cases.length} cases and the parameters`,
);
process.exit(failed ? 1 : 0);
