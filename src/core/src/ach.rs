//! Achievements read from Dota's own screen. Titles come with reader mistakes and with bits of the line above; every achievement is kept once.
use crate::text::norm;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ach { pub key: String, pub title: String, pub n: i64, pub m: i64, pub at: i64, /// what is in the list and already earned / still open (heroes, antiques, souvenirs)
    #[serde(default)] pub done: Vec<String>, #[serde(default)] pub todo: Vec<String> }

/// the achievements the app knows: key, title, words that must all be in the read title, right total (0 = any)
const KNOWN: [(&str, &str, &[&str], i64); 6] = [
    ("heroes", "Defeat Cogliacci on Puppet King or higher with every hero", &["everyhero", "higher"], 31),
    ("unlock", "Unlock every hero", &["unlock", "everyhero"], 22),
    ("souvenirs", "Collect every souvenir", &["everysouvenir"], 0),
    ("antiques", "Build different antiques", &["differentantique"], 0),
    ("all", "Complete every achievement", &["everyachievement"], 0),
    ("upgrades", "Earn 80 upgrade points", &["upgradepoints"], 80),
];
/// old versions saved these under their own names
fn alias(key: &str) -> Option<&'static str> { KNOWN.iter().map(|k| k.0).find(|k| *k == key) }

/// the title without a glued "PROGRESS 12 / 31 0" and other leftovers in front
pub fn clean(t: &str) -> String {
    let mut w: Vec<&str> = t.split_whitespace().collect();
    while let Some(f) = w.first() { let n = norm(f).replace('0', "o"); if n.is_empty() || n.starts_with("progress") || n.chars().all(|c| c.is_ascii_digit() || "oil".contains(c)) { w.remove(0); } else { break; } }
    w.join(" ")
}
/// one key per achievement, however its title was read
pub fn key(title: &str) -> Option<(String, String, i64)> {
    let c = clean(title); let n = norm(&c).replace("8o", "80"); let n = if n.contains("p0") || n.contains("0i") { n.replace('0', "o") } else { n }; if n.len() < 8 { return None; }   // "hero", "1/31": a piece of a title
    if let Some(k) = KNOWN.iter().find(|k| k.2.iter().all(|w| n.contains(w))) { return Some((k.0.into(), k.1.into(), k.3)); }
    Some((n, c, 0))
}
/// numbers that can be true: the reader likes to add a digit ("184" -> "1840")
/// `over`: the count may go past the goal, as in "23 / 22" for "Build 22 different antiques"
fn sane(n: i64, m: i64, real: i64, over: bool) -> Option<(i64, i64)> {
    let mut m = m; if real > 0 && m != real { if m / 10 == real || m == real * 10 + m % 10 { m = real } else { return None; } }
    if m > 400 && n * 10 < m { m /= 10; }
    if m <= 0 || n < 0 || n > if over { m + 10 } else { m } { None } else { Some((n, m)) }
}
pub type Book = BTreeMap<String, Ach>;

/// put one reading into the book; false when it can't be right or says nothing new
pub fn add(book: &mut Book, title: &str, n: i64, m: i64, at: i64, done: &[String], todo: &[String]) -> bool {
    let k = alias(title).map(|k| { let x = KNOWN.iter().find(|x| x.0 == k).unwrap(); (x.0.to_string(), x.1.to_string(), x.3) }).or_else(|| key(title)); let Some((mut k, t, real)) = k else { return false };
    let Some((n, m)) = sane(n, m, real, k == "antiques") else { return false };
    // the same unknown title with a misread letter
    if real == 0 && !book.contains_key(&k) { if let Some(o) = book.keys().find(|o| { let max = (k.len().min(o.len()) / 6).max(1); crate::text::lev(o.as_bytes(), k.as_bytes(), max) <= max || (k.len() >= 12 && o.len() >= 12 && (o.contains(&k) || k.contains(o.as_str()))) }) { k = o.clone(); } }
    let old = book.get(&k).cloned(); if old.as_ref().is_some_and(|o| o.at > at) { return false; }
    let whole = !done.is_empty() || !todo.is_empty(); let o = old.clone().unwrap_or_default();
    let e = Ach { key: k.clone(), title: if o.title.is_empty() { t } else { o.title }, n: if at == o.at { n.max(o.n) } else { n }, m, at, done: if whole { done.to_vec() } else { o.done }, todo: if whole { todo.to_vec() } else { o.todo } };
    let ch = old.as_ref() != Some(&e); book.insert(k, e); ch
}
/// a saved list of any age (older versions kept every misread title) -> each achievement once, the newest reading wins
pub fn tidy(old: impl IntoIterator<Item = (String, i64, i64, i64, Vec<String>, Vec<String>)>) -> Book {
    let mut v: Vec<_> = old.into_iter().collect(); v.sort_by_key(|x| x.3); let mut b = Book::new();
    for (t, n, m, at, d, o) in v { add(&mut b, &t, n, m, at, &d, &o); } b
}

#[cfg(test)]
mod t {
    use super::*;
    fn e(t: &str, n: i64, m: i64, at: i64) -> (String, i64, i64, i64, Vec<String>, Vec<String>) { (t.into(), n, m, at, vec![], vec![]) }
    #[test] fn worst3_every_achievement_once() {
        let b = tidy([e("PROGRESS 8/31 0 Earn 80 upgrade points", 55, 80, 1), e("PROGRESS 31 Earn 80 upgrade points", 57, 80, 2), e("Earn 80 upgrade points", 64, 80, 9), e("PROGRESS 12 / 31 0 Earn 80 upgrade points", 62, 80, 5), e("PR0GRESS I2 / 3l Earn 80 upgrade p0ints", 62, 80, 4),
            e("Defeat Cogliacci on King Difficulty or higher with every hero", 19, 31, 8), e("King Difficulty or higher with every hero", 8, 31, 1), e("hero", 14, 310, 7), e("heroes", 12, 31, 3), e("souvenirs", 90, 1840, 6),
            e("Collect every souvenir (Requires defeating the first boss to count)", 89, 1840, 5), e("Unlock every hero", 9, 22, 3), e("all", 23, 21, 4), e("Win 10 runs without losing a life", 3, 10, 4), e("Win 10 runs vvithout losing a life", 4, 10, 5)]);
        assert_eq!(b.keys().collect::<Vec<_>>().len(), 5, "{b:?}"); assert_eq!((b["upgrades"].n, b["heroes"].n), (64, 19)); assert_eq!((b["souvenirs"].n, b["souvenirs"].m), (90, 184)); assert!(b.values().all(|a| a.n <= a.m));
    }
    #[test] fn more_antiques_than_the_goal() { let mut b = Book::new(); assert!(add(&mut b, "Build 22 different antiques", 23, 22, 1, &[], &[])); assert_eq!((b["antiques"].n, b["antiques"].m), (23, 22)); assert!(!add(&mut b, "Unlock every hero", 23, 22, 1, &[], &[])); }
    #[test] fn worst3_live_readings_do_not_pile_up() { let mut b = Book::new(); for i in 0..40 { add(&mut b, &format!("PROGRESS {} / 31 0 Earn 80 upgrade points", i), 50 + i / 4, 80, i, &[], &[]); } assert_eq!(b.len(), 1); assert_eq!(b["upgrades"].n, 59); }
}
