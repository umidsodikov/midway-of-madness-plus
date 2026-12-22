// Daily data check (run by .github/workflows/daily-update.yml). By hand, from the main folder: node tools/update-data.mjs
// Downloads the event data the app uses from the Midway of Madness wiki, checks each file looks right,
// keeps a checked copy in data/ (the app falls back to it when the wiki is down) and writes data/checked.json.
import { writeFileSync, mkdirSync } from "node:fs";

const BASE = "https://midway-of-madness-wiki.pages.dev/data/";
const arr = (min) => (j) => Array.isArray(j) && j.length >= min && j.every((x) => x && typeof x.id === "string") ? j.length : 0;
const hasHeroes = (j) => j && typeof j === "object" && j.heroes && Object.keys(j.heroes).length >= 10 ? Object.keys(j.heroes).length : 0;
const FILES = {
  "items.json": arr(100),
  "souvenirs.json": arr(20),
  "affixes.json": arr(100),
  "item_winrates.json": hasHeroes,
  "winrates.json": hasHeroes,
  "icons_manifest.json": (j) => j && j.items && Object.keys(j.items).length >= 100 ? Object.keys(j.items).length : 0,
};

mkdirSync("data", { recursive: true });
const counts = {}, failed = [];
for (const [f, check] of Object.entries(FILES)) {
  try {
    const r = await fetch(BASE + f, { headers: { "User-Agent": "midway-of-madness-plus-daily-check" } });
    if (!r.ok) throw new Error("HTTP " + r.status);
    const text = await r.text();
    const n = check(JSON.parse(text));
    if (!n) throw new Error("unexpected content");
    writeFileSync("data/" + f, text);
    counts[f] = n;
    console.log(`ok   ${f}: ${n}`);
  } catch (e) {
    failed.push(f);
    console.log(`FAIL ${f}: ${e.message} (keeping the last checked copy)`);
  }
}
const now = new Date();
writeFileSync("data/checked.json", JSON.stringify({ date: now.toISOString().slice(0, 10), time: now.toISOString(), source: BASE, counts, failed }, null, 1) + "\n");
if (failed.length === Object.keys(FILES).length) process.exit(1);
