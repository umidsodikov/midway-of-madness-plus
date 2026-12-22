// Joins small per-file results into bundles of about 15 MB for the archive (gzip files can simply be put one after another).
// usage: node bundle.mjs <lean folder> <bundle folder> <name start>
import fs from "node:fs"; import path from "node:path";
const [src, dst, name] = process.argv.slice(2); fs.mkdirSync(dst, {recursive: true});
let buf = [], size = 0, n = 0; const flush = () => { if (size) fs.writeFileSync(path.join(dst, `${name}-${String(n++).padStart(2, "0")}.jsonl.gz`), Buffer.concat(buf)); buf = []; size = 0; };
for (const f of fs.readdirSync(src).filter(f => f.endsWith(".jsonl.gz")).sort().reverse()) { const b = fs.readFileSync(path.join(src, f)); buf.push(b); size += b.length; if (size > 15e6) flush(); }
flush(); console.log(n, "bundles");
