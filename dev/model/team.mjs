// Which teams win: ridge on every public run (also those lost early), one row per run. Features: heroes, heroes at easy/middle/hard, pairs.
// Controls: difficulty and how many upgrades the team has unlocked (stands in for experience).
// usage: node team.mjs <lean folder> <model file to add the result to> [--test only]
import fs from "node:fs"; import path from "node:path"; import zlib from "node:zlib"; import {MIN_DIFF, counts, shown} from "./min-diff.mjs";
const [lean, file] = process.argv.slice(2), fold = id => Number(BigInt(id) * 2654435761n % 1000003n % 4n);
const dict = new Map(), names = [], id = k => { let v = dict.get(k); if (v === undefined) { v = names.length; dict.set(k, v); names.push(k); } return v; };
const I = [], P = [0], Y = [], W = [], FO = [], G = [], seen = new Set(), rw = {}, held = {};   // rw: difficulty (8 = level 8 and up) -> [won, runs]. held: hero -> [players, {item: [players who ended the run with it, won]}]
for (const f of fs.readdirSync(lean).filter(f => f.endsWith(".jsonl.gz")).sort().reverse()) { const b = zlib.gunzipSync(fs.readFileSync(path.join(lean, f)));
  for (let a = 0; a < b.length;) { let e = b.indexOf(10, a); if (e < 0) e = b.length; const l = e > a ? b.toString("utf8", a, e) : ""; a = e + 1; if (!l) continue; const r = JSON.parse(l); if (!shown(r.diff) || seen.has(r.id) || r.p.length !== 4 || r.p.some(q => !q.h)) continue; seen.add(r.id);
    const n = rw[Math.min(r.diff, 8)] ||= [0, 0]; n[0] += r.win ? 1 : 0; n[1]++; if (!counts(r.diff)) continue;   // easier runs only count for the win rates shown
    for (const q of r.p) { const e = held[q.h] ||= [0, {}]; e[0]++; for (const i in q.i) { const x = e[1][i] ||= [0, 0]; x[0]++; x[1] += r.win ? 1 : 0; } }
    const d = r.diff, band = d <= 4 ? 0 : d === 5 ? 1 : 2, H = r.p.map(q => q.h).sort(), u = Math.min(12, r.p.reduce((s, q) => s + q.nu, 0) >> 3);
    I.push(id("cd" + Math.min(d, 10)), id("cu" + u), id(`cx${band}_${u}`)); for (let i = 0; i < 4; i++) { I.push(id("H" + H[i]), id(`B${band}|${H[i]}`)); for (let j = i + 1; j < 4; j++) I.push(id(`P${H[i]}|${H[j]}`)); }
    P.push(I.length); Y.push(r.win ? 1 : 0); W.push(0.5 + Math.min(Math.max(d, 1), 10)); FO.push(fold(r.id)); G.push(Math.min(d, 8) * 20 + u); } }
const nr = Y.length, F = names.length, pen = names.map(k => k[0] === "c" ? 3 : k[0] === "H" ? 30 : k[0] === "B" ? 300 : 1000);
function solve(use) { let sw = 0, sy = 0, n = 0; for (let i = 0; i < nr; i++) if (use(i)) { sw += W[i]; sy += W[i] * Y[i]; n++; } const mu = sy / sw, sc = n / sw, b = new Float64Array(F), g = new Float64Array(F), D = Float64Array.from(pen), s = new Float64Array(F), p = new Float64Array(F), A = new Float64Array(F);
  for (let i = 0; i < nr; i++) if (use(i)) for (let q = P[i]; q < P[i + 1]; q++) { g[I[q]] += W[i] * sc * (Y[i] - mu); D[I[q]] += W[i] * sc; } let rz = 0; for (let j = 0; j < F; j++) { p[j] = s[j] = g[j] / D[j]; rz += g[j] * s[j]; } const r0 = rz;
  for (let it = 0; it < 300 && rz > r0 * 1e-9; it++) { for (let j = 0; j < F; j++) A[j] = pen[j] * p[j]; for (let i = 0; i < nr; i++) if (use(i)) { let t = 0; for (let q = P[i]; q < P[i + 1]; q++) t += p[I[q]]; t *= W[i] * sc; for (let q = P[i]; q < P[i + 1]; q++) A[I[q]] += t; }
    let pa = 0; for (let j = 0; j < F; j++) pa += p[j] * A[j]; const al = rz / pa; let rn = 0; for (let j = 0; j < F; j++) { b[j] += al * p[j]; g[j] -= al * A[j]; s[j] = g[j] / D[j]; rn += g[j] * s[j]; } const be = rn / rz; rz = rn; for (let j = 0; j < F; j++) p[j] = s[j] + be * p[j]; } return b; }
// held-out test: teams ranked within the same difficulty and upgrade level
const t = solve(i => FO[i] !== 0), sc = i => { let s = 0; for (let q = P[i]; q < P[i + 1]; q++) if (names[I[q]][0] !== "c") s += t[I[q]]; return s; }, C = new Map(); for (let i = 0; i < nr; i++) if (FO[i] === 0) (C.get(G[i]) || C.set(G[i], []).get(G[i])).push([sc(i), Y[i]]);
let a = [0, 0], lo = [0, 0], hi = [0, 0]; for (const L of C.values()) { if (L.length < 50) continue; L.sort((x, y) => y[0] - x[0]); const n = Math.floor(L.length / 5); L.forEach(([, y], k) => { a[0]++; a[1] += y; if (k < n) { hi[0]++; hi[1] += y; } if (k >= L.length - n) { lo[0]++; lo[1] += y; } }); }
const pc = x => +(100 * x[1] / x[0]).toFixed(2); console.log(`teams, ${nr} runs (${Y.filter(y => !y).length} lost): top fifth won ${pc(hi)}%, bottom fifth ${pc(lo)}%, all ${pc(a)}%`);
const b = solve(() => true), cnt = new Int32Array(F); for (const j of I) cnt[j]++; const R = x => Math.round(x * 1000) / 10, T = {runs: nr, lost: Y.filter(y => !y).length, h: {}, b: {}, p: {}};
names.forEach((k, j) => { const [x, y] = k.slice(1).split("|"); if (k[0] === "H") T.h[x] = [R(b[j]), cnt[j]]; else if (k[0] === "B") (T.b[x] ||= {})[y] = R(b[j]); else if (k[0] === "P" && Math.abs(b[j]) >= 0.0005) T.p[k.slice(1)] = [R(b[j]), cnt[j]]; });
const m = JSON.parse(fs.readFileSync(file)); if (MIN_DIFF > 4) T.b[0] = T.b[1];   // the app looks up difficulty 1 to 4 under 0
m.team = T;
// the list "Late-game items that win": items at the end of the run by hero, [won %, share of players %]
m.late = Object.fromEntries(Object.entries(held).map(([h, [n, L]]) => [h, Object.fromEntries(Object.entries(L).filter(([, x]) => x[0] >= 100 && x[0] >= n * .02).map(([i, [k, w]]) => [i, [+(100 * w / k).toFixed(1), +(100 * k / n).toFixed(1)]]))]));
// share of all runs that were won, at each difficulty (8 = level 8 and up)
const won = Object.values(rw).reduce((s, e) => s + e[0], 0), all = Object.values(rw).reduce((s, e) => s + e[1], 0), wr = (w, n) => [+(100 * w / n).toFixed(1), n];
(m.rates ||= {}).runs = {all: wr(won, all), by_diff: Object.fromEntries(Object.entries(rw).map(([d, e]) => [d, wr(...e)]))};
(m.test ||= {}).team = +(pc(hi) - pc(lo)).toFixed(2); fs.writeFileSync(file, JSON.stringify(m)); console.log("team model added,", Object.keys(T.p).length, "pairs,", fs.statSync(file).size, "bytes");
