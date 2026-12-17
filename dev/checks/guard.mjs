// Personal-data guard. Stops keys, personal files, local paths and the owner's own runs/stats from reaching the public repo or the friends zip.
// usage:
//   node dev/checks/guard.mjs --staged          lines added in the staged diff + staged file names (git pre-commit)
//   node dev/checks/guard.mjs --range A..B      lines added between two commits (git pre-push)
//   node dev/checks/guard.mjs --dir <folder>    every file in a folder about to be zipped or published
// Exit 0 = clean, 1 = blocked (reasons on stderr; secret values are never printed).
import fs from "fs"; import path from "path"; import { execFileSync } from "child_process"; import { fileURLToPath } from "url";

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const advisor = process.env.MOM_ADVISOR_DIR || path.resolve(repo, "..", "..", "advisor");

// Real secret values from the advisor's data folder: block them wherever they appear.
const secrets = [];
for (const f of ["steam_key.txt", "stratz_token.txt", "opendota_key.txt"]) {
  try { const v = fs.readFileSync(path.join(advisor, "data", f), "utf8").trim(); if (v.length >= 16) secrets.push([f, v]); } catch {}
}

// Files that must never be published (personal runtime data).
const BAD_FILES = [
  [/(^|\/)(steam_key|stratz_token|opendota_key)\.txt$/i, "API key file"],
  [/(^|\/)(settings|app_settings|collected)\.json$/i, "personal settings / collection"],
  [/(^|\/)data\/runs\//i, "own run history"],
  [/(^|\/)data\/replays\//i, "local replay reads"],
  [/\.dem(\.bz2)?$/i, "replay file"],
  [/(^|\/)logs\//i, "log folder"],
  [/(^|\/)(gsi_log|advice_log|advisor_log)[^/]*$/i, "personal log"],
  [/(^|\/)(overlay_pos|overlay_scale|overlay_mode)\.txt$/i, "personal UI state"],
  [/(^|\/)(crash\.dmp|.*\.dmp)$/i, "crash dump"],
  [/^CLAUDE\.md$|^\.claude\//i, "local assistant notes (kept on the owner's PC only)"],
  [/(^|\/)private-patterns\.json$/i, "private guard patterns"],
  [/(^|\/)umid_app_index\.html$|(^|\/)app\/index\.html$/i, "personal page (publish mom-html/index.html from make-share-page.js instead)"],
];
// Allowed exceptions (public data that happens to match a rule above).
const OK_FILES = [/^cloud\/seed\/pc_reads\.jsonl$/];

// Text that must never be published.
const BAD_TEXT = [
  [/[A-Za-z]:[\\/]+(Claude|Users|SteamLibrary)[\\/]/i, "local Windows path"],
  [/\/(e|c)\/Claude\/|\/mnt\/(project-files|user-data)\//i, "local / container path"],
  [/\bumid\b(?!sodikov)|\bsodikov\b(?![\/.])/i, "personal name (github.com/umidsodikov links are fine)"],
  [/(steam|stratz|opendota)[_ -]?(api)?[_ -]?(key|token)\s*[:=]\s*["']?[A-Za-z0-9._-]{20,}/i, "API key value"],
  [/const HISTORY_SEED = \[\s*[{\[]/, "seeded personal run history"],
  [/const KNOWN_DIFF = \{\s*["'\d]/, "personal known difficulties"],
  [/umid@|@gmail\.com/i, "email address"],
];

// More patterns that are private themselves: a local, git-ignored file, [{ "pattern": "...", "flags": "", "why": "..." }].
const privateFile = path.join(repo, "dev", "checks", "private-patterns.json");
const PRIVATE_TEXT = fs.existsSync(privateFile)
  ? JSON.parse(fs.readFileSync(privateFile, "utf8")).map(p => [new RegExp(p.pattern, p.flags || ""), p.why]) : [];

const isText = n => !/\.(png|jpe?g|ico|gif|exe|dll|lib|a|o|zip|zst|bz2|dem|pdb|dmp|woff2?)$/i.test(n);
const problems = [];
const norm = n => n.replace(/\\/g, "/");
function checkName(n) {
  n = norm(n);
  if (OK_FILES.some(r => r.test(n))) return;
  for (const [r, why] of BAD_FILES) if (r.test(n)) problems.push(`${n}: ${why}`);
}
function checkText(name, text) {
  name = norm(name);
  for (const [f, v] of secrets) if (text.includes(v)) problems.push(`${name}: contains the value of ${f}`);
  const lines = text.split("\n");
  const rules = /^dev\/checks\//.test(name) ? PRIVATE_TEXT : [...BAD_TEXT, ...PRIVATE_TEXT]; // the checks themselves spell out BAD_TEXT
  for (const [r, why] of rules) {
    const i = lines.findIndex(l => r.test(l));
    if (i >= 0) problems.push(`${name}:${i + 1}: ${why}`);
  }
}
const git = (...a) => execFileSync("git", a, { cwd: repo, encoding: "utf8", maxBuffer: 1 << 30 });
function checkDiff(diff) {
  let file = null, buf = [];
  const flush = () => { if (file && isText(file)) checkText(file, buf.join("\n")); buf = []; };
  for (const l of diff.split("\n")) {
    if (l.startsWith("+++ ")) { flush(); file = l.slice(4).replace(/^b\//, ""); if (file !== "/dev/null") checkName(file); }
    else if (l.startsWith("+") && !l.startsWith("+++")) buf.push(l.slice(1));
  }
  flush();
}

const [mode, arg] = process.argv.slice(2);
if (mode === "--staged") checkDiff(git("diff", "--cached", "-U0", "--no-color", "--diff-filter=ACMR"));
else if (mode === "--range") checkDiff(git("diff", "-U0", "--no-color", "--diff-filter=ACMR", arg));
else if (mode === "--dir") {
  const root = path.resolve(arg);
  const walk = d => { for (const e of fs.readdirSync(d, { withFileTypes: true })) {
    const p = path.join(d, e.name), rel = norm(path.relative(root, p));
    if (e.isDirectory()) { if (e.name !== ".git" && e.name !== "target") walk(p); continue; }
    checkName(rel);
    if (isText(rel) && fs.statSync(p).size < 20e6) checkText(rel, fs.readFileSync(p, "utf8"));
    else if (secrets.length) { const b = fs.readFileSync(p); for (const [f, v] of secrets) if (b.includes(v)) problems.push(`${rel}: contains the value of ${f}`); }
  } };
  walk(root);
} else { console.error("usage: guard.mjs --staged | --range A..B | --dir <folder>"); process.exit(2); }

if (problems.length) {
  console.error("PERSONAL DATA GUARD: blocked\n  " + [...new Set(problems)].slice(0, 40).join("\n  "));
  console.error("Remove these from the public build/commit. If one is a false alarm, narrow the rule in dev/checks/guard.mjs (with the owner's OK).");
  process.exit(1);
}
console.log(`guard: clean (${secrets.length} secret values, ${PRIVATE_TEXT.length} private patterns checked)`);
