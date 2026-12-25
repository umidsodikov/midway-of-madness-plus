// Win model on DC Build Brain runs: weighted ridge on "beat the final boss", one row per player who reached the final round.
// Held-out test: players whose choices the model ranks in the top 20% (among the same hero and difficulty) - how often did they win?
// Variant v401 also learns from what players carried after rounds 8 and 12, in every run that got that far. That adds the runs that were lost
// before the final boss, and teaches what an item, a souvenir or an augment scroll is worth in the middle of a run. These rows share the item points with the final-round rows.
// usage: node fit.mjs <lean folder> <items.json> <variant v397|v40|v401> [--test | --out file.json] [--base old_fit.json]
import fs from "node:fs"; import path from "node:path"; import zlib from "node:zlib"; import os from "node:os";
import {Worker, isMainThread, parentPort, workerData} from "node:worker_threads"; import {fileURLToPath} from "node:url";
import {MIN_DIFF, counts, shown} from "./min-diff.mjs";
const REL = "item_dark_carnival_relic_", AUG = "item_dark_carnival_affix_";
export const fold = id => Number(BigInt(id) * 2654435761n % 1000003n % 4n);   // 4 parts by match id; part 0 is the held-out one
const EASY = 9;   // instead of the part: kept-aside runs of the easier difficulties, never learned from
if (!isMainThread) {
  const {files, lean, itemsFile} = workerData, mid = workerData.variant === "v401", variant = mid ? "v40" : workerData.variant, IT = Object.fromEntries(JSON.parse(fs.readFileSync(itemsFile)).map(i => [i.id, i]));
  const dict = new Map(), names = [], id = k => { let v = dict.get(k); if (v === undefined) { v = names.length; dict.set(k, v); names.push(k); } return v; };
  const idx = [], ptr = [0], y = [], w = [], fo = [], run = [], kd = [], wl = [], easy = [];   // easy: runs left out for their difficulty
  for (const f of files) for (const l of zlib.gunzipSync(fs.readFileSync(path.join(lean, f))).toString("utf8").split("\n")) { if (!l) continue; const r = JSON.parse(l), d = r.diff;
    if (r.p.length !== 4 || r.p.some(q => !q.h)) continue; const final = (r.mr || 0) >= (d <= 3 ? 14 : 15);
    if (!counts(d) && final) easy.push(+r.id);
    if (!counts(d) && !(shown(d) && final && fold(r.id) === 0)) continue;   // easier runs: only the kept-aside part, for the win rates shown in the app
    const band = d <= 4 ? 0 : d === 5 ? 1 : 2, fd = fold(r.id), learn = counts(d);
    if (mid && learn) for (const k of [8, 12]) if (r.mr >= k && r.p.every(q => q.mid[k] && q.nw[k])) for (const q of r.p) { const h = q.h, [lives, bag] = q.mid[k], its = [...new Set(bag)], big = its.filter(i => IT[i] && IT[i].recipe && IT[i].cost >= 2000), wealth = q.nw[k][0], wb = Math.min(14, Math.floor(wealth / 1500)), s = "cS" + k;
      const F = [`${s}h${h}`, `${s}d${Math.min(d, 8)}`, `${s}w${wb}`, `${s}x${band}_${wb}`, `${s}l${lives}`, `${s}n${big.length}`, `cb${h}_${band}`, `cu${Math.min(Math.floor(q.nu / 3), 8)}`];
      for (const x of r.p) if (x !== q) F.push(`m${x.h}`, `q${h}_${x.h}`); for (const i of its) F.push(`gitem|${i}`, `hitem|${h}|${i}`); for (const i of big) F.push(`bitem|${band}|${i}`);
      const sv = Object.keys(q.sr || {}).filter(x => q.sr[x] <= k), sa = new Set((q.sa || []).filter(x => x[1] <= k).map(x => x[0])); F.push(`${s}s${Math.min(9, sv.length)}`, `${s}t${Math.min(9, sa.size)}`);
      for (const x of sv) F.push(`gsouv|${x}`, `hsouv|${h}|${x}`); for (const x of sa) F.push(`gaug|${x}`, `haug|${h}|${x}`);
      for (const x of F) idx.push(id(x)); ptr.push(idx.length); y.push(r.win ? 1 : 0); w.push(0.5 * (0.5 + Math.min(Math.max(d, 1), 10))); fo.push(fd); run.push(+r.id); kd.push(k); wl.push(wealth); }
    if (!final) continue;
    for (const q of r.p) { const h = q.h, items = Object.keys(q.i), sv = [...new Set(q.s)].sort(), au = Object.keys(q.a); let na = 0; for (const k of au) if (!k.startsWith("eldritch")) na += q.a[k];
      const F = [`ch${h}`, `cd${Math.min(d, 8)}`, `ca${Math.min(na >> 2, 8)}`, `cs${sv.length}`, `ci${Math.min(items.length, 8)}`, `ct${Math.min(Math.floor(r.dur / 360), 12)}`, `cb${h}_${band}`, `cu${Math.min(Math.floor(q.nu / 3), 8)}`];
      for (const x of r.p) if (x !== q) F.push(`m${x.h}`, `q${h}_${x.h}`);
      let last = null; for (const v of q.nw) if (v) last = v; const wealth = last ? last[0] : 0, wb = Math.min(12, Math.floor(wealth / 3000));
      if (variant === "v40") F.push(`cw${wb}`, `cx${band}_${wb}`);
      for (const i of items) F.push(`gitem|${i}`, `hitem|${h}|${i}`);
      for (const s of sv) { F.push(`gsouv|${s}`, `hsouv|${h}|${s}`); if (au.some(k => k.startsWith("relic_" + s))) F.push(`gpair|${s}`); }
      for (const k of au) F.push(`gaug|${k}`, `haug|${h}|${k}`);
      if (variant === "v40") {
        for (const i of items) if (IT[i] && IT[i].recipe && IT[i].cost >= 2000) F.push(`bitem|${band}|${i}`);
        if (q.sc) F.push(`gitem|scepter_buff`, `hitem|${h}|scepter_buff`);
        for (const k of au) if (q.a[k] >= 2) F.push(`g2aug|${k}`);
        const lv = Object.values(q.i).flat().reduce((t, x) => t + (x[1] || 1) - 1, 0); F.push(`cl${Math.min(12, lv)}`);   // how many rarity steps their augments have
      }
      for (const k of F) idx.push(id(k)); ptr.push(idx.length); y.push(r.win ? 1 : 0); w.push(0.5 + Math.min(Math.max(d, 1), 10)); fo.push(learn ? fd : EASY); run.push(+r.id); kd.push(0); wl.push(wealth); }
  }
  const o = {names, idx: Int32Array.from(idx), ptr: Int32Array.from(ptr), y: Uint8Array.from(y), w: Float32Array.from(w), fo: Uint8Array.from(fo), run: Float64Array.from(run), kd: Uint8Array.from(kd), wl: Float32Array.from(wl), easy};
  parentPort.postMessage(o, [o.idx.buffer, o.ptr.buffer, o.y.buffer, o.w.buffer, o.fo.buffer, o.run.buffer, o.kd.buffer, o.wl.buffer]);
} else {
  const [lean, itemsFile, asked, ...rest] = process.argv.slice(2), variant = asked === "v401" ? "v40" : asked, opt = k => { const i = rest.indexOf(k); return i < 0 ? null : rest[i + 1] || true; };
  const t0 = Date.now(), say = (...a) => console.log(`[${((Date.now() - t0) / 1000).toFixed(0)}s]`, ...a);
  const files = fs.readdirSync(lean).filter(f => f.endsWith(".jsonl.gz")).sort().reverse(), N = Math.max(2, Math.min(7, os.cpus().length - 2)), B = Array.from({length: N}, () => []);
  files.map(f => [f, fs.statSync(path.join(lean, f)).size]).sort((a, b) => b[1] - a[1]).forEach(([f], i) => B[i % N].push(f));
  const parts = await Promise.all(B.map(b => new Promise((ok, no) => { const w = new Worker(fileURLToPath(import.meta.url), {workerData: {files: b, lean, variant: asked, itemsFile}, resourceLimits: {maxOldGenerationSizeMb: 6000}}); w.on("message", ok); w.on("error", no); })));
  // one matrix, every run once
  const dict = new Map(), names = [], maps = parts.map(p => Int32Array.from(p.names, k => { let v = dict.get(k); if (v === undefined) { v = names.length; dict.set(k, v); names.push(k); } return v; }));
  const seen = new Set(); let nr = 0, nz = 0; const take = parts.map(p => { const t = []; for (let i = 0; i < p.y.length; i += 4) { const key = p.run[i] * 16 + p.kd[i]; if (seen.has(key)) continue; seen.add(key); for (let j = i; j < i + 4; j++) { t.push(j); nz += p.ptr[j + 1] - p.ptr[j]; } } nr += t.length; return t; });
  const I = new Int32Array(nz), P = new Int32Array(nr + 1), Y = new Uint8Array(nr), W = new Float64Array(nr), FO = new Uint8Array(nr), KD = new Uint8Array(nr), WL = new Float32Array(nr); let r = 0, z = 0;
  parts.forEach((p, k) => { const m = maps[k]; for (const j of take[k]) { for (let q = p.ptr[j]; q < p.ptr[j + 1]; q++) I[z++] = m[p.idx[q]]; Y[r] = p.y[j]; W[r] = p.w[j]; FO[r] = p.fo[j]; KD[r] = p.kd[j]; WL[r] = p.wl[j]; P[++r] = z; } });
  let nf = 0; for (let i = 0; i < nr; i++) if (!KD[i] && FO[i] !== EASY) nf++; const easy = new Set(parts.flatMap(p => p.easy)).size; say(`${nf / 4} runs at the final round (${easy} more left out: difficulty under ${MIN_DIFF}), ${nr} rows, ${names.length} features`);
  const pen = Float64Array.from(names, k => k[0] === "c" ? 3 : k[0] === "m" || k[0] === "q" ? 20 : k[0] === "b" || k.startsWith("g2") ? 400 : variant === "v40" && k[0] === "h" ? 220 : 160);
  function solve(use) {   // conjugate gradient on (X'WX + pen) b = X'W(y - mean)
    let sw = 0, sy = 0, n = 0; for (let i = 0; i < nr; i++) if (use(i)) { sw += W[i]; sy += W[i] * Y[i]; n++; } const mu = sy / sw, sc = n / sw, F = names.length;
    const b = new Float64Array(F), g = new Float64Array(F), D = Float64Array.from(pen), U = new Uint8Array(nr);
    for (let i = 0; i < nr; i++) if (use(i)) { U[i] = 1; const v = W[i] * sc, e = v * (Y[i] - mu); for (let q = P[i]; q < P[i + 1]; q++) { g[I[q]] += e; D[I[q]] += v; } }
    const s = new Float64Array(F), p = new Float64Array(F), Ap = new Float64Array(F); let rz = 0; for (let j = 0; j < F; j++) { p[j] = s[j] = g[j] / D[j]; rz += g[j] * s[j]; } const r0 = rz;
    let it = 0; for (; it < 120; it++) { for (let j = 0; j < F; j++) Ap[j] = pen[j] * p[j];
      for (let i = 0; i < nr; i++) if (U[i]) { let t = 0; const a = P[i], e = P[i + 1]; for (let q = a; q < e; q++) t += p[I[q]]; t *= W[i] * sc; for (let q = a; q < e; q++) Ap[I[q]] += t; }
      let pAp = 0; for (let j = 0; j < F; j++) pAp += p[j] * Ap[j]; const al = rz / pAp; let rn = 0; for (let j = 0; j < F; j++) { b[j] += al * p[j]; g[j] -= al * Ap[j]; s[j] = g[j] / D[j]; rn += g[j] * s[j]; }
      const be = rn / rz; rz = rn; if (rn < r0 * 1e-9) break; for (let j = 0; j < F; j++) p[j] = s[j] + be * p[j]; }
    say(`fit on ${n} players, ${it} steps`); return b;
  }
  const isChoice = names.map(k => /^(g|h|b)/.test(k)), heroOf = Int32Array.from({length: nr}, (_, i) => I[P[i]]), diffOf = Int32Array.from({length: nr}, (_, i) => I[P[i] + 1]);
  const itemCost = Object.fromEntries(JSON.parse(fs.readFileSync(itemsFile)).map(i => [i.id, i.cost || 0]));
  function report(label, score, byWealth, kind = 0, keep = null, part = 0) {   // keep: an object that gets the win rates, {all: [won %, players], top: [...]}, for each difficulty too   // top fifth within the same hero and difficulty (and the same wealth fifth of that group)
    const G = new Map(); for (let i = 0; i < nr; i++) if (FO[i] === part && KD[i] === kind) { const k = heroOf[i] * 1e6 + diffOf[i]; (G.get(k) || G.set(k, []).get(k)).push(i); }
    const by = {}; let n = 0, w = 0, a = 0, aw = 0, lo = 0, lw = 0, hn = 0, hw = 0, ha = 0, haw = 0; for (let L of G.values()) { const cells = []; if (byWealth) { L.sort((x, y) => WL[x] - WL[y]); const c = Math.ceil(L.length / 5); for (let k = 0; k < L.length; k += c) cells.push(L.slice(k, k + c)); } else cells.push(L);
      for (const C of cells) { if (C.length < 10) continue; C.sort((x, y) => score[y] - score[x]); const t = Math.round(C.length / 5); C.forEach((i, k) => { a++; aw += Y[i]; const e = by[names[diffOf[i]].replace(/^.*d/, "")] ||= [0, 0, 0, 0]; e[0]++; e[1] += Y[i]; if (k < t) { e[2]++; e[3] += Y[i]; } ha += W[i]; haw += W[i] * Y[i]; if (k < t) { n++; w += Y[i]; hn += W[i]; hw += W[i] * Y[i]; } if (k >= C.length - t) { lo++; lw += Y[i]; } }); } }
    say(`${label}${byWealth ? " at equal wealth" : ""}: top 20% win ${(100 * w / n).toFixed(1)}%, bottom 20% ${(100 * lw / lo).toFixed(1)}%, all ${(100 * aw / a).toFixed(1)}% (${n} of ${a} players); hard runs counted more: ${(100 * hw / hn).toFixed(1)}% against ${(100 * haw / ha).toFixed(1)}%`);
    if (keep) { const r = (y, m) => [+(100 * y / m).toFixed(1), m], o = (m, y, tm, ty) => ({all: r(y, m), top: r(ty, tm)}); Object.assign(keep, o(a, aw, n, w)); if (!kind) keep.by_diff = Object.fromEntries(Object.entries(by).filter(([, e]) => e[2] >= 200).map(([d, e]) => [d, o(...e)])); }
    return +(100 * (w / n - aw / a)).toFixed(2);
  }
  const scoreOf = val => { const s = new Float64Array(nr); for (let i = 0; i < nr; i++) if (FO[i] === 0 || FO[i] === EASY) { let t = 0; for (let q = P[i]; q < P[i + 1]; q++) t += val[I[q]]; s[i] = t; } return s; };
  const lam = b => { if (variant !== "v40") return 0; const xs = [], ys = []; for (let k = 4; k <= 10; k++) { const v = dict.get("cw" + k); if (v !== undefined) { xs.push(k * 3); ys.push(b[v]); } } const mx = xs.reduce((a, c) => a + c, 0) / xs.length, my = ys.reduce((a, c) => a + c, 0) / ys.length; return xs.reduce((a, x, i) => a + (x - mx) * (ys[i] - my), 0) / xs.reduce((a, x) => a + (x - mx) ** 2, 0); };
  // The mid-run rows move all item points up by the same amount (what is left goes into the "number of items" groups). The program's hand-set
  // numbers (core/src/tune.rs) expect the average finished item at ITEM_MEAN, so the level is put back; the order of items doesn't change.
  const ITEM_MEAN = 1.8;
  function level(b) { if (asked !== "v401") return b; let s = 0, n = 0; const big = Object.fromEntries(JSON.parse(fs.readFileSync(itemsFile)).map(i => [i.id, i.recipe && i.cost >= 2000]));
    const cnt = new Int32Array(names.length); for (let i = 0; i < nr; i++) if (!KD[i] && FO[i] !== EASY) for (let q = P[i]; q < P[i + 1]; q++) cnt[I[q]]++;
    names.forEach((k, j) => { const a = k.split("|"); if (a[0] === "hitem" && big[a[2]]) { s += cnt[j] * (b[j] + b[dict.get("gitem|" + a[2])]); n += cnt[j]; } });
    const c = s / n - ITEM_MEAN / 100; say(`items ${(100 * c).toFixed(2)} points down to the usual level`); return Float64Array.from(b, (x, j) => names[j].startsWith("gitem|") ? x - c : x); }
  const rates = {};   // win rates behind these tests, shown in the app: players at equal wealth, and the fifth whose choices rate best
  const lift = {};   // how many more in 100 the best-rated fifth wins than everyone, on the runs kept aside (saved in the model file)
  if (opt("--test")) {
    const b = level(solve(i => FO[i] !== 0 && FO[i] !== EASY)), l = lam(b); if (l) say(`1,000 gold more is worth ${(100 * l).toFixed(2)} win points`);
    const val = Float64Array.from(names, (k, j) => isChoice[j] ? b[j] + (l && k.startsWith("gitem|") ? l * (itemCost[k.slice(6)] || 0) / 1000 : 0) : 0), s = scoreOf(val); report(variant, s); report(variant, s, true);
    if (l) { const v2 = Float64Array.from(names, (k, j) => isChoice[j] ? b[j] : 0), s2 = scoreOf(v2); lift.r0 = report(asked + " (choices only)", s2, true, 0, rates.final = {}); const e = {}; if (FO.includes(EASY)) report("easier runs, not learned from", s2, true, 0, e, EASY); rates.final.by_diff = {...e.by_diff, ...rates.final.by_diff}; for (const k of [8, 12]) if (KD.includes(k)) lift["r" + k] = report(`${asked} bag after round ${k}`, s2, true, k, rates["r" + k] = {}); }
    if (opt("--base")) { const O = JSON.parse(fs.readFileSync(opt("--base"))), fit = O.fit || O; const v = new Float64Array(names.length); names.forEach((k, j) => { const m = k.match(/^h(item|souv|aug)\|([^|]+)\|(.+)$/); if (!m) return; const f = fit[m[2]]; if (!f) return; const id = m[1] === "souv" ? REL + m[3] : m[1] === "aug" ? AUG + m[3] : m[3]; if (f[id]) v[j] = f[id][0]; }); const s = scoreOf(v); if (l) for (const a of [0.0025, 0.005, 0.01]) report(`${variant} + ${a * 100} x file`, scoreOf(Float64Array.from(val, (x, j) => x + a * v[j])), true); report("file " + opt("--base").split(/[\\/]/).pop(), s); report("file", s, true); }
  }
  if (opt("--out")) { const b = level(solve(i => FO[i] !== EASY)), l = lam(b), cnt = new Int32Array(names.length); let m = 0; for (let i = 0; i < nr; i++) if (!KD[i] && FO[i] !== EASY) { m += Y[i]; for (let q = P[i]; q < P[i + 1]; q++) cnt[I[q]]++; } m /= nf;   // counts and base rate: final round only
    // runs = runs read, the app takes the file with more of them; used = those it learned from
    const out = {v: 1, kind: "win points in percent, beat the final boss, at equal wealth", runs: nf / 4 + easy, used: nf / 4, min_diff: MIN_DIFF, base: +(100 * m).toFixed(1), gold: +(100 * l).toFixed(3), g: {}, h: {}, b: {}}, g2 = {}; const R = x => Math.round(x * 1000) / 10;
    const known = new Uint8Array(names.length); for (let i = 0; i < nr; i++) if (FO[i] !== EASY) for (let q = P[i]; q < P[i + 1]; q++) known[I[q]] = 1;   // not those only seen in easier runs
    names.forEach((k, j) => { if (!known[j]) return; const a = k.split("|"); if (a[0] === "g2aug") g2[a[1]] = [R(b[j]), cnt[j]]; else if (/^g(item|souv|aug|pair)$/.test(a[0])) (out.g[a[0].slice(1)] ||= {})[a[1]] = [R(b[j]), cnt[j]]; else if (k[0] === "h") { if (cnt[j] >= 30) ((out.h[a[1]] ||= {})[a[0].slice(1)] ||= {})[a[2]] = [R(b[j]), cnt[j]]; } else if (k.startsWith("bitem")) (out.b[a[1]] ||= {})[a[2]] = R(b[j]); });
    if (MIN_DIFF > 4) out.b[0] = out.b[1];   // the app looks up difficulty 1 to 4 under 0: the nearest one learned from
    out.g.aug2 = g2; out.hero = {}; out.mate = {}; names.forEach((k, j) => { if (/^ch/.test(k)) out.hero[k.slice(2)] = R(b[j]); if (/^m/.test(k)) out.mate[k.slice(1)] = R(b[j]); });
    out.count = {}; names.forEach((k, j) => { if (/^c[sail]\d+$/.test(k)) out.count[k.slice(1)] = R(b[j]); });   // souvenirs held, augments (in fours), items, rarity steps
    if (Object.keys(lift).length) { out.test = lift; const {by_diff, ...f} = rates.final || {}; out.rates = {...rates, final: f, by_diff}; }
    fs.writeFileSync(opt("--out"), JSON.stringify(out)); say("wrote", opt("--out"), fs.statSync(opt("--out")).size); }
  process.exit(0);
}
