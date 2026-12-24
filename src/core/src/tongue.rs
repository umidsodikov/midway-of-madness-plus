//! Dota in another language. Every line read from the screen is put into Dota's English words first, so that everything after this file
//! reads one language only. The words come from Dota's own files (data/words.json, made by tools/update-words.mjs) and the daily data files.
use crate::{read::Line, text::{lev, norm, price_like}};
use serde_json::Value;
use std::{collections::{BTreeMap, HashMap}, sync::OnceLock};

/// the languages the app is translated into, and what Dota calls them. Dota has two kinds of Spanish.
pub const LANGS: [&str; 5] = ["en", "ru", "es", "zh", "pt"];
pub const GAME: [(&str, &str); 6] = [("en", "english"), ("ru", "russian"), ("es", "spanish"), ("latam", "latam"), ("zh", "schinese"), ("pt", "brazilian")];
/// marks a place where a name must be: only the picture next to it can tell which
pub const BLANK: &str = "ZQXZQQ";
/// stands for text that was there but is not a known word
const UNREAD: &str = "zqxzq";

/// Dota's words: "ui", "names", "latam" and "pt" (where the data files don't have Dota's Brazilian word)
pub fn words() -> &'static Value { static W: OnceLock<Value> = OnceLock::new(); W.get_or_init(|| serde_json::from_str(include_str!("../data/words.json")).expect("built-in table")) }
/// the app's own phrases: English -> [Russian, Spanish, Chinese, Portuguese]
pub fn phrases() -> &'static HashMap<String, [String; 4]> { static P: OnceLock<HashMap<String, [String; 4]>> = OnceLock::new(); P.get_or_init(|| serde_json::from_str(include_str!("../data/phrases.json")).expect("built-in table")) }
/// a phrase of the app in the wanted language; English when there is no translation
pub fn tr(lang: &str, en: &str) -> String { match LANGS.iter().position(|l| *l == lang) { Some(i) if i > 0 => phrases().get(en).map(|p| p[i - 1].clone()).or_else(|| official(lang, en)).unwrap_or_else(|| en.into()), _ => en.into() } }
/// one of Dota's own words, such as a visitor's name or an achievement
fn official(lang: &str, en: &str) -> Option<String> { let k = norm(en); if k.is_empty() { return None; } words()["ui"].as_object()?.iter().find(|(id, w)| *id != "got" && w["en"].as_str().is_some_and(|e| norm(e) == k)).and_then(|(_, w)| w[lang].as_str()).map(String::from) }
/// the same with {placeholders} filled in
pub fn trf(lang: &str, en: &str, with: &[(&str, &str)]) -> String { let mut t = tr(lang, en); for (k, v) in with { t = t.replace(&format!("{{{k}}}"), v); } t }

/// letters and digits only, lower case, no accents, and what the reader mixes up made equal; Cyrillic letters that look like Latin ones become those,
/// because in Russian the names stay English and the reader takes one alphabet for the other
fn fold(c: char) -> char { match c {
    'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'а' => 'a', 'é' | 'è' | 'ê' | 'ë' | 'е' | 'ё' | 'є' => 'e', 'í' | 'ì' | 'î' | 'ï' | 'і' | 'ї' | '1' | 'l' | 'j' => 'i', 'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'о' | '0' => 'o', 'ú' | 'ù' | 'û' | 'ü' => 'u', 'ñ' => 'n', 'ç' | 'с' => 'c',
    '5' | 'ѕ' => 's', '8' | 'в' => 'b', 'к' => 'k', 'м' => 'm', 'н' => 'h', 'р' => 'p', 'т' => 't', 'у' => 'y', 'х' => 'x', 'з' => '3', 'й' => 'и', 'щ' => 'ш', 'ъ' => 'ь', '6' => 'б', '4' => 'ч', c => c } }
/// the folded text and where each letter was
fn keyed(s: &str) -> (Vec<char>, Vec<usize>) { let mut k = Vec::new(); let mut at = Vec::new(); for (i, c) in s.char_indices() { for c in c.to_lowercase() { let c = if ('\u{ff10}'..='\u{ff19}').contains(&c) { char::from(b'0' + (c as u32 - 0xff10) as u8) } else { c }; if c.is_alphanumeric() { k.push(fold(c)); at.push(i); } } } (k, at) }
pub fn key(s: &str) -> Vec<char> { keyed(s).0 }
fn cjk(k: &[char]) -> bool { k.iter().any(|c| *c >= '\u{2e80}') }
/// how many letters may be wrong. A Chinese sign carries as much as a syllable, so names of two signs must be exact.
fn slack(k: &[char]) -> usize { let n = k.len(); if cjk(k) { match n { 0..=2 => 0, 3..=5 => 1, _ => 2 } } else { match n { 0..=3 => 0, 4..=7 => 1, 8..=13 => 2, _ => 3 } } }
fn close(n: &[char], name: &[char]) -> Option<usize> {
    if n == name { return Some(0); } let max = slack(name); if max == 0 || n.len() < 2 { return None; }
    let d = lev(n, name, max); if d <= max { return Some(d); }
    // a mark glued in front, or the end of a long name missing
    let long = if cjk(name) { 4 } else { 9 }; if name.len() >= long && n.len() > name.len() && n.len() <= name.len() + 3 && n.ends_with(name) { return Some(1); }
    if !cjk(name) && n.len() >= 10 && name.len() > n.len() && name.starts_with(n) { return Some(2); } None
}
/// where a word stands inside a text: (start, end)
fn inside(h: &[char], w: &[char]) -> Option<(usize, usize)> {
    if w.is_empty() { return None; } if let Some(i) = h.windows(w.len()).position(|x| x == w) { return Some((i, i + w.len())); }
    let max = if cjk(w) { (w.len() / 4).min(2) } else if w.len() < 5 { 0 } else { (w.len() / 6).max(1) }; if max == 0 { return None; } let mut best: Option<(usize, usize, usize)> = None;
    for i in 0..h.len() { for n in w.len() - max..=w.len() + max { if i + n > h.len() { break; } let d = lev(&h[i..i + n], w, max); if d <= max && best.is_none_or(|b| d < b.0) { best = Some((d, i, i + n)); } } } best.map(|b| (b.1, b.2))
}
/// written in capitals (or in signs that have none), the way titles are
fn caps(s: &str) -> bool { let up = s.chars().filter(|c| c.is_uppercase()).count(); let lo = s.chars().filter(|c| c.is_lowercase()).count(); lo * 4 <= up || lo == 0 }

/// The Chinese reader takes one sign for two ("计" for "讠 十") and puts spaces between all of them.
fn joined(s: &str) -> String {
    let c: Vec<char> = s.chars().collect(); let wide = |c: Option<&char>| c.is_some_and(|c| *c >= '\u{2e80}'); let mut o = String::new();
    for (i, ch) in c.iter().enumerate() { if *ch == ' ' && (wide(i.checked_sub(1).and_then(|i| c.get(i))) || wide(c.get(i + 1))) { continue; } o.push(*ch); }
    for (a, b) in [("讠十", "计"), ("氵去", "法"), ("氵肖", "消"), ("亻方", "伤"), ("亻害", "伤害"), ("軎", "害"), ("钅艮", "银"), ("币艮", "银")] { o = o.replace(a, b); } o
}
/// a line that is only a number: letters that look like digits, and "4 225" -> "4,225"
fn money(s: &str) -> Option<String> {
    // "RAIO: +20 %" is a word with a number; a time ("0:31") has no letters in front
    if s.split_once([':', '：']).is_some_and(|x| x.0.chars().filter(|c| c.is_alphabetic()).count() > 1) { return None; }
    let c: Vec<char> = s.chars().map(|c| match c { '\u{a0}' | '\u{202f}' | '\u{2009}' => ' ', '，' => ',', c if ('\u{ff10}'..='\u{ff19}').contains(&c) => char::from(b'0' + (c as u32 - 0xff10) as u8), c => c }).collect();
    let digits = c.iter().filter(|c| c.is_ascii_digit()).count(); if digits < 1 || digits < 2 && c.iter().filter(|c| c.is_ascii_digit() || "OoОоЗз".contains(**c)).count() < 3 || c.iter().filter(|c| c.is_alphabetic() && !"IlOoAVvОоЗзАаУуБбІ".contains(**c)).count() > 1 { return None; }
    let c: Vec<char> = c.into_iter().map(|c| match c { 'О' | 'о' => 'O', 'З' | 'з' => '3', 'б' | 'Б' => '6', 'А' | 'а' => 'A', 'У' | 'у' => 'V', 'І' => 'I', c => c }).collect(); Some(groups(&c))
}
/// "4 225" -> "4,225". Two prices next to each other ("500 410") stay two: the old price is the higher one, so its first part has three digits then.
fn groups(c: &[char]) -> String { let d = |i: usize| c.get(i).is_some_and(|c| c.is_ascii_digit()); let mut o = String::new();
    for i in 0..c.len() { let left = (0..i).rev().take_while(|k| d(*k)).count(); o.push(if c[i] == ' ' && (1..=2).contains(&left) && !(i > left && matches!(c[i - left - 1], ',' | '.')) && d(i + 1) && d(i + 2) && d(i + 3) && !d(i + 4) { ',' } else { c[i] }); } o }

/// the number of an augment line the way the English game writes it: ": +10 %" -> "+10%", "1,5" -> "1.5"
fn worth(v: &[char]) -> String {
    let c: Vec<char> = v.iter().filter(|c| !matches!(c, ':' | '：')).map(|c| match c { '＋' => '+', '−' | '–' => '-', '\u{a0}' | '\u{202f}' => ' ', c => *c }).collect(); let d = |i: usize| c.get(i).is_some_and(|c| c.is_ascii_digit());
    (0..c.len()).filter(|i| !(c[*i] == ' ' && c.get(i + 1) == Some(&'%'))).map(|i| if c[i] == ',' && i > 0 && d(i - 1) && d(i + 1) && !d(i + 3) { '.' } else { c[i] }).collect::<String>().trim().to_string()
}

#[derive(Default)]
pub struct Tongue { pub lang: String, ui: HashMap<String, (Vec<char>, String)>, names: Vec<(Vec<char>, String)>, /// titles on the visitors' cards: they can take two lines
    cards: Vec<(Vec<char>, String)>, labels: BTreeMap<Vec<char>, String>, ach: Vec<(Vec<char>, String)>, /// between and after the two names of "X received a Y souvenir"
    got: (Vec<char>, Vec<char>), heroes: Vec<(Vec<char>, String)> }

impl Tongue {
    /// `names`: (English, the game's language) of items, souvenirs, augments; `labels`: the same for the numbers of augments
    pub fn new(lang: &str, names: impl Iterator<Item = (String, String)>, labels: impl Iterator<Item = (String, String)>) -> Tongue {
        let w = words(); let mut t = Tongue { lang: lang.into(), ..Default::default() }; let s = |v: &Value, l: &str| v[l].as_str().unwrap_or("").to_string();
        for (k, v) in w["ui"].as_object().into_iter().flatten() { let (en, lo) = (s(v, "en"), s(v, lang));
            if k == "got" { let p = lo.split("{who}").nth(1).unwrap_or("").split("{what}").map(key).collect::<Vec<_>>(); t.got = (p.first().cloned().unwrap_or_default(), p.get(1).cloned().unwrap_or_default()); }
            else if k.starts_with("ach_") { t.ach.push((key(&lo), en)); } else if k.starts_with("card_") { if !t.cards.iter().any(|c| c.0 == key(&lo)) { t.cards.push((key(&lo), en)); } } else { t.ui.insert(k.clone(), (key(&lo), en)); } }
        for (en, lo) in names.chain(w["names"].as_object().into_iter().flatten().filter(|(id, _)| id.starts_with("npc_dota_hero_")).map(|(_, v)| (s(v, "en"), s(v, lang)))) { let k = key(&lo); if !k.is_empty() && !t.names.iter().any(|n| n.0 == k) { t.names.push((k, en)); } }
        t.heroes = w["names"].as_object().into_iter().flatten().filter(|(id, _)| id.starts_with("npc_dota_hero_")).map(|(_, v)| (key(&s(v, lang)), s(v, "en"))).filter(|n| !n.0.is_empty()).collect();
        // several English labels can have one translation: all of them get the first one, here and in the data
        for (en, lo) in labels { let e = t.labels.entry(key(&lo)).or_insert_with(|| en.clone()); if en < *e { *e = en; } }
        t
    }
    /// one more way a label can be written on the screen
    pub fn also(&mut self, other: &str, like: &str) { if let Some(en) = self.label(like).map(String::from) { let k = key(other); if !k.is_empty() { self.labels.entry(k).or_insert(en); } } }
    /// the English label a translated one stands for
    pub fn label(&self, local: &str) -> Option<&str> { self.labels.get(&key(local)).map(|s| s.as_str()) }
    fn w(&self, k: &str) -> &[char] { self.ui.get(k).map(|x| x.0.as_slice()).unwrap_or(&[]) }
    fn en(&self, k: &str) -> &str { self.ui.get(k).map(|x| x.1.as_str()).unwrap_or("") }
    fn best<'a>(k: &[char], v: impl Iterator<Item = (&'a Vec<char>, &'a String)>) -> Option<(usize, &'a str)> { let mut b: Option<(usize, &str)> = None; let mut tie = false;
        for (n, en) in v { if let Some(d) = close(k, n) { if d == 0 { return Some((0, en)); } match b { Some((x, _)) if d > x => {} Some((x, o)) if d == x => tie |= o != en, _ => { b = Some((d, en)); tie = false; } } } } if tie { None } else { b } }
    /// The hero whose name this is, where nothing but a hero's name can stand: half of its signs are enough when no other hero comes as close.
    pub fn hero(&self, s: &str) -> Option<&str> {
        // the name can stand there several times, each time read a little differently: every place in the text is tried
        let k = key(&joined(s)); let mut v: Vec<(usize, usize, &str)> = self.heroes.iter().filter_map(|(n, en)| { let max = n.len() / 2; let l = n.len().min(k.len()).max(1); let d = k.windows(l).chain(k.windows((l - 1).max(1))).map(|w| lev(w, n, max)).min()?; (d <= max).then_some((100 * d / n.len(), usize::MAX - n.len(), en.as_str())) }).collect();
        v.sort(); if v.len() > 1 && v[0].0 == v[1].0 && (v[0].0 > 0 || v[0].1 == v[1].1) { None } else { v.first().map(|x| x.2) }
    }
    /// an achievement's title, put together from its lines
    pub fn title(&self, s: &str) -> Option<&str> { let k = key(s); if k.len() < 4 { return None; } let mut v: Vec<(i64, &str)> = self.ach.iter().filter_map(|(n, en)| { let k = &k[..k.len().min(n.len() + if k.len() > n.len() + 4 { 0 } else { 4 })]; let max = n.len() / 5; let d = lev(k, n, max); /* some titles begin with the whole of another one, so length counts */ (d <= max).then_some((5 * d as i64 - n.len() as i64, en.as_str())) }).collect(); v.sort(); if v.len() > 1 && v[0].0 == v[1].0 { None } else { v.first().map(|x| x.1) } }

    /// A look at single parts of the screen on top of the look at all of it: the Chinese reader finds short names only there.
    /// A known line of the parts fills a gap, or takes the place of one that says nothing.
    pub fn parts(&self, v: Vec<Line>, more: Vec<Line>) -> Vec<Line> {
        let j = |v: Vec<Line>| v.into_iter().map(|l| Line { s: joined(&l.s), ..l }).collect::<Vec<_>>(); let mut v = j(v);
        for m in j(more) { if self.line(&m).is_none() { continue; } let over = |a: &Line| { let y = (a.y + a.h / 2.0 - m.y - m.h / 2.0).abs(); let x = (a.x + a.w).min(m.x + m.w) - a.x.max(m.x); y < a.h.max(m.h) * 0.6 && x > a.w.min(m.w) * 0.3 };
            if v.iter().any(|l| over(l) && self.line(l).is_some()) { continue; } v.retain(|l| !over(l)); v.push(m); } v
    }
    /// all lines of one look, in the same order, in English
    pub fn screen(&self, v: Vec<Line>) -> Vec<Line> { self.both(v, vec![]) }
    /// The same with a second look by the reader for Latin letters: in Russian the items, souvenirs and skills keep their English names, and the Russian reader
    /// takes many of those letters for Russian ones. A line the second reader knows exactly wins, and one the first could not read is filled in.
    pub fn both(&self, v: Vec<Line>, latin: Vec<Line>) -> Vec<Line> {
        let zh = self.lang == "zh"; let v: Vec<Line> = if zh { v.into_iter().map(|l| Line { s: joined(&l.s), ..l }).collect() } else { v };
        let put = |l: Line, t: Option<String>| { let hit = t.is_some(); let s = t.unwrap_or_else(|| self.rest(&l)); (if s == l.s { l } else { Line { raw: l.s.clone(), s, ..l } }, hit) };
        let sure = |s: &str| { let k = key(s); self.names.iter().any(|n| n.0 == k) || s.chars().filter(|c| c.is_ascii_digit()).count() >= 2 && !s.chars().any(|c| c.is_alphabetic()) };
        let over = |a: &Line, b: &Line| { let y = (a.y + a.h / 2.0 - b.y - b.h / 2.0).abs(); let x = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x); y < a.h.max(b.h) * 0.6 && x > a.w.min(b.w) * 0.5 };
        // "ВСЕГО: 2 450": the words from the first reader, the number from the second one, which knows digits better
        let value = |l: &Line, t: String| -> String { let Some((head, v)) = t.split_once(": ").filter(|(h, _)| *h == "TOTAL" || self.labels.values().any(|x| x.to_uppercase() == *h)) else { return t }; let n = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).count();
            // the coins behind the number can look like a letter
            if zh { let o = latin.iter().filter(|b| over(l, b)).map(|b| b.s.rsplit(':').next().unwrap_or("").trim().trim_end_matches(|c: char| c.is_alphabetic()).trim()).filter(|o| n(o) > 0 && !o.chars().any(|c| c.is_alphabetic() && !"OoIlS".contains(c))).max_by_key(|o| n(o)); return match o { Some(o) if n(o) >= n(v) => { let c: Vec<char> = o.chars().collect(); if head == "TOTAL" { format!("TOTAL: {}", groups(&c)) } else { format!("{head}: {}", worth(&c)) } } _ => t }; }
            let Some(o) = latin.iter().filter(|b| over(l, b)).filter_map(|b| b.s.rsplit_once(':').map(|x| x.1.trim())).max_by_key(|x| n(x)) else { return t }; if n(o) == 0 || n(o) < n(v) || o.chars().any(|c| c.is_alphabetic() && !"OoIlS".contains(c)) { return t; } let c: Vec<char> = o.chars().collect(); if head == "TOTAL" { format!("TOTAL: {}", groups(&c)) } else { format!("{head}: {}", worth(&c)) } };
        let mut second: Vec<Option<(Line, String)>> = latin.iter().cloned().filter_map(|l| self.line(&l).map(|t| Some((l, t)))).collect(); let mut out: Vec<(Line, bool)> = Vec::new();
        for l in v {
            if let Some((b, gold)) = self.button(&l, &latin) { let price = b.s.chars().any(|c| c.is_ascii_digit()); for s in second.iter_mut() { if s.as_ref().is_some_and(|x| over(&l, &x.0) && (price || x.0.x < 0.54)) { *s = None; } } out.push((b, true)); out.extend(gold.map(|g| (g, true))); continue; }
            let t = self.line(&l).map(|t| value(&l, t)); let mine: Vec<usize> = (0..second.len()).filter(|i| second[*i].as_ref().is_some_and(|b| over(&l, &b.0))).collect();
            let price = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).count() >= 2 && money(s).is_some();
            if !mine.is_empty() && (t.is_none() || (zh && t == money(&l.s) && mine.iter().any(|i| price(&second[*i].as_ref().unwrap().0.s))) || (!sure(&l.s) && mine.iter().any(|i| sure(&second[*i].as_ref().unwrap().0.s)))) { for i in mine { let (b, t) = second[i].take().unwrap(); out.push(put(b, Some(t))); } } else { for i in mine { second[i] = None; } out.push(put(l, t)); } }
        for (b, t) in second.into_iter().flatten() { out.push(put(b, Some(t))); }
        // a card's title on two lines
        let whole = |l: &Line| { let k = key(if l.raw.is_empty() { &l.s } else { &l.raw }); self.cards.iter().any(|c| c.0 == k) };
        for i in 0..out.len() { if !(0.3..0.5).contains(&out[i].0.y) || out[i].0.s.is_empty() || (out[i].1 && whole(&out[i].0)) { continue; } let mid = |l: &Line| l.x + l.w / 2.0; let a = &out[i].0;
            let Some(j) = (0..out.len()).find(|j| { let b = &out[*j].0; !out[*j].1 && b.y > a.y + 0.005 && b.y < a.y + 0.03 && (mid(a) - mid(b)).abs() < 0.04 }) else { continue }; let src = |l: &Line| if l.raw.is_empty() { l.s.clone() } else { l.raw.clone() }; let (ta, tb) = (src(a), src(&out[j].0));
            if let Some((_, en)) = Self::best(&key(&format!("{ta} {tb}")), self.cards.iter().map(|c| (&c.0, &c.1))) { let en = if caps(&ta) { en.to_uppercase() } else { en.into() }; out[i].0.raw = ta; out[i].0.s = en; out[i].1 = true; out[j].0.raw = tb; out[j].0.s = String::new(); out[j].1 = true; } }
        let mut out: Vec<Line> = out.into_iter().map(|x| x.0).collect();
        // a stray sign in front of the sum or the coins behind it move the middle of the line, and the pin is looked for from there
        if zh { for l in out.iter_mut().filter(|l| l.s.starts_with("TOTAL") && l.w > 0.07 && l.y > 0.19 && l.y < 0.26 && l.x < 0.66) { if !l.raw.starts_with(['总', '计']) { l.x += l.w - 0.068; } l.w = 0.068; } }
        if zh && out.iter().any(|l| l.s.starts_with("RE-ROLL SHOP") || l.s == "LIMITED TIME OFFER") { // a column's sum in two pieces ("1," and "138", or the word and the number), or without its word
            let sum = |l: &Line| l.y > 0.205 && l.y < 0.25 && l.x > 0.15 && l.x < 0.66; let digits = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>();
            for i in 0..out.len() { if !sum(&out[i]) || out[i].s.starts_with("TOTAL") || out[i].s.contains(['%', '+']) { continue; } let d = digits(&out[i].s); if d.len() < 3 || d.len() > 5 { continue; }
                match (0..out.len()).find(|j| sum(&out[*j]) && out[*j].s.starts_with("TOTAL") && (out[*j].x - out[i].x).abs() < 0.08) {
                    Some(j) => { let a = digits(&out[j].s); if out[i].x > out[j].x && (a.is_empty() || d.len() == 3 && a.len() <= 2) { out[j].s = if a.is_empty() { format!("TOTAL: {d}") } else { format!("TOTAL: {a},{d}") }; out[j].w = out[i].x + out[i].w - out[j].x; out[i].s = String::new(); } }
                    None => { let (x, end) = (out[i].x - 0.033, out[i].x + out[i].w); out[i].s = format!("TOTAL: {d}"); out[i].x = x; out[i].w = end - x; } } } }
        // The Chinese reader leaves out some short names. Where a card has a price and no name, a stand-in marks the place, so the picture next to it can tell the item.
        if zh && out.iter().any(|l| l.s.starts_with("TOTAL") && l.y > 0.19 && l.y < 0.26) { let cards = |l: &Line| l.y > 0.26 && l.y < 0.76 && l.x > 0.15 && l.x < 0.66;
            let named: Vec<(f64, f64)> = out.iter().filter(|l| cards(l) && self.names.iter().any(|n| n.1.eq_ignore_ascii_case(&l.s))).map(|l| (l.x, l.y)).collect();
            let add: Vec<Line> = out.iter().filter(|p| cards(p) && p.y > 0.28 && price_like(&p.s) && !out.iter().any(|n| n.y > p.y - 0.032 && n.y < p.y - 0.008 && (n.x - p.x).abs() < 0.035 && !price_like(&n.s))).map(|p| {
                // names of one column start at the same place; the price can lack its first part
                let x = named.iter().map(|n| n.0).filter(|x| (x - p.x).abs() < 0.035).min_by(|a, b| (a - p.x).abs().total_cmp(&(b - p.x).abs())).unwrap_or(p.x); Line { s: BLANK.into(), x, y: p.y - 0.0172, w: 0.036, h: 0.012, raw: String::new() } }).collect(); out.extend(add); }
        out
    }
    /// The re-roll button and the gold left of it. The reader takes both for one line when the button's text is long, and the button's icon can cost it the first
    /// letters. Nothing else is ever written there, so the end of the text is enough.
    fn button(&self, l: &Line, latin: &[Line]) -> Option<(Line, Option<Line>)> {
        if !(0.795..0.84).contains(&l.y) || l.x < 0.4 || l.x > 0.6 { return None; } let (k, at) = keyed(&l.s); let w = self.w("reroll"); if w.is_empty() { return None; } let least = if cjk(w) { 2 } else { 5.max(w.len() * 2 / 5) };
        let free = inside(&k, self.w("free")); let (a, e) = (0..=w.len().saturating_sub(least)).find_map(|i| inside(&k, &w[i..])).or(free)?; let part = |a: usize| at.get(a).copied().unwrap_or(l.s.len());
        let digits = |s: &str| s.chars().filter_map(|c| match c { 'O' | 'o' | 'О' | 'о' => Some('0'), c if c.is_ascii_digit() => Some(c), _ => None }).collect::<String>();
        let row = || latin.iter().filter(|b| (b.y - l.y).abs() < 0.015); let last = |s: &str| s.rsplit(|c: char| !c.is_ascii_digit()).find(|x| !x.is_empty()).unwrap_or("").to_string();
        let s = if free.is_some() { let n = l.s.chars().rev().find_map(|c| c.to_digit(10)).unwrap_or(1); format!("RE-ROLL SHOP FREE ({n})") } else { let n = last(&l.s[part(e)..]); let n = if n.is_empty() { row().filter(|b| b.x < l.x + l.w && b.x + b.w > 0.55).map(|b| last(&b.s)).find(|n| n.len() > 1).unwrap_or_default() } else { n }; format!("RE-ROLL SHOP {n}").trim().to_string() };
        // the gold: digits before the first word
        let lead = |s: &str| { let s: String = s.chars().skip_while(|c| !c.is_ascii_digit()).collect(); let v: Vec<String> = s.split(|c| " ,.\u{a0}".contains(c)).filter(|x| !x.is_empty()).enumerate().map(|(i, x)| { let n = x.chars().take_while(|c| c.is_ascii_digit() || "OoОо".contains(*c)).count(); /* the next word can stick to it: "2,1483aMeHHTb" */ if n == x.chars().count() { digits(x) } else if i == 1 && n >= 3 { digits(&x.chars().take(3).collect::<String>()) } else { String::new() } }).collect(); match v.as_slice() { [a, b, ..] if a.len() < 3 && b.len() == 3 => format!("{a}{b}"), [a, ..] => a.clone(), _ => String::new() } }; let mut gold = None;
        if l.x < 0.47 { let mut v = vec![lead(&l.s[..part(a)])]; v.extend(row().filter(|b| b.x < 0.47 && b.x + b.w > 0.5).map(|b| lead(&b.s))); if let Some(g) = v.into_iter().filter(|g| (3..=5).contains(&g.len()) && !g.starts_with('0')).max_by_key(|g| g.len()) { gold = Some(Line { raw: l.s.clone(), s: groups(&g.chars().collect::<Vec<_>>()), w: 0.034, ..l.clone() }); } }
        let x = l.x.max(0.49); Some((Line { raw: l.s.clone(), s, x, w: (l.x + l.w - x).max(0.01), ..l.clone() }, gold))
    }
    /// nothing known: the text as it is, or a stand-in when it has no letters the rest of the program can see
    fn rest(&self, l: &Line) -> String { if l.s.chars().filter(|c| c.is_alphabetic()).count() >= 2 && norm(&l.s).len() < 3 { if caps(&l.s) { UNREAD.to_uppercase() } else { UNREAD.into() } } else { l.s.clone() } }

    fn line(&self, l: &Line) -> Option<String> {
        let s = l.s.as_str(); let num = |t: &str| money(t).unwrap_or_else(|| { let c: Vec<char> = t.chars().collect(); groups(&c) });
        // the Chinese word before a column's sum is often misread, but nothing else with a colon stands there
        if self.lang == "zh" && l.y > 0.205 && l.y < 0.25 && l.x < 0.66 && s.contains(['总', '计', '十']) && !s.contains(['%', '+', '％', '＋']) { if let Some((_, r)) = s.rsplit_once([':', '：']) { let r: String = r.chars().map(|c| match c { '乙' => '2', 'L' => '1', '》' | '，' => ',', c => c }).collect(); if r.chars().filter(|c| c.is_ascii_digit()).count() >= 2 { return Some(format!("TOTAL: {}", num(r.trim().trim_end_matches(|c: char| !c.is_ascii_digit())))); } } }
        if let Some(m) = money(s) { return Some(m); }
        let (k, at) = keyed(s); if k.is_empty() { return None; } let after = |n: usize| s[at.get(n).copied().unwrap_or(s.len())..].to_string();
        // the top bar: difficulty and round
        if l.x < 0.14 && l.y > 0.03 && l.y < 0.1 { if let Some(t) = self.diff(s) { return Some(t); } }
        if l.y < 0.1 && l.x > 0.28 && l.x < 0.72 { if let Some(t) = self.round(s) { return Some(t); } }
        // words of the shop that a number can follow
        if l.y > 0.19 && l.y < 0.26 { if let Some((0..=1, e)) = inside(&k, self.w("total")) { let r = s.split_once([':', '：']).map(|x| x.1.to_string()).unwrap_or_else(|| after(e)); return Some(format!("TOTAL: {}", num(r.trim()))); } }
        if let Some((_, e)) = inside(&k, self.w("reroll")) { let r = after(e); let kr = key(&r); return Some(if inside(&kr, self.w("free")).is_some() { format!("RE-ROLL SHOP FREE ({})", r.chars().filter_map(|c| c.to_digit(10)).next().unwrap_or(1)) } else { format!("RE-ROLL SHOP {}", num(r.trim_start_matches([':', '：', ' ']))).trim().to_string() }); }
        for w in ["offer", "craft"] { if inside(&k, self.w(w)).is_some() { return Some(self.en(w).to_uppercase()); } }
        for w in ["owned", "augments", "lives", "max_lives", "rarity_uncommon", "rarity_common", "rarity_rare", "rarity_legendary", "rarity_ancient", "rarity_eldritch"] { if k == self.w(w) { return Some(self.en(w).to_uppercase()); } }
        let shout = |en: &str| if caps(s) { en.to_uppercase() } else { en.to_string() };
        // names and the visitors' cards; the wear of the reader shows most in the small words, so those come after
        let small = ["owned", "augments", "lives", "max_lives", "rarity_uncommon", "rarity_common", "rarity_rare", "rarity_legendary", "rarity_eldritch"].iter().filter_map(|w| self.ui.get(*w)).map(|x| (&x.0, &x.1));
        if let Some((_, en)) = self.names.iter().find(|n| n.0 == k) { return Some(shout(en)); }
        let stat = s.contains([':', '：', '+', '＋']); if !stat || k.len() > 12 { if let Some((_, en)) = Self::best(&k, self.names.iter().map(|c| (&c.0, &c.1)).chain(self.cards.iter().map(|c| (&c.0, &c.1))).chain(small)) { return Some(shout(en)); } }
        if let Some(t) = self.stat(s) { return Some(t); }
        if k.starts_with(self.w("progress")) && s.contains('/') { return Some(format!("Progress {}", after(self.w("progress").len()).trim_start_matches([':', '：', ' ']))); }
        // "X received a Y souvenir"
        if let Some((a, b)) = inside(&k, &self.got.0) { if a > 0 && b < k.len() { let e = if self.got.1.is_empty() { k.len() } else { inside(&k[b..], &self.got.1).map(|x| b + x.0).unwrap_or(k.len()) }; if let Some((_, en)) = Self::best(&k[b..e], self.names.iter().map(|c| (&c.0, &c.1))) { return Some(format!("{} received a {en} souvenir!", s[..at[a]].trim())); } } }
        // "gain 30 Strength and lose 20 Agility": only the order of the two matters
        if l.y > 0.3 && l.y < 0.7 { let mut v: Vec<(usize, &str)> = ["strength", "agility", "intelligence"].iter().filter_map(|n| { let w = self.w(n); let w = &w[..if cjk(w) { w.len() } else { (w.len().max(5) - 2).min(w.len()) }]; k.windows(w.len().max(1)).position(|x| x == w).map(|i| (i, *n)) }).collect(); v.sort(); if !v.is_empty() { return Some(v.iter().map(|x| x.1).collect::<Vec<_>>().join(" ")); } }
        None
    }
    /// "УРОН: +20" -> "DAMAGE: +20"
    fn stat(&self, s: &str) -> Option<String> {
        // a label can have a dash or a colon of its own: the cut that fits best, and of those the last
        let (i, en) = s.char_indices().filter(|(_, c)| matches!(c, ':' | '：' | '+' | '＋' | '-' | '−' | '–')).filter_map(|(i, _)| { let k = key(&s[..i]); if k.len() < 2 { return None; } Self::best(&k, self.labels.iter()).map(|b| (b.0, std::cmp::Reverse(i), b.1)) }).min().map(|b| (b.1.0, b.2))?;
        let c: Vec<char> = s[i..].chars().collect(); Some(format!("{}: {}", en.to_uppercase(), worth(&c)))
    }
    fn diff(&self, s: &str) -> Option<String> {
        let d: String = s.chars().filter(|c| c.is_ascii_digit()).collect(); let k = key(&s.chars().filter(|c| !c.is_ascii_digit()).collect::<String>()); let mut v: Vec<&(Vec<char>, String)> = (1..=6).filter_map(|i| self.ui.get(&format!("diff_{i}"))).collect(); v.sort_by_key(|x| std::cmp::Reverse(x.0.len()));
        let en = Self::best(&k, v.iter().map(|x| (&x.0, &x.1))).map(|x| x.1).or_else(|| v.iter().find(|x| k.len() <= x.0.len() + 2 && inside(&k, &x.0).is_some()).map(|x| x.1.as_str()))?; Some(format!("{d} {}", en.to_uppercase()).trim().to_string())
    }
    fn round(&self, s: &str) -> Option<String> {
        let (k, at) = keyed(s); /* nothing else is ever written in front of the round, so worn letters there mean the same */ let up = if inside(&k, self.w("next")).is_some() || inside(&k, self.w("stage")).is_some_and(|x| x.0 >= 4) { "UP NEXT: " } else { "" }; let digits = |t: &str| t.chars().filter_map(|c| match c { '1'..='3' => c.to_digit(10), 'З' | 'з' => Some(3), 'I' | 'l' | '|' | 'І' => Some(1), _ => None }).collect::<Vec<_>>();
        let tail = |e: usize| s[at.get(e).copied().unwrap_or(s.len())..].to_string();
        let what = if inside(&k, self.w("grand")).is_some() { "GRAND FINALE".to_string() } else if inside(&k, self.w("encore")).is_some_and(|(i, e)| e - i > 3 || cjk(&k[i..e]) || e == k.len() && (i == 0 || !up.is_empty())) { "ENCORE".into() } // "Bis" is also in "Pedra do Abismo"
            else if let Some((_, e)) = inside(&k, self.w("side")) { format!("SIDESHOW {}", digits(&tail(e)).last().unwrap_or(&1)) }
            else { let st = inside(&k, self.w("stage")); let fin = inside(&k, self.w("finale")); // a finale has one number, and a real one counts before an I: "CONTINUACIÓN" has one too
                let all = match st { Some((_, e)) if fin.is_none() => digits(&tail(e)), _ => { let n: String = s.chars().filter(|c| matches!(c, '1'..='3' | 'З')).collect(); digits(if n.is_empty() { s } else { &n }) } }; match (st, fin, all.as_slice()) { (_, Some(_), [a, ..]) => format!("STAGE {a}: FINALE"), (Some(_), _, [a, b, ..]) => format!("STAGE {a}-{b}"), _ => return None } };
        Some(format!("{up}{what}"))
    }
}
