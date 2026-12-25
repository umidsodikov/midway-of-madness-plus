//! Every text of the app has its Russian, Spanish and Chinese version.
use mom_core::{advise::*, data::Data, engine::*, tongue::*};
use std::collections::BTreeSet;
fn data(lang: &str) -> Data { let mut d = Data::from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").as_ref()); d.speak(lang, "en"); d }
fn marks(s: &str, a: char, b: char) -> BTreeSet<String> { s.split(a).skip(1).filter_map(|x| x.split_once(b).map(|x| x.0.to_string())).collect() }
fn known(en: &str) -> bool { phrases().contains_key(en) || words()["ui"].as_object().unwrap().values().any(|w| w["en"].as_str().is_some_and(|e| mom_core::text::norm(e) == mom_core::text::norm(en))) }

#[test] fn placeholders_and_names_are_kept() {
    let all: Vec<Data> = ["ru", "es", "zh", "pt"].map(data).into();
    for (en, p) in phrases() { for (i, t) in p.iter().enumerate() { assert!(!t.trim().is_empty(), "{en}"); assert_eq!(marks(en, '{', '}'), marks(t, '{', '}'), "{en}"); for n in marks(t, '[', ']') { assert!(all[i].known(&n).is_some_and(|x| !x.is_empty()), "no name for {n} in {en}"); } let s = all[i].tip(en); assert!(!s.contains('['), "{s}"); } }
}
/// the texts written as "..." behind these words in the code
#[test] fn every_text_in_the_code_has_a_translation() {
    let mut miss = BTreeSet::new(); let mut n = 0;
    for dir in ["src", "../app/src", "../app/src/linux", "../ui"] { for f in std::fs::read_dir(format!("{}/{dir}", env!("CARGO_MANIFEST_DIR"))).unwrap().flatten() { if f.path().ends_with("tongue.rs") || f.path().is_dir() || f.path().extension().is_some_and(|x| x == "ttf") { continue; } let t = std::fs::read_to_string(f.path()).unwrap();
        for w in ["tr(\"", "tr(&l, \"", "tr(lang, \"", "trf(lang, \"", "trf(&l, \"", "t_(\"", "&t(\"", "word(\"", "say(\"", " T(\"", "(T(\"", ",T(\"", "{T(\"", ":T(\"", "?T(\""] { for part in t.split(w).skip(1) { let mut s = String::new(); let mut c = part.chars(); while let Some(x) = c.next() { match x { '"' => break, '\\' => s.push(c.next().unwrap()), x => s.push(x) } } if s.is_empty() || s.contains("({") && f.path().ends_with("main.rs") { continue; } n += 1; if !known(&s) { miss.insert(s); } } } } }
    let d = data("en"); let s = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
    let mut more: Vec<String> = FEATURES.iter().flat_map(|f| [f.2, f.3, f.4]).chain(BARS).chain([ODDS, ODDS_PLAIN, ODDS_TITLE]).map(String::from).collect();
    for b in d.t["BOSSES"].as_array().unwrap() { for k in ["n", "st", "m", "tip"] { more.push(s(&b[k])); } } for g in d.t["GUIDE"].as_object().unwrap().values() { more.extend(g["tips"].as_array().into_iter().flatten().map(s)); } for e in d.t["ECON_SOUV"].as_object().unwrap().values() { if e["why"].is_string() { more.push(s(&e["why"])); } }
    for m in more { if !known(&m) { miss.insert(m); } } assert!(n > 150, "only {n} texts found"); assert!(miss.is_empty(), "{miss:#?}");
}
#[test] fn difficulties_and_the_win_rate_note() {
    for (l, five, nine) in [("en", "Puppet King", "Level 9"), ("ru", "Король кукол", "Уровень 9"), ("es", "Rey Marioneta", "Nivel 9"), ("zh", "木偶王", "9 级"), ("pt", "Rei Boneco", "Nível 9")] { let d = data(l); assert_eq!(d.diff(5), five); assert_eq!(d.diff(9), nine);
        for k in [1, 5, 6, 8, 12] { let (t, v) = odds(&d, k); let v: Vec<(&str, &str)> = v.iter().map(|x| (x.0, x.1.as_str())).collect(); let s = d.say(t, &v); assert!(!s.contains('{'), "{s}"); assert_eq!(l == "en", s.starts_with("On ") || s == ODDS_PLAIN, "{s}"); } let mut d = d; d.model["rates"] = serde_json::Value::Null; assert_eq!(odds(&d, 5).0, ODDS_PLAIN); assert_eq!(l == "en", d.tr(ODDS_PLAIN) == ODDS_PLAIN); }
}
#[test] fn the_settings_choose_the_languages() {
    let mut e = Engine::new(data("en"), Profile::default(), Run::default(), None); assert_eq!((e.d.lang.as_str(), e.d.game.as_str()), ("en", "en"));
    e.dota = "latam".into(); e.speak(); assert_eq!((e.d.lang.as_str(), e.d.game.as_str()), ("es", "latam")); assert!(e.d.tongue.is_some());
    e.act("text", "lang", &"ru".into()); assert_eq!((e.d.lang.as_str(), e.d.game.as_str()), ("ru", "latam")); e.act("text", "game_lang", &"zh".into()); assert_eq!((e.d.lang.as_str(), e.d.game.as_str()), ("ru", "zh"));
    e.renew(data("en")); assert_eq!((e.d.lang.as_str(), e.d.game.as_str()), ("ru", "zh")); e.act("text", "lang", &"".into()); e.act("text", "game_lang", &"en".into()); assert_eq!((e.d.lang.as_str(), e.d.game.as_str()), ("en", "en")); assert!(e.d.tongue.is_none());
}
