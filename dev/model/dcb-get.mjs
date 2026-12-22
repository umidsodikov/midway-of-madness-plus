// Downloads DC Build Brain's public replay sample (github.com/madonchik123/dc-build-brain, release "dc-brain-rows"):
// parsed event runs, wins and losses. Every file is checked against GitHub's sha256. usage: node dcb-get.mjs <folder> [text file with names to skip]
import fs from "node:fs"; import path from "node:path"; import crypto from "node:crypto";
const REPO = "madonchik123/dc-build-brain", dir = process.argv[2]; fs.mkdirSync(dir, {recursive: true});
const H = {"User-Agent": "midway-of-madness-plus"}, skip = new Set(process.argv[3] && fs.existsSync(process.argv[3]) ? fs.readFileSync(process.argv[3], "utf8").split("\n") : []);
if (process.env.GH_TOKEN) H.Authorization = "Bearer " + process.env.GH_TOKEN;
const api = async u => { const r = await fetch(u, {headers: {...H, Accept: "application/vnd.github+json"}}); if (!r.ok) throw new Error(`${r.status} ${u}`); return r.json(); };
const rel = await api(`https://api.github.com/repos/${REPO}/releases/tags/dc-brain-rows`), all = [];
for (let p = 1; ; p++) { const a = await api(`https://api.github.com/repos/${REPO}/releases/${rel.id}/assets?per_page=100&page=${p}`); all.push(...a); if (a.length < 100) break; }
const todo = all.filter(a => /^rows-.*\.jsonl\.gz$/.test(a.name) && !skip.has(a.name) && !fs.existsSync(path.join(dir, a.name))).sort((a, b) => b.size - a.size);
console.log(`${all.length} files listed, ${todo.length} new, ${(todo.reduce((s, a) => s + a.size, 0) / 1e6).toFixed(0)} MB`);
let n = 0, bad = 0;
async function one(a) {
  try {
    const r = await fetch(a.browser_download_url, {headers: {"User-Agent": H["User-Agent"]}}); if (!r.ok) throw new Error("status " + r.status);
    const b = Buffer.from(await r.arrayBuffer()), dg = (a.digest || "").replace("sha256:", "");
    if (dg && crypto.createHash("sha256").update(b).digest("hex") !== dg) throw new Error("digest mismatch");
    const dst = path.join(dir, a.name); fs.writeFileSync(dst + ".part", b); fs.renameSync(dst + ".part", dst); n++;
  } catch (e) { bad++; console.log("skipped", a.name, e.message); }
}
await Promise.all(Array.from({length: 8}, async () => { while (todo.length) await one(todo.shift()); }));
console.log(`done: ${n} new, ${bad} skipped`);
