// Is a freshly trained model good enough to publish? Stops with an error (the old model stays) when it is not.
// usage: node gate.mjs <new model> <model published now, may be missing>
import fs from "node:fs"; import {MIN_DIFF} from "./min-diff.mjs";
const n = JSON.parse(fs.readFileSync(process.argv[2])), o = fs.existsSync(process.argv[3]) ? JSON.parse(fs.readFileSync(process.argv[3])) : null, bad = [];
if (!(n.runs >= 200000)) bad.push(`only ${n.runs} runs`);
if (!(n.used >= 80000)) bad.push(`learned from only ${n.used} runs`);
if (!(n.min_diff >= MIN_DIFF)) bad.push(`learned from runs under difficulty ${MIN_DIFF}`);
if (o && n.runs < o.runs) bad.push(`fewer runs than now (${n.runs}, now ${o.runs})`);
// points the best-rated fifth wins above everyone, on runs kept aside: final boss, bags after rounds 8 and 12. Dec 22: 15.3, 10.8, 13.8. team: best fifth of teams minus the worst fifth, 22.8
const same = o?.min_diff === n.min_diff;   // tested on other difficulties: the values can't be compared
for (const [k, least] of [["r0", 13], ["r8", 8], ["r12", 11], ["team", 18]]) { const v = n.test?.[k], was = o?.test?.[k]; console.log(k, v, "was", was ?? "-");
  if (!(v >= least)) bad.push(`${k}: ${v} is under ${least}`); if (same && was !== undefined && v < was - 1) bad.push(`${k}: ${v} is worse than ${was}`); }
if (bad.length) { console.log("NOT published: " + bad.join("; ")); process.exit(1); } console.log(`good: ${n.runs} runs`);
