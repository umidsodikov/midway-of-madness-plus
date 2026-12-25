// Raw DC Build Brain files -> small files for the model (one line per run) and one summary (gold per round, rewards, skills).
// usage: node dcb-lean.mjs <raw folder> <lean folder> <items.json> [item_ids.json: number -> name, to know in which round a souvenir or augment came]
import fs from "node:fs"; import path from "node:path"; import zlib from "node:zlib"; import os from "node:os";
import {Worker, isMainThread, parentPort, workerData} from "node:worker_threads"; import {fileURLToPath} from "node:url"; import {counts} from "./min-diff.mjs";
const AUG = "item_dark_carnival_affix_", REL = "item_dark_carnival_relic_", cut = (n, p) => n && n.startsWith(p) ? n.slice(p.length) : n;
const add = (o, k, v) => { const e = o[k] || (o[k] = [0, 0]); e[0]++; e[1] += v; };
function* lines(b) { for (let i = 0; i < b.length;) { let e = b.indexOf(10, i); if (e < 0) e = b.length; if (e > i) yield b.toString("utf8", i, e); i = e + 1; } }
const hist = (o, k, x) => { const h = o[k] || (o[k] = {}); const b = Math.round(x / 250) * 250; h[b] = (h[b] || 0) + 1; };
if (!isMainThread) {
  const {files, raw, lean, itemsFile, idsFile} = workerData, ID = idsFile ? JSON.parse(fs.readFileSync(idsFile)) : {}, nm = x => ID[x] || ID[Math.floor(x / 2)] || "", IT = Object.fromEntries(JSON.parse(fs.readFileSync(itemsFile)).map(i => [i.id, i]));
  const big = id => IT[id] && IT[id].recipe && IT[id].cost >= 2000, S = {econ: {}, dlg: {}, skill: {}, fin: {}, when: {}, base: {}, use: {}, runs: 0, ids: []};
  for (const f of files) {
    const out = [];
    for (const l of lines(zlib.gunzipSync(fs.readFileSync(path.join(raw, f)), {maxOutputLength: 2 ** 32}))) {
      if (!l) continue; let r; try { r = JSON.parse(l); } catch { continue; }
      if (r.difficulty == null || r.match_id == null || (r.players || []).length !== 4) continue;
      const win = r.winner === 2, w = win ? 1 : 0, d = Math.min(r.difficulty, 8), P = [];
      for (const p of r.players) {
        const F = p.final || {}, i = {}, a = {}; let c = 0;
        for (const it of F.items || []) { const n = it.item; if (!n || n.startsWith(REL) || n === "item_dark_carnival_souvenir_activator") continue;
          const s = (it.sockets || []).filter(x => x.augment).map(x => [cut(x.augment, AUG), x.level || 1]); i[n] = (i[n] || []).concat(s); s.forEach(([k, v]) => a[k] = (a[k] || 0) + 1);
          if (big(n) && it.slot < 9) c++; }
        const nw = [], have = {}, R = p.rounds || {}, mid = {};
        for (const k of [8, 12]) if (R[k]) mid[k] = [R[k].lives_left, R[k].items.filter(x => x.slot < 9 && !x.item.includes("dark_carnival")).map(x => x.item)];   // bag in the middle of the run
        for (let k = 0; k <= 15; k++) { const q = R[k]; if (!q) { nw.push(null); continue; } nw.push([q.net_worth, q.gold, q.items.filter(x => x.slot < 9 && big(x.item)).length, q.items.reduce((t, x) => t + (x.slot < 9 && IT[x.item] ? IT[x.item].cost : 0), 0)]);
          q.items.forEach(x => { if (big(x.item) && have[x.item] == null) have[x.item] = k; }); }
        // when each souvenir came (from an event character or the shop), and augments bought as scrolls: [augment, round]
        const rel = {}, sa = []; for (const g of p.dialogs || []) { const q = g.picked || {}; if ((q.item || "").startsWith(REL)) rel[cut(q.item, REL)] ??= g.round; if ((q.option || "").startsWith(AUG)) sa.push([cut(q.option, AUG), g.round]); }
        for (const s of p.shop || []) { for (const [x] of s.scrolls_bought || []) { const n = nm(x); if (n.startsWith(AUG)) sa.push([cut(n, AUG), s.round]); } for (const x of [...(s.bought || []), ...(s.lto_bought || [])]) { const n = nm(x); if (n.startsWith(REL)) rel[cut(n, REL)] ??= s.round; } }
        const sr = {}; for (const x of F.relics || []) if (x.relic) sr[cut(x.relic, REL)] = rel[cut(x.relic, REL)] ?? 99;
        P.push({h: p.hero, sr, sa, i, s: (F.relics || []).filter(x => x.relic).map(x => cut(x.relic, REL)), a, nu: Object.keys(p.upgrades || {}).length, nw, mid, sc: !!F.scepter, lb: F.lives_bought || 0, rr: F.shop_rolls || 0});
      }
      out.push(JSON.stringify({id: r.match_id, diff: r.difficulty, win, mr: r.max_round, dur: r.duration || 0, p: P}));
      if (!counts(r.difficulty)) continue;   // kept in the small files, but nothing is learned from it
      if (S.ids.length < 0) S.ids.push(r.match_id);
      S.runs++; add(S.base, d + "|" + r.max_round, w);
      r.players.forEach((p, n) => { const q = P[n], F = p.final || {};
        q.nw.forEach((v, k) => { if (!v) return; const e = `${d}|${k}`; hist(S.econ, "nw|" + e, v[0]); hist(S.econ, "inv|" + e, v[3]); hist(S.econ, "g|" + e, v[1]); if (win) { hist(S.econ, "winv|" + e, v[3]); hist(S.econ, `hinv|${q.h}|${Math.min(d, 6)}|${k}`, v[3]); } add(S.fin, `${d}|${k}|${w}|${v[2]}`, w); });
        for (const g of p.dialogs || []) { const o = (g.offered || []).map(x => x.option).sort(), pk = g.picked && g.picked.option; if (!pk) continue;
          const lab = x => x.item && x.item.startsWith(REL) ? "" : x.option; add(S.dlg, [g.npc, g.round, d, q.h, lab(g.picked) || "relic:" + cut(g.picked.item, REL)].join("|"), w);
          if (g.picked.reward) hist(S.econ, `rew|${g.npc}|${pk}|${g.round}|${d}`, g.picked.reward); add(S.use, `${g.npc}|${o.filter(x => !x.startsWith(REL)).join(",")}`, w); }
        const so = (p.skill_order || []).filter(x => x !== "special_bonus_attributes").slice(0, 10); if (so.length === 10) add(S.skill, q.h + "|" + so.join(","), w); });
    }
    fs.writeFileSync(path.join(lean, f), zlib.gzipSync(out.join("\n") + "\n", {level: 3}));
  }
  parentPort.postMessage(S);
} else {
  const [raw, lean, itemsFile, idsFile] = process.argv.slice(2); fs.mkdirSync(lean, {recursive: true});
  const files = fs.readdirSync(raw).filter(f => f.endsWith(".jsonl.gz")).map(f => [f, fs.statSync(path.join(raw, f)).size]).sort((a, b) => b[1] - a[1]);
  const N = Math.max(2, Math.min(12, os.cpus().length - 4)), B = Array.from({length: N}, () => ({s: 0, f: []}));
  files.forEach(([f, s]) => { const b = B.reduce((x, y) => x.s <= y.s ? x : y); b.s += s; b.f.push(f); });
  const T = {econ: {}, dlg: {}, skill: {}, fin: {}, base: {}, use: {}, runs: 0}; const t0 = Date.now();
  await Promise.all(B.map(b => new Promise((ok, no) => { const w = new Worker(fileURLToPath(import.meta.url), {workerData: {files: b.f, raw, lean, itemsFile, idsFile}, resourceLimits: {maxOldGenerationSizeMb: 4096}});
    w.on("message", S => { T.runs += S.runs; for (const k in S.econ) { const h = T.econ[k] || (T.econ[k] = {}); for (const x in S.econ[k]) h[x] = (h[x] || 0) + S.econ[k][x]; }
      for (const t of ["dlg", "skill", "fin", "base", "use"]) for (const k in S[t]) { const e = T[t][k] || (T[t][k] = [0, 0]); e[0] += S[t][k][0]; e[1] += S[t][k][1]; } }); w.on("error", no); w.on("exit", ok); })));
  for (const k in T.skill) if (T.skill[k][0] < 20) delete T.skill[k];
  fs.writeFileSync(path.join(lean, "summary.json"), JSON.stringify(T)); console.log(T.runs, "runs (with repeats)", ((Date.now() - t0) / 1000).toFixed(0) + "s");
}
