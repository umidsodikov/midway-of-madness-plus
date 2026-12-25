// How often an item stands in the shop of one round, for the make-believe runs (src/core/examples/follow.rs): by hero, round and
// whether a part of it is in hand. usage: node shop-rate.mjs <raw folder> <items.json> <out file> [every nth file]
import fs from "node:fs"; import path from "node:path"; import zlib from "node:zlib"; import {Worker, isMainThread, parentPort, workerData} from "node:worker_threads"; import {fileURLToPath} from "node:url"; import {counts} from "./min-diff.mjs";
function* lines(b) { for (let i = 0; i < b.length;) { let e = b.indexOf(10, i); if (e < 0) e = b.length; if (e > i) yield b.toString("utf8", i, e); i = e + 1; } }
const add = (o, k, n, w) => { const e = o[k] || (o[k] = [0, 0]); e[0] += n; e[1] += w; };
if (!isMainThread) {
  const {files, raw, itemsFile, ids} = workerData, IT = JSON.parse(fs.readFileSync(itemsFile)), parts = {}; for (const i of IT) if (i.recipe && i.recipe.variants.length && i.recipe.variants[0].length) parts[i.id] = [...new Set(i.recipe.variants.flat())];
  const S = {rate: {}, hero: {}, n: {}, pinned: 0}, name = {...ids}, all = Object.keys(parts);
  for (const f of files) for (const l of lines(zlib.gunzipSync(fs.readFileSync(path.join(raw, f)), {maxOutputLength: 2 ** 32}))) { let r; try { r = JSON.parse(l); } catch { continue; } for (const [n, id] of r.id_pairs || []) name[n] = id; if (!counts(r.difficulty) || (r.players || []).length !== 4 || Math.random() > .5) continue;
    for (const p of r.players) { const seen = {}; for (const s of p.shop) { const o = seen[s.round] ||= {set: new Set(), rolls: 0}; for (const n of s.offered) if (parts[name[n]]) o.set.add(name[n]); o.rolls += s.rerolls || 0; }
      for (const k in seen) { const rd = +k; if (rd < 1 || rd > 13) continue; const q = p.rounds[rd - 1], own = new Set((q ? q.items : []).map(x => x.item)); add(S.n, rd, 1, seen[k].set.size); const g = Math.ceil(rd / 3); for (const id of all) { if (own.has(id)) continue; const h = parts[id].some(x => own.has(x)) ? 1 : 0, w = seen[k].set.has(id) ? 1 : 0; add(S.rate, `${id}|${g}|${h}`, 1, w); add(S.hero, `${p.hero}|${id}`, 1, w); } } } }
  parentPort.postMessage(S);
} else {
  const [raw, itemsFile, out, nth] = process.argv.slice(2), files = fs.readdirSync(raw).filter(f => f.endsWith(".jsonl.gz")).filter((_, i) => i % (+nth || 12) === 3), N = Math.min(10, files.length), T = {rate: {}, hero: {}, n: {}}, ids = JSON.parse(fs.readFileSync(path.join(path.dirname(itemsFile), "dota_ids.json"))).items;
  await Promise.all(Array.from({length: N}, (_, i) => new Promise((ok, no) => { const w = new Worker(fileURLToPath(import.meta.url), {workerData: {files: files.filter((_, k) => k % N === i), raw, itemsFile, ids}, resourceLimits: {maxOldGenerationSizeMb: 5000}}); w.on("message", S => { for (const t in T) for (const k in S[t]) add(T[t], k, ...S[t][k]); }); w.on("error", no); w.on("exit", ok); })));
  const rate = {}, tot = {}, hero = {}; for (const k in T.rate) { const [id, g, h] = k.split("|"); const [n, w] = T.rate[k]; ((rate[id] ||= [[0, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0]])[h])[g] = +(w / n).toFixed(4); const t = tot[id] ||= [0, 0]; t[0] += n; t[1] += w; }
  for (const k in T.hero) { const [h, id] = k.split("|"), [n, w] = T.hero[k]; if (n > 300 && tot[id][1]) (hero[h] ||= {})[id] = +(w / n / (tot[id][1] / tot[id][0])).toFixed(2); }
  fs.writeFileSync(out, JSON.stringify({rate, hero})); console.log("different columns per round", Object.entries(T.n).map(([r, v]) => `${r}:${(v[1] / v[0]).toFixed(1)}`).join(" "), "players", T.n[1]?.[0]);
  for (const id of ["item_satanic", "item_greater_crit", "item_power_treads", "item_dc_spell_prism", "item_ultimate_scepter", "item_arcane_boots", "item_phase_boots", "item_phylactery"]) console.log(id, JSON.stringify(rate[id]), "sniper", hero.npc_dota_hero_sniper?.[id], "oracle", hero.npc_dota_hero_oracle?.[id]);
}
