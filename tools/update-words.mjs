// Dota's own words in the languages the app supports. By hand, after a Dota update that changes the event's texts:
//   node tools/update-words.mjs "<...>/steamapps/common/dota 2 beta"
// Reads the localization files inside Dota's own archive (nothing is changed there) and writes src/core/data/words.json:
//   ui      what stands on the screen next to the names, needed to read the screen
//   names   heroes, skills, visitors and bosses, by id
//   pt      Dota's Brazilian names (by id) and labels ("English|data file") where the data files have an English or European one
//   latam   where Latin American Spanish calls an item, souvenir, augment or number differently than Spain
// Items, souvenirs and augments in Russian, Spanish, Portuguese and Chinese come with the daily data files (data/*.json).
import fs from "node:fs"; import path from "node:path";
const dota = process.argv[2]; if (!dota) { console.log("usage: node tools/update-words.mjs <folder of dota 2 beta>"); process.exit(1); }
const here = path.join(import.meta.dirname, ".."), LANG = { en: "english", ru: "russian", es: "spanish", latam: "latam", zh: "schinese", pt: "brazilian" };

/* ---- Valve's archive format, version 1 and 2 ---- */
function archive(dir) {
  const b = fs.readFileSync(dir), v2 = b.readUInt32LE(4) === 2; let p = v2 ? 28 : 12; const end = p + b.readUInt32LE(8), files = {};
  const str = () => { let e = p; while (b[e]) e++; const s = b.toString("utf8", p, e); p = e + 1; return s; };
  for (let ext; (ext = str());) for (let d; (d = str());) for (let n; (n = str());) { const pre = b.readUInt16LE(p + 4); files[`${d}/${n}.${ext}`] = { ix: b.readUInt16LE(p + 6), off: b.readUInt32LE(p + 8), len: b.readUInt32LE(p + 12), head: b.subarray(p + 18, p + 18 + pre) }; p += 18 + pre; }
  return (name) => { const f = files[name]; if (!f) throw new Error(`${name} is not in Dota's archive`); if (!f.len) return f.head; const own = f.ix === 0x7fff, fd = fs.openSync(own ? dir : dir.replace("_dir.vpk", `_${String(f.ix).padStart(3, "0")}.vpk`), "r"), q = Buffer.alloc(f.len); fs.readSync(fd, q, 0, f.len, (own ? end : 0) + f.off); fs.closeSync(fd); return Buffer.concat([f.head, q]); };
}
const read = archive(path.join(dota, "game/dota/pak01_dir.vpk"));
/** "key" "value" pairs; the gender marks of keys (":n") and values ("#|m|#") are taken off, and so is markup */
function table(name) {
  const b = read(name), t = b[0] === 0xff && b[1] === 0xfe ? b.toString("utf16le", 2) : b.toString("utf8").replace(/^\ufeff/, ""), o = {};
  for (const m of t.matchAll(/^\s*"((?:[^"\\]|\\.)*)"\s+"((?:[^"\\]|\\.)*)"/gm)) { const k = m[1].toLowerCase().replace(/:\w+$/, ""); if (!(k in o)) o[k] = m[2].replace(/\\"/g, '"').replace(/\\n/g, " ").replace(/^#\|\w+\|#/, "").replace(/<br>/g, " ").replace(/<[^>]*>/g, "").replace(/\s+/g, " ").trim(); }
  return o;
}
const T = Object.fromEntries(Object.entries(LANG).map(([l, n]) => [l, Object.assign({}, ...["dota", "abilities", "dark_carnival_game_mode"].map((f) => table(`resource/localization/${f}_${n}.txt`)))]));
const all = (key, f = (x) => x) => { const o = {}; for (const l in LANG) { const v = T[l][key]; if (v === undefined) { if (l === "en") throw new Error(`${key} is missing in ${LANG[l]}`); console.log(`fallback to en for ${key} in ${LANG[l]}`); o[l] = f(T.en[key]); } else o[l] = f(v); } return o; };

const S = "darkcarnival_shop_", N = "npc_dota_dark_carnival_funhouse_event_npc_", A = "dota_darkcarnivalachievement_", bare = (x) => x.replace(/\{[^}]*\}/g, "").replace(/[()（）:：]/g, " ").trim();
const ui = {
  total: all(S + "treecosttotal", bare), owned: all(S + "owned"), craft: all(S + "craftablefrominventory", bare), augments: all(S + "augments"), offer: all(S + "limitedtimeoffer"), lives: all(S + "lives"), max_lives: all(S + "atmaxlives"), reroll: all(S + "reroll", bare), free: all(S + "freererolls", bare),
  next: all("darkcarnival_upnext", bare), stage: all("darkcarnival_roundname_stage1_1", (x) => x.replace(/[\d\s—-]+/g, "")), finale: all("darkcarnival_roundname_stage1_finale", (x) => x.split(/[:：]/)[1].trim()), side: all("darkcarnival_roundname_sideshow1", (x) => x.replace(/\s*1$/, "")), grand: all("darkcarnival_roundname_grandfinale"), encore: all("darkcarnival_roundname_encore"),
  got: all("darkcarnival_receivedsouvenir", (x) => x.replace(/\{s:player_name\}/, "{who}").replace(/\{s:locstring_value\}/, "{what}").replace(/[¡!！]/g, "")), progress: all("dota_darkcarnivalblessings_achievementprogress", bare),
  strength: all("darkcarnival_inventoryaugmentviewer_eldritchtotal_modifier_property_stats_strength_bonus"), agility: all("darkcarnival_inventoryaugmentviewer_eldritchtotal_modifier_property_stats_agility_bonus"), intelligence: all("darkcarnival_inventoryaugmentviewer_eldritchtotal_modifier_property_stats_intellect_bonus"),
};
ui.progress = Object.fromEntries(Object.entries(ui.progress).map(([l, v]) => [l, v.replace(/[/\s]+$/, "")]));
for (const r of ["common", "uncommon", "rare", "legendary", "ancient", "eldritch"]) ui["rarity_" + r] = all("darkcarnival_itemrarity_" + r);
for (let i = 0; i < 5; i++) ui["diff_" + (i + 1)] = all("dota_darkcarnivalgamemode_ascensionname_" + i); ui.diff_6 = all("dota_darkcarnivalgamemode_ascensionname_infinite_nolevel");
// titles on the visitors' cards, and the achievements
const cards = Object.keys(T.en).filter((k) => k.startsWith(N) && !/_description$|_dialog|_response|_leave$/.test(k) && T.en[k] && !/\{/.test(T.en[k]) && T.en[k].length < 45);
for (const k of cards) ui["card_" + k.slice(N.length)] = all(k, (x) => x.replace(/^\d+ /, "")); ui.card_free = all(N + "door_prize_event_body_description"); ui.card_flea = all(N + "life_broker_event_body_description");
for (const k of Object.keys(T.en)) if (k.startsWith(A) && !/_secret/.test(k) && T.en[k].length > 5) ui["ach_" + k.slice(A.length)] = all(k, (x) => x.replace(/[(（].*$/, "").trim());

const js = (f) => JSON.parse(fs.readFileSync(path.join(here, f), "utf8")), names = {}, icons = js("data/icons_manifest.json"), put = (id, o) => { if (Object.values(o).every(Boolean)) names[id] = o; };
for (const h of Object.keys(js("src/core/data/tables.json").NAMES)) put("npc_dota_hero_" + h, all("npc_dota_hero_" + h));
for (const s of new Set([...Object.keys(icons.abilities).filter((k) => !/^dark_carnival_|clown|frog|jester|pie_/.test(k)), ...Object.values(js("src/core/data/skills.json")).flatMap((x) => x.o || [])])) { const k = [s, s.replace(/_dc$/, ""), s + "_dc", s.replace("_dc_", "_")].map((x) => "dota_tooltip_ability_" + x).find((x) => x in T.en && T.ru[x] !== undefined); if (k && T.en[k]) put(s, all(k)); else { const a = js("data/affixes.json").find((a) => a.target_id === s && a.target_name_en); if (a) put(s, { en: a.target_name_en, ru: a.target_name_ru, es: a.target_name_es, latam: a.target_name_es, zh: a.target_name_zh, pt: a.target_name_pt || a.target_name_en }); else console.log("no name for skill", s); } }
for (const [id, k] of Object.entries({ boss_messiah: "npc_dota_pugna_automaton", boss_maelrawn: "npc_dota_tidehunter_automaton", boss_toothy: "npc_dota_toothy_toothums", boss_teethy: "darkcarnival_bossname_teethyteethums", boss_silk: "npc_dota_dark_carnival_broodmother", boss_ethreain: "npc_dota_lich_automaton", boss_replica: "npc_dota_sven_automaton", boss_mimictron: "npc_dota_morphling_automaton", boss_jester: "npc_dota_dark_carnival_undying_clown", boss_mane: "npc_dota_creature_primal_beast", boss_king: "npc_dota_boss_cogliacci", cogliacci: "dota_chatwheel_source_cogliacci" })) put(id, all(k));

// Latin American names of what the data files hold: the same Valve key, found through the English and the Spanish text
const byEn = new Map(); for (const k in T.en) if (/^(dota_tooltip_|darkcarnival_|npc_dota_dark)/.test(k) && T.es[k] !== undefined && T.latam[k] !== undefined && T.latam[k] !== T.es[k]) byEn.set(T.en[k].toLowerCase() + "\n" + T.es[k].toLowerCase(), T.latam[k]);
const latam = {}, look = (en, es) => { if (!en || !es) return; const c = (x) => x.toLowerCase(), v = byEn.get(c(en) + "\n" + c(es)) ?? byEn.get(c(en) + ":\n" + c(es) + ":"); if (v) latam[en] = v.replace(/:$/, ""); };
for (const f of ["items", "souvenirs"]) for (const x of js(`data/${f}.json`)) look(x.name_en, x.name_es);
for (const a of js("data/affixes.json")) { look(a.name_en, a.name_es); look(a.target_name_en, a.target_name_es); for (const s of a.stats || []) look(s.stat_label_en, s.stat_label_es); }

// Brazilian words: the data files fall back to English or European Portuguese. Looked up by Dota's own key, or else by the English and the Spanish text
// when all keys with that text agree. The event's items ("item_dc_x") have no key of their own there and take the one of the usual item.
const plain = (x) => (x || "").toLowerCase().replace(/[%+$]/g, "").replace(/:\s*$/, "").trim(), neat = (x) => x.replace(/[%+$]/g, "").replace(/:\s*$/, "").trim(), pt = { names: {}, labels: {} }, tip = "dota_tooltip_ability_";
const same = new Map(); for (const k in T.en) if (k.startsWith("dota_tooltip_") && T.pt[k] !== undefined) { const q = plain(T.en[k]) + "\n" + plain(T.es[k]); if (!same.has(q)) same.set(q, new Set()); same.get(q).add(k); }
const word = (keys, en, es, now) => { const k = keys.find((k) => plain(T.en[k]) === plain(en) && T.pt[k] !== undefined); if (k) return neat(T.pt[k]); const v = [...(same.get(plain(en) + "\n" + plain(es)) || [])].map((k) => neat(T.pt[k])); return v.length && !v.some((x) => plain(x) === plain(now)) && new Set(v.map(plain)).size === 1 ? v[0] : undefined; };
for (const x of js("data/items.json")) { const v = word([tip + x.id, tip + x.id.replace("_dc_", "_")], x.name_en, x.name_es, x.name_pt); if (v && x.name_pt && plain(v) !== plain(x.name_pt)) pt.names[x.id] = v; }
const unsure = new Set(); for (const a of js("data/affixes.json")) {
  const t = (id) => [id, id.replace(/_dc$/, "")].map((x) => tip + x); if (a.target_id && a.target_name_pt) { const v = word(t(a.target_id), a.target_name_en, a.target_name_es, a.target_name_pt); if (v && plain(v) !== plain(a.target_name_pt)) pt.names[a.target_id] = v; }
  for (const s of a.stats || []) { if (!s.stat_label_pt) continue; const q = s.stat_label_en + "|" + s.stat_label_pt, v = word(t(s.target || "").map((x) => `${x}_${s.stat_key}`.toLowerCase()), s.stat_label_en, s.stat_label_es, s.stat_label_pt); if (!v) continue; if (plain(v) === plain(s.stat_label_pt) || (pt.labels[q] && plain(pt.labels[q]) !== plain(v))) unsure.add(q); else pt.labels[q] ??= v; }
}
for (const q of unsure) delete pt.labels[q]; // Dota itself uses the word of the data files somewhere

const block = (o) => "{\n" + Object.entries(o).map(([k, v]) => `  ${JSON.stringify(k)}: ${JSON.stringify(v)}`).join(",\n") + "\n }";
fs.writeFileSync(path.join(here, "src/core/data/words.json"), `{\n "ui": ${block(ui)},\n "names": ${block(names)},\n "latam": ${block(latam)},\n "pt": {\n "names": ${block(pt.names)},\n "labels": ${block(pt.labels)}\n }\n}\n`);
console.log(`${Object.keys(ui).length} words, ${Object.keys(names).length} names, ${Object.keys(latam).length} Latin American and ${Object.keys(pt.names).length + Object.keys(pt.labels).length} Brazilian differences`);
