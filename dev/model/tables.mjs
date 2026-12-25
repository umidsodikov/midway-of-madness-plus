// The small learned tables the app ships with: gold per round, reward choices, skill orders. usage: node tables.mjs <lean folder> <out folder>
import fs from "node:fs"; import path from "node:path"; import {MIN_DIFF} from "./min-diff.mjs";
const [lean, out] = process.argv.slice(2), T = JSON.parse(fs.readFileSync(path.join(lean, "summary.json")));
const q = (h, p) => { const k = Object.keys(h).map(Number).sort((a, b) => a - b), n = k.reduce((s, x) => s + h[x], 0); let c = 0; for (const x of k) { c += h[x]; if (c >= p * n) return x; } return 0; };
// gold: item value players really held at the end of each round [p10, p25, p50, p75] and all gold gained so far (net worth), by difficulty. Difficulties the training leaves out get the numbers of the easiest one it uses (within 5% of their own), but keep their number of rounds: 1 to 3 have one less
const eco = {inv: {}, nw: {}, hero: {}};
for (let d = 1; d <= 8; d++) for (const t of ["inv", "nw"]) eco[t][d] = Array.from({length: 16}, (_, r) => { if (d <= 3 && r > 13) return null; const h = T.econ[`${t}|${Math.max(d, MIN_DIFF)}|${r}`]; return h ? [.1, .25, .5, .75].map(p => q(h, p)) : null; });
// a hero against all heroes at the last shop: factor on the table above
const all = {}; for (const k in T.econ) if (k.startsWith("hinv|")) { const [, h, d, r] = k.split("|"); if (r !== "13") continue; const a = all[d] ||= {}; for (const x in T.econ[k]) a[x] = (a[x] || 0) + T.econ[k][x]; }
for (const k in T.econ) if (k.startsWith("hinv|")) { const [, h, d, r] = k.split("|"); if (r === "13" && d === "5") eco.hero[h] = +(q(T.econ[k], .25) / q(all[d], .25)).toFixed(3); }
fs.writeFileSync(path.join(out, "economy.json"), JSON.stringify(eco));
// rewards: win points of an option against everyone at the same NPC, round, difficulty and hero; shrunk by 400 runs
const cell = {}; for (const k in T.dlg) { const [npc, r, d, h, o] = k.split("|"); const c = cell[[npc, r, d, h].join("|")] ||= {n: 0, w: 0, o: []}; const [n, w] = T.dlg[k]; c.n += n; c.w += w; c.o.push([o, n, w]); }
const cellAll = {}; for (const k in cell) { const [npc, r, d] = k.split("|"); const c = cellAll[[npc, r, d].join("|")] ||= {n: 0, w: 0}; c.n += cell[k].n; c.w += cell[k].w; }
const acc = {}, hacc = {}; for (const k in cell) { const [npc, , , h] = k.split("|"), c = cell[k], [a, r, d] = k.split("|"), m = cellAll[[a, r, d].join("|")], p = (c.w + 200 * m.w / m.n) / (c.n + 200);
  for (const [o, n, w] of c.o) { const e = (acc[npc] ||= {})[o] ||= [0, 0]; e[0] += n; e[1] += w - n * p; const f = ((hacc[npc] ||= {})[o] ||= {})[h] ||= [0, 0]; f[0] += n; f[1] += w - n * p; } }
const rew = {}; for (const npc in acc) { rew[npc] = {}; for (const o in acc[npc]) { const [n, s] = acc[npc][o]; if (n < 100) continue; const g = s / (n + 400), H = {}; for (const h in hacc[npc][o]) { const [m, x] = hacc[npc][o][h]; if (m >= 150) H[h] = +(100 * (g + (x - m * g) / (m + 1500))).toFixed(1); } rew[npc][o] = {n, v: +(100 * g).toFixed(1), h: o.startsWith("relic:") ? undefined : H}; } }
fs.writeFileSync(path.join(out, "rewards.json"), JSON.stringify(rew));
// skills: the order of the first 10 points that won most among the ones people use
const by = {}; for (const k in T.skill) { const [h, o] = k.split("|"); (by[h] ||= []).push([o, ...T.skill[k]]); }
const sk = {}; for (const h in by) { const L = by[h], n = L.reduce((s, x) => s + x[1], 0), p = L.reduce((s, x) => s + x[2], 0) / n; const best = L.filter(x => x[1] >= Math.max(40, n * .004)).map(x => [x[0], x[1], (x[2] - x[1] * p) / (x[1] + 300)]).sort((a, b) => b[2] - a[2])[0] || L.sort((a, b) => b[1] - a[1])[0]; sk[h] = {o: best[0].split(","), n: best[1], v: +(100 * best[2]).toFixed(1)}; }
fs.writeFileSync(path.join(out, "skills.json"), JSON.stringify(sk));
if (process.argv[4]) { for (const npc in rew) console.log(npc, Object.entries(rew[npc]).filter(([o]) => !o.startsWith("relic")).map(([o, x]) => `${o} ${x.v} (${x.n})`).join(", "), "relics:", Object.entries(rew[npc]).filter(([o]) => o.startsWith("relic")).sort((a, b) => b[1].v - a[1].v).slice(0, 6).map(([o, x]) => o.slice(6) + " " + x.v).join(", "));
  for (const h in sk) console.log(h.slice(14), sk[h].n, sk[h].v, sk[h].o.map(x => x.replace(h.slice(14) + "_", "").replace("_dc", "")).join(" "));
  for (const k in T.econ) if (/^rew\|/.test(k) && /\|5$/.test(k)) console.log(k, q(T.econ[k], .1), q(T.econ[k], .5), q(T.econ[k], .9)); }
