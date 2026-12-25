// An update from the real release page, in a folder of its own. Build the program with an older number in Cargo.toml first (do not commit that).
// usage: node tests/update.mjs <built exe> <empty test folder>     never runs while Dota runs
import fs from "fs"; import path from "path"; import net from "net"; import { spawn, execSync } from "child_process";
const [exe, root] = process.argv.slice(2), win = process.platform === "win32", sleep = ms => new Promise(r => setTimeout(r, ms)), fail = [], ok = (c, t) => { console.log((c ? "ok    " : "FAIL  ") + t); if (!c) fail.push(t); };
if ((win ? /dota2\.exe/i : /^dota2$/im).test(execSync(win ? "tasklist" : "ps -eo comm").toString())) { console.log("Dota is running, not started"); process.exit(2); }
const until = async (f, s) => { for (const end = Date.now() + s * 1000; Date.now() < end; await sleep(50)) { const r = await f().catch(() => null); if (r) return r; } return null; };
async function run(name, port, set, steps) {
  const dir = path.join(root, name), file = path.join(dir, "Renamed by the player" + (win ? ".exe" : "")), base = `http://127.0.0.1:${port}`, say = (c, t) => ok(c, `${name}: ${t}`);
  fs.mkdirSync(path.join(dir, "data"), { recursive: true }); fs.copyFileSync(exe, file); fs.writeFileSync(path.join(dir, "README.txt"), "old"); fs.writeFileSync(path.join(dir, "data/keep.txt"), "mine");
  fs.writeFileSync(path.join(dir, "data/profile.json"), JSON.stringify({ set: { my_stats: false, daily_data: false, hotkeys: false, auto_exit: false, ...set }, diff: 7, setup: false, from: "new" }));
  const app = async () => (await fetch(base + "/api/view", { signal: AbortSignal.timeout(3000) }).then(r => r.json())).view.app, post = p => fetch(base + p, { method: "POST", body: "{}" }).then(r => r.json()), env = { ...process.env, MOM_PORT: String(port), MOM_NO_BROWSER: "1", MOM_NO_TRAY: "1" }; delete env.MOM_ROOT;
  spawn(file, ["--no-window"], { env, stdio: "ignore", cwd: root });
  try {
    const a = await until(app, 20); say(a, `starts as ${a?.version}`); let cut = false; net.connect(port, "127.0.0.1").on("close", () => cut = true).on("error", () => {}); await steps({ dir, file, app, post, say });
    const b = await until(async () => { const x = await app(); return x.version !== a.version && x; }, 60); say(b, `runs again as ${b?.version}`); await sleep(1500);
    say(cut, "connections to the old program are closed"); const read = f => fs.readFileSync(path.join(dir, f), "utf8"), p = await fetch(base + "/api/view").then(r => r.json());
    say(!p.view.app.update, "nothing newer is left"); say(read("data/keep.txt") === "mine" && JSON.parse(read("data/profile.json")).diff === 7, "data is kept"); say(read("README.txt") !== "old", "the guide is renewed"); say(!fs.existsSync(path.join(dir, "README.ru.txt")), "no files that were not there"); say(!/ERROR/.test(read("logs/app_log.txt")), "no errors in the log");
  } finally { await post("/api/quit").catch(() => {}); await sleep(2500); }
}
await Promise.all([
  run("by click", 3941, {}, async ({ file, app, post, say }) => {
    const a = await until(async () => { const x = await app(); return x.update && x; }, 30); say(a?.update_can, `${a?.update} is offered`); await sleep(6000); say(!(await app()).update_step, "nothing happens without a click");
    // a folder where the old program should go: the update can't be finished
    fs.mkdirSync(file + ".old/x", { recursive: true }); await post("/api/update"); const seen = new Set(), f = await until(async () => { const s = (await app()).update_step; seen.add(s); return s === "failed"; }, 60);
    say(f && fs.statSync(file).size === fs.statSync(exe).size, "a failed update leaves the old program running"); say([...seen].filter(x => typeof x === "number").length > 1, "progress is shown"); fs.rmSync(file + ".old", { recursive: true }); say((await post("/api/update")).ok && !(await post("/api/update")).ok, "the second try starts, and only once");
  }),
  run("by itself", 3942, { auto_update: true }, async () => {}),
]);
// the app closes with Dota: nothing while Dota is open, then the new version is put in place and waits for the next start
{
  const dir = path.join(root, "with Dota"), file = path.join(dir, "app" + (win ? ".exe" : "")), game = path.join(dir, win ? "dota2.exe" : "dota2"), size = () => fs.statSync(file).size, old = fs.statSync(exe).size, env = { ...process.env, MOM_PORT: "3943", MOM_NO_BROWSER: "1", MOM_NO_TRAY: "1" }; delete env.MOM_ROOT;
  fs.mkdirSync(path.join(dir, "data"), { recursive: true }); fs.copyFileSync(exe, file); fs.copyFileSync(process.execPath, game); fs.chmodSync(game, 0o755); fs.writeFileSync(path.join(dir, "data/profile.json"), JSON.stringify({ set: { my_stats: false, daily_data: false, hotkeys: false, auto_update: true }, setup: false, from: "new" }));
  const dota = spawn(game, ["-e", "setTimeout(() => {}, 60000)"], { stdio: "ignore" }); await sleep(500); let gone = false; spawn(file, ["--no-window"], { env, stdio: "ignore" }).on("exit", () => gone = true);
  await sleep(12000); ok(!gone && size() === old, "with Dota: nothing happens while it is open"); dota.kill(); await until(async () => gone, 40); ok(gone && size() !== old, "with Dota: updated and closed after it"); await sleep(3000);
  ok(await fetch("http://127.0.0.1:3943/api/view").then(() => false, () => true), "with Dota: does not come back by itself"); await fetch("http://127.0.0.1:3943/api/quit", { method: "POST", body: "{}" }).catch(() => {});
}
console.log(fail.length ? `${fail.length} FAILED` : "all good"); process.exit(fail.length ? 1 : 0);
