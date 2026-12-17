// Claude Code PreToolUse hook for Bash and PowerShell commands in this repo.
// 1) Publishing is the owner's call: git push, GitHub releases and gh api writes are blocked unless the command
//    starts with MOM_PUBLISH_OK=1 (only add that after the owner said "publish" in this conversation).
// 2) git commit runs the personal-data guard on the staged changes first.
// Exit 2 = blocked (stderr goes to Claude), 0 = allowed.
import { execFileSync } from "child_process"; import path from "path"; import { fileURLToPath } from "url";
let s = ""; for await (const c of process.stdin) s += c;
let cmd = ""; try { cmd = JSON.parse(s).tool_input?.command || ""; } catch {}
const ok = /(^|[;&|]\s*)(export\s+)?MOM_PUBLISH_OK=1\b/.test(cmd);
if (!ok && (/\bgit\s+push\b/.test(cmd) || /\bgh\s+release\s+(create|upload|edit|delete)\b/.test(cmd) ||
    /\bgh\s+api\b[^\n]*(-X\s*(POST|PUT|PATCH|DELETE)|--method\s+(POST|PUT|PATCH|DELETE))[^\n]*\b(releases|git\/refs|contents)\b/i.test(cmd))) {
  console.error("BLOCKED: publishing to GitHub only happens when the owner says so (no automatic publishing). " +
    "Merge into local main and tell the owner it is ready. If the owner asked to publish in this conversation, prefix the command with MOM_PUBLISH_OK=1 (Bash tool only).");
  process.exit(2);
}
if (/\bgit\s+commit\b/.test(cmd)) {
  const guard = path.join(path.dirname(fileURLToPath(import.meta.url)), "guard.mjs");
  try { execFileSync(process.execPath, [guard, "--staged"], { stdio: ["ignore", "ignore", "pipe"], encoding: "utf8" }); }
  catch (e) { console.error(e.stderr || e.message); process.exit(2); }
}
