//! One screen of text -> what the shop offers. Works in the coordinates of a 16:9 screen; positions are fractions of its size.
//!
//! Every price in a shop is list price x one factor (1.00 to about 1.10, less with a discount), an augment adds a fixed amount by rarity,
//! and a column's TOTAL is what is left to pay. So a wrong or missing number can be found from the others, and a guess is never needed.
use crate::{data::*, text::*, tune};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Line { pub s: String, pub x: f64, pub y: f64, #[serde(default)] pub w: f64, #[serde(default)] pub h: f64, /// what stood there when Dota runs in another language
    #[serde(default, skip_serializing_if = "String::is_empty")] pub raw: String }
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Pin { #[serde(default)] pub x: f64, #[serde(default)] pub on: bool, #[serde(default)] pub aug: bool }
/// one look at the screen
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Screen { #[serde(default)] pub ar: f64, pub lines: Vec<Line>, #[serde(default)] pub pins: Vec<Pin>, #[serde(default)] pub icons: Vec<IconHit> }
/// a picture next to a line, matched to an item
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IconHit { pub i: usize, pub id: String }

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Aug { pub id: String, pub tier: usize, pub pen: Option<String> }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Part { pub id: String, pub price: i32, pub owned: bool, pub aug: Option<Aug>, pub y: f64, /// the card was seen, not only worked out from the total
    pub seen: bool }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Column { pub id: String, pub total: i32, pub parts: Vec<Part>, pub recipe: i32, pub recipe_y: f64, pub pinned: Option<bool>, /// the TOTAL as read
    pub shown: i32, /// centre of the title
    pub x: f64, /// the numbers add up
    pub sure: bool }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Offer { pub id: String, pub price: i32, pub was: i32, pub tier: usize, pub pen: Option<String>, pub x: f64, pub y: f64, pub lto: bool, pub sure: bool }
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShopRead { pub open: bool, pub factor: f64, pub cols: Vec<Column>, pub offers: Vec<Offer>, pub life: Option<i32>, pub life_max: bool, pub reroll: Option<(i32, i32)>, pub gold: Option<i32>,
    pub aug_pin: Option<bool>, /// a column title was there but could not be read
    pub unread: usize, /// price of the item in the "craftable from inventory" strip
    pub craft: Vec<i32>, /// where the cards of that strip are (middle), in the same order
    #[serde(default)] pub craft_at: Vec<(f64, f64)> }

struct L<'a> { s: &'a str, n: String, x: f64, y: f64, w: f64, icon: Option<&'a str> }
impl L<'_> { fn cx(&self) -> f64 { self.x + self.w / 2.0 } }

fn lines(sc: &Screen) -> Vec<L<'_>> {
    let k = if sc.ar > 0.5 { sc.ar / (16.0 / 9.0) } else { 1.0 };
    sc.lines.iter().enumerate().map(|(i, l)| L { s: &l.s, n: norm(&l.s), x: 0.5 + (l.x - 0.5) * k, y: l.y, w: l.w * k, icon: sc.icons.iter().find(|h| h.i == i).map(|h| h.id.as_str()) }).filter(|l| !l.n.is_empty() && (l.icon.is_some() || l.s != crate::tongue::BLANK)).collect()
}
/// back from 16:9 to the real screen
pub fn unscale(x: f64, ar: f64) -> f64 { if ar > 0.5 { 0.5 + (x - 0.5) * (16.0 / 9.0) / ar } else { x } }

fn tier(n: &str) -> usize { (1..5).find(|t| n == TIERS[*t] || (n.len() >= 4 && close(n, TIERS[*t]).is_some_and(|d| d <= 1))).unwrap_or(0) }
fn total(n: &str) -> bool { n.starts_with("total") || n.starts_with("tota1") || n.starts_with("t0tal") || n.starts_with("rotal") || n.starts_with("iotal") }

/// prices under a name: (now, was)
fn price(ls: &[L], x: f64, y0: f64, y1: f64, w: f64) -> Option<(i32, i32)> {
    let mut row: Vec<&L> = ls.iter().filter(|l| l.y > y0 && l.y < y1 && l.x > x - 0.008 && l.x < x + w && price_like(l.s)).collect();
    if row.is_empty() { return None; }
    row.sort_by(|a, b| a.x.total_cmp(&b.x));
    let t = row.iter().map(|l| l.s).collect::<Vec<_>>().join(" "); let v: Vec<i32> = numbers(&t).into_iter().filter(|n| *n >= 40).collect();
    // "2,354 v 1,870": the last number is what you pay; "500 A" alone is only the old price
    let cut = t.trim_end().ends_with(['A', 'V', 'v']);
    if cut && v.len() == 1 { return Some((0, v[0])); }
    v.last().map(|p| (*p, if v.len() > 1 { v[0] } else { 0 }))
}

/// every number of a line: "+1.5" -> 1.5
fn numbers_in(s: &str) -> Vec<f64> { s.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|x| x.trim_matches('.').parse().ok()).collect() }
/// an augment title at line `l` with its stat lines and rarity under it
fn augment(d: &Data, hero: &str, ls: &[L], l: &L) -> Option<(Aug, f64)> {
    if l.n.len() < 4 { return None; }
    let below: Vec<&L> = ls.iter().filter(|s| s.y > l.y + 0.008 && s.y < l.y + 0.105 && s.x > l.x - 0.012 && s.x < l.x + 0.09).collect();
    // Windows does not find the short rarity words in Chinese; the numbers of the augment tell the rarity then
    let tl = match below.iter().filter(|s| tier(&s.n) > 0 || s.n == "eldritch").min_by(|a, b| a.y.total_cmp(&b.y)) { Some(l) => (l.y, tier(&l.n).max(1)), None if d.game == "zh" => (l.y + 0.06, 0), None => return None };
    let t = tl.1;
    let st: Vec<(String, &str)> = below.iter().filter(|s| s.y < tl.0 && (s.s.contains(':') || s.s.contains('+') || s.s.contains('-'))).map(|s| (norm(s.s.split([':', '+', '-', '\u{2212}']).next().unwrap_or("")).trim_end_matches(|c: char| c.is_ascii_digit()).to_string(), s.s)).collect();
    let mut best: Option<(f64, &Affix, usize)> = None;
    for a in d.affixes.iter().filter(|a| a.pool != "EventNPC" && (a.hero.is_empty() || a.hero == hero)) {
        let Some(e) = close(&l.n, &a.key) else { continue };
        let hit = a.stats.iter().filter(|x| st.iter().any(|(k, _)| k.len() >= 3 && (close(k, &x.label).is_some() || (k.len() >= 5 && x.label.starts_with(k.as_str()))))).count();
        // without the label, a number only this augment can have will do
        let hit = if hit == 0 && t == 0 { a.stats.iter().filter(|x| (1..5).any(|t| { let v = x.tiers[t].abs(); v > 0.0 && st.iter().any(|(_, s)| numbers_in(s).contains(&v)) })).count() } else { hit };
        if hit == 0 && (a.pool != "Item" || t == 0) { continue; }
        let t = if t > 0 { t } else { let has = |t: usize| a.stats.iter().filter(|x| { let v = x.tiers[t].abs(); v > 0.0 && st.iter().any(|(_, s)| numbers_in(s).iter().any(|n| (n - v).abs() < 0.001)) }).count(); (1..5).rev().max_by_key(|t| has(*t)).unwrap_or(1) };
        // the shown numbers tell two augments with the same labels apart
        let val = a.stats.iter().filter(|x| { let v = x.tiers[t].abs(); v > 0.0 && st.iter().any(|(_, s)| s.contains(&format!("{}", v))) }).count();
        let sc = hit as f64 + 0.5 * val as f64 - 0.3 * (a.stats.len() as f64 - hit as f64) - 0.4 * e as f64;
        if best.as_ref().is_none_or(|b| sc > b.0) { best = Some((sc, a, t)); }
    }
    let (_, a, t) = best?;
    // an Eldritch weakness is written under the rarity
    let pen = ls.iter().find(|s| s.y > tl.0 + 0.012 && s.y < tl.0 + 0.036 && s.x > l.x - 0.012 && s.x < l.x + 0.03 && s.s.contains(':') && s.s.contains(['-', '\u{2212}'])).map(|s| s.s.split_whitespace().collect::<Vec<_>>().join(" "));
    Some((Aug { id: a.id.clone(), tier: t, pen }, tl.0))
}

/// the shop's price factor: the one most plain prices agree on. `last` breaks ties (it hardly moves within a run).
fn factor(v: &[(i32, i32)], last: f64) -> f64 {
    let mut best = (0.0, last);
    for i in 80..=130 { let f = i as f64 / 100.0; let hit = v.iter().filter(|(list, p)| ((*list as f64 * f).round() as i32 - p).abs() <= 1).count() as f64 + if (f - last).abs() < 0.005 { 0.5 } else { 0.0 } - (f - 1.0).abs() * 0.1; if hit > best.0 + 1e-9 { best = (hit, f); } }
    best.1
}

pub fn read(d: &Data, sc: &Screen, hero: &str, have: &[String], last_factor: f64) -> ShopRead {
    let ls = lines(sc); let mut r = ShopRead { factor: if last_factor > 0.0 { last_factor } else { 1.0 }, ..Default::default() };
    let rr = ls.iter().find(|l| l.n.contains("rerollshop") || l.n.contains("reroiishop") || (l.n.contains("roll") && l.n.contains("shop")));
    r.open = rr.is_some() || ls.iter().any(|l| l.n.contains("limitedtimeoffer")) || ls.iter().filter(|l| total(&l.n)).count() >= 2;
    if !r.open { return r; }
    if let Some(l) = rr {
        let t = l.s.to_lowercase(); let after = t.rsplit("shop").next().unwrap_or("").to_string();
        let near = ls.iter().find(|x| (x.y - l.y).abs() < 0.015 && x.x > l.x + l.w * 0.6 && x.x < l.x + l.w + 0.06 && price_like(x.s)).map(|x| x.s).unwrap_or("");
        if after.contains("free") { r.reroll = Some((0, numbers(&after).first().copied().unwrap_or(1).clamp(1, 9))); }
        else if let Some(c) = numbers(&after).into_iter().chain(numbers(near)).find(|c| (10..3000).contains(c)) { r.reroll = Some((c, 0)); }
        r.gold = ls.iter().filter(|x| (x.y - l.y).abs() < 0.02 && x.x < l.x && price_like(x.s)).filter_map(|x| numbers(x.s).last().copied()).next_back();
    }
    let aug_h = ls.iter().find(|l| l.y < 0.135 && l.y > 0.085 && l.n.starts_with("augment"));
    let lto_h = ls.iter().find(|l| l.n.contains("limitedtimeoffer")); let lives = ls.iter().find(|l| l.n == "lives" && l.y > 0.55);
    let right = aug_h.map(|a| a.x - 0.05).or(lto_h.map(|a| a.x - 0.03)).or(lives.map(|a| a.x - 0.06)).unwrap_or(0.99);

    // ---- columns: a title, TOTAL under it, the part cards under that ----
    struct C<'a> { id: Option<String>, x: f64, total: Option<i32>, l: Option<&'a L<'a>> }
    let mut cs: Vec<C> = Vec::new();
    for l in ls.iter().filter(|l| l.y > 0.085 && l.y < 0.14 && l.cx() < right && l.n.len() >= 3) {
        let id = find(&l.n, d.names.iter().filter(|(_, id)| d.buildable(id)).map(|(k, v)| (k.as_str(), v.as_str()))).map(String::from).or_else(|| l.icon.filter(|i| d.buildable(i)).map(String::from));
        let tot = |c: f64| ls.iter().filter(|t| t.y > 0.205 && t.y < 0.25 && total(&t.n) && (t.cx() - c).abs() < 0.055).min_by(|a, b| (a.cx() - c).abs().total_cmp(&(b.cx() - c).abs()));
        if l.n.contains("aghanimsshard") { continue; }
        if id.is_some() || tot(l.cx()).is_some() { cs.push(C { id, x: l.cx(), total: None, l: Some(l) }); }
    }
    for t in ls.iter().filter(|t| t.y > 0.205 && t.y < 0.25 && total(&t.n) && t.cx() < right) {
        let v = numbers(&t.s.chars().skip(5).collect::<String>()).last().copied().or_else(|| ls.iter().filter(|x| (x.y - t.y).abs() < 0.01 && x.x > t.x && x.x < t.x + t.w + 0.05 && price_like(x.s)).filter_map(|x| numbers(x.s).last().copied()).next());
        match cs.iter_mut().filter(|c| (c.x - t.cx()).abs() < 0.055).min_by(|a, b| (a.x - t.cx()).abs().total_cmp(&(b.x - t.cx()).abs())) {
            // Chinese titles are short and can have a stray sign in front, so the sum shows better where the column is
            Some(c) if d.game == "zh" => { c.total = v.filter(|v| *v >= 100); c.x = t.cx() + 0.005; }
            Some(c) => c.total = v,
            None => cs.push(C { id: None, x: t.cx(), total: v, l: None }),
        }
    }
    cs.sort_by(|a, b| a.x.total_cmp(&b.x)); cs.dedup_by(|b, a| (a.x - b.x).abs() < 0.03 && { if a.id.is_none() { a.id = b.id.take(); } a.total = a.total.or(b.total); true });

    struct Card<'a> { l: &'a L<'a>, price: Option<(i32, i32)>, owned: bool, aug: Option<Aug>, end: f64 }
    let mut cols: Vec<(C, Vec<Card>, Option<(i32, f64)>)> = Vec::new();
    for c in cs {
        let x0 = c.x - 0.0262; let _ = c.l;   // card texts start left of the centre
        let mut cards: Vec<Card> = Vec::new();
        for l in ls.iter().filter(|l| l.y > 0.262 && l.y < 0.76 && (l.x - x0).abs() < 0.021 && l.n.len() >= 4 && !l.s.contains(':') && !price_like(l.s) && tier(&l.n) == 0 && !["owned", "eldritch", "craftablefrominventory"].contains(&l.n.as_str())) {
            let owned = ls.iter().any(|o| o.y > l.y && o.y < l.y + 0.03 && (o.x - l.x).abs() < 0.03 && (o.n == "owned" || close(&o.n, "owned").is_some()));
            let ag = ls.iter().filter(|a| a.y > l.y + 0.038 && a.y < l.y + 0.062 && a.x > l.x - 0.042 && a.x < l.x - 0.024).find_map(|a| augment(d, hero, &ls, a));
            cards.push(Card { price: if owned { None } else { price(&ls, l.x, l.y + 0.009, l.y + 0.027, 0.075) }, owned, end: ag.as_ref().map(|a| a.1).unwrap_or(l.y), aug: ag.map(|a| a.0), l });
        }
        // the recipe scroll has a price and no name
        let bare = ls.iter().filter(|p| p.y > 0.27 && p.y < 0.76 && (p.x - x0).abs() < 0.03 && price_like(p.s) && !cards.iter().any(|c| p.y > c.l.y - 0.004 && p.y < c.l.y + 0.03)).filter_map(|p| numbers(p.s).last().map(|v| (*v, p.y))).next_back();
        cols.push((c, cards, bare));
    }
    // ---- price factor of this shop, from cards without an augment ----
    let mut plain = Vec::new();
    for (c, cards, bare) in &cols {
        for k in cards { if let (Some((p, was)), Some(id)) = (k.price, find(&k.l.n, d.names.iter().map(|(a, b)| (a.as_str(), b.as_str())))) { let prem = k.aug.as_ref().map(|a| tune::AUG_PREMIUM[a.tier]).unwrap_or(0); plain.push((d.cost(id) + prem, p)); if was > 0 { plain.push((d.cost(id), was)); } } }
        if let (Some((p, _)), Some(id)) = (bare, &c.id) { plain.push((d.items[id].recipe, *p)); }
        if let (Some(t), Some(id)) = (c.total, &c.id) { plain.push((d.cost(id), t)); }
    }
    r.factor = factor(&plain, r.factor); let f = r.factor; let zh = d.game == "zh";
    let ex = |list: i32| (list as f64 * f).round() as i32;

    for (c, cards, bare) in cols {
        let pinned = sc.pins.iter().filter(|p| !p.aug).map(|p| (0.5 + (p.x - 0.5) * if sc.ar > 0.5 { sc.ar / (16.0 / 9.0) } else { 1.0 }, p.on)).filter(|p| (p.0 - c.x).abs() < 0.05).min_by(|a, b| (a.0 - c.x).abs().total_cmp(&(b.0 - c.x).abs())).map(|p| p.1);
        // no readable title: the parts and the total can still tell which item it is
        let ids: Vec<String> = match c.id { Some(id) => vec![id], None => {
            let ps: Vec<&str> = cards.iter().filter_map(|k| find(&k.l.n, d.names.iter().map(|(a, b)| (a.as_str(), b.as_str()))).or(if zh { k.l.icon } else { None })).collect();
            if ps.len() < 2 { vec![] } else { d.items.values().filter(|i| i.variants.iter().any(|v| { let mut v: Vec<&str> = v.iter().map(|x| x.as_str()).collect(); ps.iter().all(|p| v.iter().position(|q| q == p).map(|k| { v.swap_remove(k); }).is_some()) })).map(|i| i.id.clone()).collect() } } };
        let mut best: Option<(i32, Column)> = None; let one = ids.len() == 1;
        for id in &ids { for v in &d.items[id].variants {
            // give every part of the recipe its card
            let mut left: Vec<&Card> = cards.iter().collect(); let mut bag = have.to_vec(); let mut parts = Vec::new(); let mut opts: Vec<Vec<(i32, i32)>> = Vec::new();   // (price, how unlikely)
            for p in v {
                let key = d.items.get(p).map(|i| i.key.as_str()).unwrap_or("");
                let at = left.iter().enumerate().filter_map(|(i, k)| close(&k.l.n, key).map(|e| (e, i)).or_else(|| (k.l.icon == Some(p.as_str())).then_some((3, i)))).min();
                let card = at.map(|(_, i)| left.remove(i)); let mine = bag.iter().position(|h| h == p);
                let owned = card.is_some_and(|k| k.owned); if let Some(i) = mine { bag.remove(i); }
                let aug = card.and_then(|k| k.aug.clone()); let e = ex(d.cost(p) + aug.as_ref().map(|a| tune::AUG_PREMIUM[a.tier]).unwrap_or(0));
                let mut o = Vec::new(); let base = d.cost(p);
                if owned { o.push((0, 0)); } else {
                    // the price of the part alone or with an augment of any rarity is exact, even when the augment itself was not read
                    let exact = |v: i32| tune::AUG_PREMIUM.iter().any(|m| (v - ex(d.cost(p) + m)).abs() <= 1);
                    match card.and_then(|k| k.price) { Some((p, _)) if p > 0 => { o.push((p, if exact(p) { 0 } else if p < e * 12 / 10 && p > e / 3 { 1 } else { 3 })); if (p - e).abs() > 1 { o.push((e, 2)); } /* price and augment both misread: TOTAL can still tell */ if aug.is_none() && !exact(p) { for m in &tune::AUG_PREMIUM[1..] { o.push((ex(base + m), 3)); } } }
                        _ => { o.push((e, if card.is_some() { 1 } else { 2 })); if aug.is_none() { for m in &tune::AUG_PREMIUM[1..] { o.push((ex(d.cost(p) + m), 3)); } } } }
                    if card.and_then(|k| k.price).is_none() { o.push((0, if mine.is_some() { 0 } else { 3 })); }
                }
                parts.push(Part { id: p.clone(), price: 0, owned, y: card.map(|k| k.l.y).unwrap_or(0.0), aug, seen: card.is_some() }); opts.push(o);
            }
            let rc = d.items[id].recipe; let e = ex(rc);
            opts.push(if rc == 0 { vec![(0, 0)] } else { match bare { Some((p, _)) if (p - e).abs() <= 1 => vec![(p, 0)], Some((p, _)) if p < e * 12 / 10 && p > e / 3 => vec![(p, 1), (e, 1)], _ => vec![(e, 1)] } });
            // the most likely set of prices that adds up to TOTAL
            let mut pick: Option<(i32, Vec<i32>)> = None; let mut ix = vec![0usize; opts.len()];
            'all: loop {
                let (mut sum, mut bad) = (0, 0); for (o, i) in opts.iter().zip(&ix) { sum += o[*i].0; bad += o[*i].1; }
                let fits = c.total.is_some_and(|t| (t - sum).abs() <= 3 || /* the first digit was not seen */ (zh && bad <= 1 && (100..1000).contains(&t) && sum > 1000 && (sum % 1000 - t).abs() <= 1)); let cost = if fits { bad } else { bad * 3 + 100 };
                if pick.as_ref().is_none_or(|p| cost < p.0) { pick = Some((cost, opts.iter().zip(&ix).map(|(o, i)| o[*i].0).collect())); }
                for k in 0..=ix.len() { if k == ix.len() { break 'all; } ix[k] += 1; if ix[k] < opts[k].len() { break; } ix[k] = 0; }
            }
            let (cost, ps) = pick.unwrap_or((999, vec![])); let miss = left.iter().filter(|k| k.price.is_some()).count() as i32;
            // adds up; or no usable TOTAL, but every single price is exactly what it should be
            let sure = (cost < 100 && (one || miss == 0)) || (cost == 100 && one && miss == 0);
            let n = parts.len(); for (p, v) in parts.iter_mut().zip(&ps) { p.price = *v; p.owned |= *v == 0; }
            let col = Column { id: id.clone(), total: ps.iter().sum(), shown: c.total.unwrap_or(0), recipe: ps.get(n).copied().unwrap_or(0), recipe_y: bare.map(|b| b.1).unwrap_or(0.0), parts, pinned, x: c.x, sure };
            let rank = cost + 4 * miss; if best.as_ref().is_none_or(|b| rank < b.0) { best = Some((rank, col)); }
        } }
        match best { Some((_, b)) if one || b.sure => r.cols.push(b), _ => r.unread += 1 }
        let _ = cards.iter().map(|c| c.end).count();
    }

    // ---- right side: augments, limited offers, life ----
    let near = |p: i32, list: i32, lo: f64| p as f64 >= list as f64 * f * lo && p as f64 <= list as f64 * f * 1.03 + 2.0;
    if let Some(h) = aug_h {
        r.aug_pin = sc.pins.iter().find(|p| p.aug).map(|p| p.on);
        for l in ls.iter().filter(|l| l.y > h.y + 0.02 && l.y < lto_h.map(|t| t.y).or(lives.map(|t| t.y)).unwrap_or(0.62) && l.x > h.x - 0.055 && l.x < h.x + 0.02 && !l.s.contains(':')) {
            let Some((a, y)) = augment(d, hero, &ls, l) else { continue };
            let p = ls.iter().filter(|p| p.y > y + 0.008 && p.y < y + 0.07 && p.x > h.x - 0.05 && p.x < h.x + 0.07 && price_like(p.s)).min_by(|a, b| a.y.total_cmp(&b.y)).and_then(|p| numbers(p.s).last().copied()).unwrap_or(0);
            // augments alone cost twice what they add to an item; with a weakness less
            let list = 2 * tune::AUG_PREMIUM[a.tier]; if r.offers.iter().any(|o| o.id == a.id) { continue; }
            r.offers.push(Offer { id: a.id, price: p, was: 0, tier: a.tier, pen: a.pen, x: h.cx(), y: l.y, lto: false, sure: p > 0 && near(p, list, 0.45) });
        }
    }
    if let Some(h) = lto_h {
        let end = lives.map(|t| t.y).unwrap_or(0.66);
        for l in ls.iter().filter(|l| l.y > h.y + 0.02 && l.y < end && (l.cx() - h.cx()).abs() < 0.075 && l.n.len() >= 4 && !price_like(l.s)) {
            let id = find(&l.n, d.souvs.values().map(|v| (v.key.as_str(), v.id.as_str())).chain(d.names.iter().map(|(a, b)| (a.as_str(), b.as_str())))).or(l.icon);
            let Some(id) = id else { continue }; let list = d.cost(id); if list == 0 || r.offers.iter().any(|o| o.id == id) { continue; }
            let (p, was) = price(&ls, h.x - 0.02, l.y + 0.012, l.y + 0.055, 0.13).unwrap_or((0, 0));
            r.offers.push(Offer { id: id.to_string(), price: p, was, tier: 0, pen: None, x: h.cx(), y: l.y, lto: true, sure: p > 0 && near(p, list, 0.4) });
        }
    }
    // Aghanim's Shard has a column of its own: title, one card, no TOTAL
    if let Some(h) = ls.iter().find(|l| l.y > 0.085 && l.y < 0.14 && l.cx() < right && l.n.contains("aghanimsshard")) {
        if let Some(c) = ls.iter().find(|l| l.y > 0.25 && l.y < 0.32 && l.n.contains("aghanimsshard") && (l.cx() - h.cx()).abs() < 0.05) { let list = d.cost("item_aghanims_shard");
            let (p, was) = price(&ls, c.x, c.y + 0.009, c.y + 0.027, 0.075).unwrap_or((0, 0)); r.offers.push(Offer { id: "item_aghanims_shard".into(), price: p, was, x: h.cx(), y: c.y, sure: p > 0 && near(p, list, 0.6), ..Default::default() }); } }
    if let Some(h) = lives {
        r.life_max = ls.iter().any(|l| l.y > h.y && l.n.contains("maxlives"));
        if !r.life_max { r.life = ls.iter().filter(|l| l.y > h.y + 0.06 && l.y < h.y + 0.125 && (l.cx() - h.cx()).abs() < 0.05 && price_like(l.s)).filter_map(|l| numbers(l.s).last().copied()).find(|p| (200..4000).contains(p)); }
    }
    // Portuguese has a heart instead of the word above it, so the price is known by its place: a number alone, not one in a description that covers the card
    else if d.game == "pt" { r.life_max = ls.iter().any(|l| l.y > 0.6 && l.n.contains("maxlives")); let at = |l: &L| aug_h.or(lto_h).map_or(l.cx() > 0.7 && l.cx() < 0.85, |h| (l.cx() - h.cx()).abs() < 0.03);
        if !r.life_max { r.life = ls.iter().filter(|l| l.y > 0.752 && l.y < 0.785 && at(l) && price_like(l.s) && numbers(l.s).len() == 1 && !l.s.contains(['/', '%', '+'])).filter_map(|l| numbers(l.s).last().copied()).find(|p| (200..4000).contains(p)); } }
    if let Some(c) = ls.iter().find(|l| l.n.contains("craftablefrom")) { (r.craft, r.craft_at) = ls.iter().filter(|l| (l.y - c.y).abs() < 0.05 && l.x > c.x + c.w * 0.5 && l.x < c.x + c.w + 0.25 && price_like(l.s)).flat_map(|l| numbers(l.s).into_iter().map(move |v| (v, l))).filter(|v| v.0 >= 50).map(|(v, l)| {
        // the price ends 40 units before the card does, and the card is 160 wide
        let wide = v.to_string().len() as f64 * 9.3 + if v > 999 { 4.5 } else { 0.0 }; (v, (l.x + (wide + 40.0 - 80.0) / 1920.0, l.y + 0.0075)) }).unzip(); }
    r
}
