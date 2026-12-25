// How likely an item still shows up in the shop from each round on (with and without one of its parts in hand), what a life is
// worth, and what each augment tier is worth. usage: node dcb-shop.mjs <raw folder> <items.json> <out folder> [share of files]
import fs from "node:fs"; import path from "node:path"; import zlib from "node:zlib"; import os from "node:os";
import {Worker, isMainThread, parentPort, workerData} from "node:worker_threads"; import {fileURLToPath} from "node:url"; import {counts} from "./min-diff.mjs";
function* lines(b) { for (let i = 0; i < b.length;) { let e = b.indexOf(10, i); if (e < 0) e = b.length; if (e > i) yield b.toString("utf8", i, e); i = e + 1; } }
const add = (o, k, n, w) => { const e = o[k] || (o[k] = [0, 0]); e[0] += n; e[1] += w; };
if (!isMainThread) {
  const {files, raw, itemsFile, ids} = workerData, IT = Object.fromEntries(JSON.parse(fs.readFileSync(itemsFile)).map(i => [i.id, i])), S = {offer: {}, life: {}, tier: {}, rolls: {}};
  const parts = Object.fromEntries(Object.values(IT).filter(i => i.recipe).map(i => [i.id, new Set(i.recipe.variants.flat())])), name = {...ids}, all = Object.keys(parts);
  const rows = []; for (const f of files) for (const l of lines(zlib.gunzipSync(fs.readFileSync(path.join(raw, f)), {maxOutputLength: 2 ** 32}))) { let r; try { r = JSON.parse(l); } catch { continue; }
    if (!counts(r.difficulty) || (r.players || []).length !== 4) continue; for (const [n, id] of r.id_pairs || []) name[n] = id; const d = Math.min(r.difficulty, 8), w = r.winner === 2 ? 1 : 0;
    for (const p of r.players) { for (const k of [3, 6, 9, 12]) if (p.rounds[k]) add(S.life, `${d}|${k}|${p.rounds[k].lives_left}`, 1, w);
      for (const it of (p.final || {}).items || []) for (const s of it.sockets || []) if (s.augment) { const a = s.augment.slice(25), t = /^item_|^support|_level$/.test(a) ? a.replace(/^.*_level$/, "ability_level") : /^relic/.test(a) ? "relic" : /^eldr/.test(a) ? "eldritch" : /^event/.test(a) ? "event" : "ability"; if (r.max_round >= 14) add(S.tier, `${d}|${t}|${s.level}`, 1, w); }
      if (r.max_round >= 13 && Math.random() < .35) rows.push([p.shop, p.rounds]); } }
  for (const [shop, R] of rows) { const last = {}; for (const s of shop) { for (const n of [...s.offered, ...s.lto_offered]) { const id = name[n]; if (id && parts[id]) last[id] = Math.max(last[id] || 0, s.round); } add(S.rolls, s.round, 1, s.rerolls); }
    const have = {}; for (let r = 1; r <= 13; r++) { const q = R[r - 1]; const own = new Set((q ? q.items : []).map(x => x.item)); for (const id of all) { if (own.has(id)) have[id] = 1; if (have[id]) continue; let o = 0; for (const p of parts[id]) if (own.has(p)) { o = 1; break; } add(S.offer, `${id}|${r}|${o}`, 1, last[id] >= r ? 1 : 0); } } }
  parentPort.postMessage(S);
} else {
  const [raw, itemsFile, out, share] = process.argv.slice(2); let files = fs.readdirSync(raw).filter(f => f.endsWith(".jsonl.gz")).map(f => [f, fs.statSync(path.join(raw, f)).size]).sort((a, b) => b[1] - a[1]); files = files.filter((_, i) => i % Math.round(1 / (share || .34)) === 1);
  const N = 11, B = Array.from({length: N}, () => ({s: 0, f: []})); files.forEach(([f, s]) => { const b = B.reduce((x, y) => x.s <= y.s ? x : y); b.s += s; b.f.push(f); }); const ids = JSON.parse(fs.readFileSync(path.join(path.dirname(itemsFile), "dota_ids.json"))).items, T = {offer: {}, life: {}, tier: {}, rolls: {}};
  await Promise.all(B.map(b => new Promise((ok, no) => { const w = new Worker(fileURLToPath(import.meta.url), {workerData: {files: b.f, raw, itemsFile, ids}, resourceLimits: {maxOldGenerationSizeMb: 5000}}); w.on("message", S => { for (const t in S) for (const k in S[t]) add(T[t], k, ...S[t][k]); }); w.on("error", no); w.on("exit", ok); })));
  const o = {}; for (const k in T.offer) { const [id, r, h] = k.split("|"), [n, w] = T.offer[k]; ((o[id] ||= [Array(14).fill(0), Array(14).fill(0)])[h])[r] = n >= 50 ? +(w / n).toFixed(3) : 0; }
  fs.writeFileSync(path.join(out, "offers.json"), JSON.stringify(o));
  const life = {}; for (const r of [3, 6, 9, 12]) { life[r] = {}; for (let l = 0; l <= 4; l++) { let s = 0, n = 0; for (let d = 4; d <= 8; d++) { const a = T.life[`${d}|${r}|${l}`], b = T.life[`${d}|${r}|1`]; if (a && b && a[0] > 200) { s += a[1] - a[0] * b[1] / b[0]; n += a[0]; } } if (n) life[r][l] = +(100 * s / n).toFixed(1); } } console.log("lives, win points against having 1 left", JSON.stringify(life));
  for (const t of [...new Set(Object.keys(T.tier).map(k => k.split("|")[1]))]) { let o = t; for (let l = 1; l <= 4; l++) { let s = 0, n = 0; for (let d = 3; d <= 8; d++) { const a = T.tier[`${d}|${t}|${l}`], b = T.tier[`${d}|ability|1`]; if (a && b) { s += a[1] - a[0] * b[1] / b[0]; n += a[0]; } } o += `  L${l} ${n ? (100 * s / n).toFixed(1) : "-"} (${n})`; } console.log(o); }
  for (const id of ["item_dc_arcanists_armor", "item_greater_crit", "item_satanic", "item_dc_ballista", "item_sange", "item_ultimate_scepter", "item_dc_apex", "item_power_treads"]) console.log(id, "no part", o[id][0].slice(1).join(" "), "| part", o[id][1].slice(1).join(" "));
  console.log("rolls so far", Object.entries(T.rolls).map(([r, v]) => r + ":" + (v[1] / v[0]).toFixed(1)).join(" "));
}
