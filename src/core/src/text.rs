//! Reading helpers: names and numbers as Windows' text reader returns them, with its usual mistakes.

/// lower case letters and digits only
pub fn norm(s: &str) -> String { s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect() }

/// letters the reader mixes up are made equal, so "0GRE" and "OGRE" compare as the same
fn fold(s: &str) -> Vec<u8> { s.bytes().map(|b| match b { b'0' => b'o', b'1' | b'l' | b'j' => b'i', b'5' => b's', b'8' => b'b', b => b }).collect() }

/// edit distance, stops early above `max`
pub fn lev<T: PartialEq>(a: &[T], b: &[T], max: usize) -> usize {
    if a.len().abs_diff(b.len()) > max { return max + 1; }
    let mut p: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut q = vec![i; b.len() + 1]; let mut low = i;
        for j in 1..=b.len() { q[j] = (p[j] + 1).min(q[j - 1] + 1).min(p[j - 1] + (a[i - 1] != b[j - 1]) as usize); low = low.min(q[j]); }
        if low > max { return max + 1; }
        p = q;
    }
    p[b.len()]
}

/// how far a read text is from a known name, or None when it is not that name. `n` and `name` are normalised.
pub fn close(n: &str, name: &str) -> Option<usize> {
    if n == name { return Some(0); }
    if name.len() < 4 || n.len() < 3 { return None; }
    let max = if name.len() >= 14 { 3 } else if name.len() >= 8 { 2 } else { 1 };
    let d = lev(&fold(n), &fold(name), max);
    if d <= max { return Some(d); }
    // the reader sometimes glues a mark in front ("- AGHANIM'S SCEPTER" -> "iaghanimsscepter") or cuts the end of a long name
    if name.len() >= 9 && n.len() >= name.len() && n.len() <= name.len() + 3 && n.ends_with(name) { return Some(1); }
    if n.len() >= 10 && name.len() > n.len() && name.starts_with(n) { return Some(2); }
    None
}

/// best match in a list of (normalised name, value); None when two different values are equally close
pub fn find<'a, T: PartialEq>(n: &str, names: impl Iterator<Item = (&'a str, T)>) -> Option<T> {
    let mut best: Option<(usize, T)> = None; let mut tie = false;
    for (k, v) in names { if let Some(d) = close(n, k) {
        match &best { Some((b, bv)) if d > *b || (d == *b && *bv == v) => {} Some((b, _)) if d == *b => tie = true, _ => { best = Some((d, v)); tie = false; } }
    } }
    if tie { None } else { best.map(|b| b.1) }
}

/// numbers of a price row. "1 ,284" -> 1284, "I ,020" -> 1020, "1,600 v 1,480" -> [1600, 1480], "A 1,605" -> [1605]
pub fn numbers(s: &str) -> Vec<i32> {
    let c: Vec<char> = s.chars().collect(); let mut t = String::new();
    for (i, &ch) in c.iter().enumerate() {
        let next = c[i + 1..].iter().find(|x| **x != ' '); let prev = t.trim_end().chars().last();
        let numeric = |x: Option<char>| x.map(|x| x.is_ascii_digit() || x == ',').unwrap_or(false);
        t.push(match ch {
            'I' | 'l' | '|' if numeric(next.copied()) => '1',
            'o' | 'O' if numeric(prev) => '0',
            '.' if c.get(i + 1).map(|x| x.is_ascii_digit()).unwrap_or(false) && c.get(i + 3).map(|x| x.is_ascii_digit()).unwrap_or(false) => ',',
            x => x });
    }
    // glue what a space split: "1 ,284", "1, 284"
    while t.contains(" ,") { t = t.replace(" ,", ","); }
    while t.contains(", ") { t = t.replace(", ", ","); }
    t.split(|c: char| !c.is_ascii_digit() && c != ',').filter_map(|x| { let d: String = x.chars().filter(|c| c.is_ascii_digit()).collect(); if d.is_empty() || d.len() > 6 { None } else { d.parse().ok() } }).collect()
}

/// is this line a price and nothing else
pub fn price_like(s: &str) -> bool {
    !s.contains(':') && !s.contains('%') && !s.contains('+') && s.chars().filter(|c| c.is_ascii_digit()).count() >= 2
        && s.chars().filter(|c| c.is_alphabetic() && !"IlOoAVv".contains(*c)).count() <= 1
}

/// thousands separator for texts: 4,650
pub fn gold(n: i32) -> String {
    let s = n.abs().to_string(); let mut o = String::new();
    for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push(','); } o.push(c); }
    if n < 0 { format!("-{o}") } else { o }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn numbers_with_reader_mistakes() {
        assert_eq!(numbers("I ,284"), [1284]); assert_eq!(numbers("A 1,605"), [1605]); assert_eq!(numbers("27354 V 1,870"), [27354, 1870]);
        assert_eq!(numbers("TOTAL: 5,564"), [5564]); assert_eq!(numbers("1 ,02O"), [1020]); assert_eq!(numbers("4.225"), [4225]); assert_eq!(gold(14650), "14,650");
    }
    #[test] fn names() {
        assert!(close("ogreaxe", "ogreaxe") == Some(0)); assert!(close("0greaxe", "ogreaxe").is_some());
        assert!(close("iaghanimsscepter", "aghanimsscepter").is_some()); assert!(close("sange", "yasha").is_none()); assert!(close("kaya", "yasha").is_none());
    }
}
