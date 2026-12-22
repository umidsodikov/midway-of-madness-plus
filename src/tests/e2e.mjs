// The whole program against a stand-in for the game: screenshots shown full screen, made-up game state sent to it.
// usage: node tests/e2e.mjs <built exe> <empty test folder with data/> <shop.png=state.json> [more...]     never runs while Dota runs
import fs from "fs"; import path from "path"; import { spawn, execSync } from "child_process";
const [exe, root, ...shots] = process.argv.slice(2), port = 3940, sleep = ms => new Promise(r => setTimeout(r, ms)), win = process.platform === "win32", tasks = () => win ? execSync("tasklist").toString() : execSync("ps -eo comm").toString();
if ((win ? /dota2\.exe|midway of madness plus/i : /^dota2$/im).test(tasks())) { console.log("Dota or the app is running, not started"); process.exit(2); }
const base = `http://127.0.0.1:${port}`, log = path.join(root, "logs/app_log.txt"), prof = path.join(root, "data/profile.json"), fail = []; const ok = (c, t) => { console.log((c ? "ok    " : "FAIL  ") + t); if (!c) fail.push(t); };
for (const f of ["run.json", "run.json.bak", "profile.json.bak"]) fs.rmSync(path.join(root, "data", f), { force: true });
fs.writeFileSync(prof, JSON.stringify({ set: { my_stats: false, update_check: false, daily_data: false, hotkeys: false, auto_exit: false }, diff: 5, setup: false, from: "new" })); fs.mkdirSync(path.dirname(log), { recursive: true }); fs.writeFileSync(log, "");
const start = async () => { const p = spawn(exe, ["--no-window"], { env: { ...process.env, MOM_ROOT: root, MOM_PORT: String(port) }, stdio: "ignore" }); for (let i = 0; i < 60; i++) { try { await view(); return p; } catch { await sleep(100); } } throw "did not start"; };
const view = () => fetch(base + "/api/view").then(r => r.json()).then(r => r.view); let clock = 100, cur = null, match = "9000000001";
const state = (s, over = {}) => ({ map: { game_state: "DOTA_GAMERULES_STATE_GAME_IN_PROGRESS", customgamename: "dark_carnival", matchid: match, clock_time: clock++, win_team: "none", paused: false, ...over }, player: { gold: s.gold, team_name: "radiant" }, hero: { name: s.hero, level: s.level, alive: true }, items: Object.fromEntries(s.items.map((n, i) => ["slot" + i, { name: n }])), abilities: Object.fromEntries((s.skills || []).map((a, i) => ["ability" + i, { name: a[0], level: a[1], ability_active: true, ultimate: a[2] }])) });
const send = (s, o) => fetch(base + "/gsi", { method: "POST", body: JSON.stringify(state(s, o)) });
let app = await start(); const beat = setInterval(() => { if (cur) send(cur).catch(() => {}); }, 400); const dir = fs.mkdtempSync(path.join(root, "standin")); const fake = path.join(dir, win ? "dota2.exe" : "standin"); fs.copyFileSync(exe, fake);
try {
  ok((await view()).state === "idle", "starts and waits for a run"); const st = shots.map(x => { const i = x.lastIndexOf("="); return [x.slice(0, i), JSON.parse(fs.readFileSync(x.slice(i + 1)))]; });
  for (const [k, [pic, s]] of st.entries()) {
    match = String(9000000001 + k); cur = s; await sleep(900); const times = path.join(dir, "t.txt"); fs.rmSync(times, { force: true }); fs.writeFileSync(log, "");
    const p = spawn(fake, ["--show", times, "-", "1200", pic, "3500", "-", "1500", pic, "2500", "-", "1200"], { stdio: "ignore" }); const seen = []; let done = false; p.on("exit", () => done = true);
    while (!done) { const v = await view(); seen.push([Date.now(), (v.marks || []).length, v.plan?.ready ? v.plan.steps.map(x => `${x.kind} ${x.id} ${x.price}`).join(", ") : null]); await sleep(20); }
    const t = fs.readFileSync(times, "utf8"); if (/not started/.test(t)) { console.log(t); process.exitCode = 3; break; } const at = t.split("\n").filter(l => /shown/.test(l)).map(l => +l.split(" ")[0]); console.log(path.basename(pic), t.trim().split("\n").pop());
    const marks = fs.readFileSync(log, "utf8").split("\n").filter(l => /first marks|marks gone/.test(l)).map(l => [Math.round(parseFloat(l) * 1000), /gone/.test(l)]);
    for (const [n, a, b] of [["first", at[1], at[2]], ["second", at[3], at[4]]]) {
      const inn = seen.filter(x => x[0] >= a && x[0] < b), m = marks.find(x => !x[1] && x[0] >= a && x[0] < b), pl = inn.find(x => x[2]), gone = marks.find(x => x[1] && x[0] >= b && x[0] < b + 1200), plans = [...new Set(inn.filter(x => x[2]).map(x => x[2]))];
      ok(m && m[0] - a < 1000, `${n} opening: marks after ${m ? m[0] - a : "?"} ms`); ok(pl && pl[0] - a < 1000, `${n} opening: full plan after ${pl ? pl[0] - a : "?"} ms`); ok(plans.length === 1, `${n} opening: ${plans.length} plan(s): ${plans.join("  |  ")}`); ok(gone && gone[0] - b < 500, `${n} closing: marks gone after ${gone ? gone[0] - b : "?"} ms`);
    }
    console.log(fs.readFileSync(log, "utf8").split("\n").filter(l => /marks|ERROR/.test(l)).join("\n"));
  }
  // a restart in the middle of a run goes on where it was
  if (process.exitCode !== 3) { const a = await view(); await sleep(1500); process.kill(app.pid); await sleep(700); app = await start(); await sleep(1200); const b = await view(); const n = v => v.build.goals.map(x => x.name).join(); ok(b.state === "run" && b.hero?.id === a.hero?.id && n(a).length > 0 && n(a) === n(b) && b.round === a.round, `after a restart: same hero, round and build (${n(b)})`); }
} finally { clearInterval(beat); try { process.kill(app.pid); } catch {} await sleep(300); fs.rmSync(dir, { recursive: true, force: true }); }
console.log(fail.length ? `${fail.length} FAILED` : "all good"); if (fail.length) process.exitCode = 1;
