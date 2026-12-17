// Fast syntax check for one edited file. Used by the Claude Code PostToolUse hook (file path comes as JSON on stdin)
// and by hand: node dev/checks/check-file.mjs <file> [<file> ...]
//   .html      every inline <script> must parse as JavaScript
//   .js/.mjs   must parse
//   .json      must be valid JSON
//   .rs/.toml  cargo check (only when cargo is installed here; the release build happens in the cloud container)
// Exit 0 = fine or not checkable, 2 = error (Claude Code shows stderr to Claude so it fixes the file).
import fs from "fs"; import path from "path"; import vm from "vm"; import { execFileSync } from "child_process";

async function files() {
  if (process.argv.length > 2) return process.argv.slice(2);
  let s = ""; for await (const c of process.stdin) s += c;
  try { const j = JSON.parse(s); const p = j.tool_input?.file_path || j.tool_input?.path; return p ? [p] : []; } catch { return []; }
}
const errs = [];
function js(code, where, mod) {
  if (mod) return;   // module scripts: not checked here
  try { new vm.Script(code, { filename: where }); } catch (e) { errs.push(`${where}: ${e.message}`); }
}
for (const f of await files()) {
  if (!fs.existsSync(f)) continue;
  const ext = path.extname(f).toLowerCase(), text = () => fs.readFileSync(f, "utf8");
  if (ext === ".html" || ext === ".htm") {
    const s = text(), re = /<script\b([^>]*)>([\s\S]*?)<\/script>/gi; let m;
    while ((m = re.exec(s))) {
      if (/\bsrc=/.test(m[1]) || /type=["'](?!text\/javascript|module)/i.test(m[1])) continue;
      const line = s.slice(0, m.index).split("\n").length;
      js(m[2], `${f} (script at line ${line})`, /module/.test(m[1]));
    }
  } else if (ext === ".js" || ext === ".cjs") js(text().replace(/^#!.*/, ""), f, false);
  else if (ext === ".mjs") { try { execFileSync(process.execPath, ["--check", f], { stdio: "pipe" }); } catch (e) { errs.push(String(e.stderr || e.message)); } }
  else if (ext === ".json") { try { JSON.parse(text()); } catch (e) { errs.push(`${f}: ${e.message}`); } }
  else if (ext === ".rs" || ext === ".toml") {
    let dir = path.dirname(path.resolve(f));
    while (dir !== path.dirname(dir) && !fs.existsSync(path.join(dir, "Cargo.toml"))) dir = path.dirname(dir);
    if (!fs.existsSync(path.join(dir, "Cargo.toml"))) continue;
    try { execFileSync("cargo", ["--version"], { stdio: "ignore" }); } catch { continue; }   // no Rust toolchain on this machine
    try { execFileSync("cargo", ["check", "--quiet", "--message-format=short"], { cwd: dir, stdio: "pipe", timeout: 600000 }); }
    catch (e) { errs.push(String(e.stderr || e.message).split("\n").filter(l => /error/.test(l)).slice(0, 20).join("\n")); }
  }
}
if (errs.length) { console.error("SYNTAX CHECK FAILED\n" + errs.join("\n")); process.exit(2); }
