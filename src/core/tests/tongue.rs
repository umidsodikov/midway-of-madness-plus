//! Dota in Russian, Spanish and Chinese: every name and every kind of line must come out in English.
use mom_core::{data::Data, read::Line, text::norm, tongue::*};
fn data(lang: &str, game: &str) -> Data { let mut d = Data::from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").as_ref()); d.speak(lang, game); d }
fn at(s: &str, x: f64, y: f64) -> Line { Line { s: s.into(), x, y, w: 0.05, h: 0.012, ..Default::default() } }
fn one(d: &Data, s: &str, x: f64, y: f64) -> String { d.tongue.as_ref().unwrap().screen(vec![at(s, x, y)]).remove(0).s }

#[test] fn english_needs_nothing() { assert!(data("en", "en").tongue.is_none()); assert!(data("ru", "en").tongue.is_none()); assert_eq!(data("en", "ru").lang, "en"); }

#[test] fn every_name_is_found() {
    for g in ["ru", "es", "latam", "zh", "pt"] { let app = if g == "latam" { "es" } else { g }; let d = data(app, g); let (mut bad, mut n, mut worn, mut wrong) = (vec![], 0, 0, vec![]);
        let ids: Vec<String> = d.items.keys().cloned().chain(d.names.iter().map(|x| x.1.clone())).chain(d.heroes()).collect(); let same = |a: &str, id: &str| norm(a) == norm(&d.en(id)) || ids.iter().any(|o| norm(&d.en(o)) == norm(a) && key(&d.name(o)) == key(&d.name(id)));
        for id in &ids { let (en, lo) = (d.en(id), d.name(id)); if en.is_empty() || lo.is_empty() { continue; } n += 1; let got = one(&d, &lo.to_uppercase(), 0.3, 0.3); if !same(&got, id) { bad.push(format!("{id}: {lo} -> {got}, not {en}")); }
            // one letter read wrong: right, or not known, but never another name
            let c: Vec<char> = lo.to_uppercase().chars().collect(); if c.len() >= 5 { let mut w = c.clone(); let i = c.len() / 2; w[i] = if g == "zh" { '口' } else { 'W' }; let got = one(&d, &w.iter().collect::<String>(), 0.3, 0.3); if same(&got, id) { worn += 1; } else if g == "es" && !norm(&got).is_empty() && n % 12 == 0 { println!("  {} -> {got}, not {en}", w.iter().collect::<String>()); } else if ids.iter().any(|o| norm(&d.en(o)) == norm(&got)) { wrong.push(format!("{lo} -> {got}")); } } }
        println!("{g}: {n} names, {worn} found with a wrong letter, {} taken for another", wrong.len()); assert!(bad.is_empty(), "{g} {}: {bad:#?}", bad.len()); assert!(wrong.len() * 100 <= n, "{g}: {wrong:#?}"); }
}
#[test] fn every_number_line_is_found() {
    for g in ["ru", "es", "latam", "zh", "pt"] { let d = data("en", g); let app = data(if g == "latam" { "es" } else { g }, g); let mut bad = vec![];
        for (a, b) in d.affixes.iter().zip(&app.affixes) { for (x, y) in a.stats.iter().zip(&b.stats) { let lo = if g == "latam" { words()["latam"][&x.said[0]].as_str().unwrap_or(&y.show).to_string() } else { y.show.clone() }; if lo.is_empty() { continue; } let got = one(&d, &format!("{}: +20 %", lo.to_uppercase()), 0.3, 0.4); let (l, v) = got.split_once(": ").unwrap_or((&got, "")); if norm(l) != x.label || v != "+20%" { bad.push(format!("{lo} -> {got}, not {}", x.label)); } } }
        assert!(bad.is_empty(), "{g} {}: {:#?}", bad.len(), &bad[..bad.len().min(30)]); }
}
#[test] fn lines_of_the_shop() {
    for (g, s, y, want) in [
        ("ru", "ВСЕГО: 4 225", 0.23, "TOTAL: 4,225"), ("es", "TOTAL: 4.225", 0.23, "TOTAL: 4.225"), ("zh", "总计：4,225", 0.23, "TOTAL: 4,225"), ("ru", "Есть у вас", 0.6, "OWNED"), ("latam", "ADQUIRIDOS", 0.6, "OWNED"), ("zh", "已拥有", 0.6, "OWNED"),
        ("ru", "ОГРАНИЧЕННОЕ ПРЕДЛОЖЕНИЕ", 0.5, "LIMITED TIME OFFER"), ("es", "OFERTA POR TIEMPO LIMITAD0", 0.5, "LIMITED TIME OFFER"), ("zh", "限时特惠", 0.5, "LIMITED TIME OFFER"), ("ru", "МОЖНО СОЗДАТЬ ИЗ ИНВЕНТАРЯ", 0.8, "CRAFTABLE FROM INVENTORY"), ("zh", "可从物品栏合成", 0.8, "CRAFTABLE FROM INVENTORY"),
        ("ru", "ЗАМЕНИТЬ ТОВАРЫ: БЕСПЛАТНО (2)", 0.8, "RE-ROLL SHOP FREE (2)"), ("es", "RENOVAR TIENDA GRATIS (1)", 0.8, "RE-ROLL SHOP FREE (1)"), ("zh", "刷新商店 免费（3）", 0.8, "RE-ROLL SHOP FREE (3)"), ("zh", "刷新商店 500", 0.8, "RE-ROLL SHOP 500"), ("ru", "Примочки", 0.4, "AUGMENTS"), ("ru", "МАКСИМУМ ЖИЗНЕЙ", 0.4, "AT MAX LIVES"),
        ("ru", "4 225", 0.5, "4,225"), ("ru", "500 410", 0.5, "500 410"), ("ru", "2 ЗОО", 0.5, "2 3OO"), ("ru", "Золото", 0.4, "Take the Gold"), ("ru", "ЖУТКАЯ", 0.3, "ELDRITCH"),
        ("pt", "TOTAL: 4.225", 0.23, "TOTAL: 4.225"), ("pt", "No inventário", 0.6, "OWNED"), ("pt", "OFERTA POR TEMPO LIMITADO", 0.5, "LIMITED TIME OFFER"), ("pt", "FABRICÁVEL NO INVENTÁRIO", 0.8, "CRAFTABLE FROM INVENTORY"), ("pt", "RENOVAR LOJA GRÁTIS (2)", 0.8, "RE-ROLL SHOP FREE (2)"), ("pt", "Aprimoramentos", 0.4, "AUGMENTS"),
    ] { let d = data("en", g); assert_eq!(one(&d, s, 0.4, y).to_uppercase(), want.to_uppercase(), "{g} {s}"); }
}
#[test] fn the_top_bar() {
    for (g, s, want) in [("ru", "Далее: Раунд 1 — 2", "UP NEXT: STAGE 1-2"), ("es", "A CONTINUACIÓN: FASE 2-3", "UP NEXT: STAGE 2-3"), ("zh", "接下来：关卡 3-1", "UP NEXT: STAGE 3-1"), ("pt", "A SEGUIR: FASE 2-3", "UP NEXT: STAGE 2-3"), ("es", "A CONTINUACIÓN: FASE 2: FINAL", "UP NEXT: STAGE 2: FINALE"), ("latam", "A CONTINUACIÓN: FASE 1: FINAL", "UP NEXT: STAGE 1: FINALE"), ("ru", "ДАЛЕЕ: РАУНД 2: ФИНАЛ", "UP NEXT: STAGE 2: FINALE"), ("pt", "A SEGUIR: FASE 2: FINAL", "UP NEXT: STAGE 2: FINALE"), ("pt", "A SEGUIR: FASE 3: FINAL", "UP NEXT: STAGE 3: FINALE"), ("pt", "A SEGUIR: GRANDE FINAL", "UP NEXT: GRAND FINALE"), ("pt", "BIS", "ENCORE"), ("pt", "A SEGUIR: BIS", "UP NEXT: ENCORE"), ("pt", "PEDRA DO ABISMO", "CHASM STONE"), ("es", "ENCORE", "ENCORE"), ("ru", "Раунд 1: финал", "STAGE 1: FINALE"), ("es", "Fase 2: final", "STAGE 2: FINALE"), ("zh", "第 1 关：终章", "STAGE 1: FINALE"), ("pt", "Fase 2: final", "STAGE 2: FINALE"), ("ru", "ФИНАЛ ШОУ", "GRAND FINALE"), ("es", "GRAN FINAL", "GRAND FINALE"), ("zh", "盛大终场", "GRAND FINALE"), ("pt", "GRANDE FINAL", "GRAND FINALE"), ("ru", "САЙДШОУ 2", "SIDESHOW 2"), ("pt", "ATRAÇÃO SECUNDÁRIA 2", "SIDESHOW 2"), ("zh", "安可", "ENCORE"), ("pt", "BIS", "ENCORE")] { assert_eq!(one(&data("en", g), s, 0.45, 0.03), want, "{g} {s}"); }
    for (g, s, want) in [("ru", "ШУТ", "JESTER"), ("ru", "КОРОЛЬ КУКОЛ", "PUPPET KING"), ("es", "PAYASO", "CLOWN"), ("latam", "GUASÓN", "JOKER"), ("zh", "王牌小丑", "JOKER"), ("zh", "小丑", "CLOWN"), ("zh", "宫廷小丑", "JESTER"), ("zh", "花衣小丑", "HARLEQUIN"), ("ru", "7 БЕЗУМИЕ", "7 INSANITY"), ("pt", "PALHAÇO", "CLOWN"), ("pt", "REI BONECO", "PUPPET KING"), ("pt", "7 INSANIDADE", "7 INSANITY")] { assert_eq!(one(&data("en", g), s, 0.05, 0.06), want, "{g} {s}"); }
}
#[test] fn visitors_achievements_and_the_feed() {
    for g in ["ru", "es", "latam", "zh", "pt"] { let (d, app) = (data("en", g), data(if g == "latam" { "es" } else { g }, g)); for (k, v) in words()["ui"].as_object().unwrap() { let t = d.tongue.as_ref().unwrap(); let lo = v[g].as_str().unwrap();
        if k.starts_with("ach_") { assert_eq!(t.title(lo), v["en"].as_str(), "{g} {lo}"); assert_eq!(t.title(&lo.to_uppercase()), v["en"].as_str(), "{g} {lo}"); }
        if k == "got" { let id = d.names[3].1.clone(); let s = lo.replace("{who}", "Vasya").replace("{what}", &app.name(&id)); assert_eq!(one(&d, &s, 0.8, 0.5), format!("Vasya received a {} souvenir!", d.en(&id)), "{g} {s}"); } } }
    let d = data("en", "ru"); assert_eq!(one(&d, "Прогресс: 12 / 40", 0.5, 0.5), "Progress 12 / 40");
    // a title that takes two lines
    let v = d.tongue.as_ref().unwrap().screen(vec![at("Легендарная примочка", 0.4, 0.40), at("для сувенира", 0.4, 0.415)]); assert_eq!(v.len(), 2); assert_eq!(v[0].s, "Legendary Souvenir Augment"); assert_eq!(v[1].s, "");
    assert_eq!(one(&d, "Дает 30 силы и отнимает 20 ловкости", 0.4, 0.5), "strength agility"); assert_eq!(one(&data("en", "zh"), "获得30点智力，失去20点力量", 0.4, 0.5), "intelligence strength");
}
#[test] fn a_second_reader_for_the_english_names() {
    let d = data("ru", "ru"); let t = d.tongue.as_ref().unwrap();
    let v = t.both(vec![at("МТАИТУ ВООЗТЕК", 0.3, 0.3), at("Есть у вас", 0.3, 0.32), at("1 4SO", 0.3, 0.34), at("Обычный текст", 0.5, 0.5)], vec![at("VITALITY BOOSTER", 0.3, 0.3), at("ECTb y BaC", 0.3, 0.32), at("1,450", 0.3, 0.34), at("Desolator", 0.6, 0.3)]);
    assert_eq!(v.iter().map(|l| l.s.as_str()).collect::<Vec<_>>(), ["VITALITY BOOSTER", "Owned", "1,450", "zqxzq", "Desolator"].map(|s| if s == "Owned" { "OWNED" } else { s }));
}
/// the gold and the re-roll button, read as one line or without the first letters
#[test] fn the_re_roll_button() {
    let at = |s: &str, x: f64, w: f64| -> Line { serde_json::from_value(serde_json::json!({"s": s, "x": x, "y": 0.816, "w": w, "h": 0.013})).unwrap() };
    let see = |lang: &str, v: Vec<Line>, l: Vec<Line>| { let mut d = Data::from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").as_ref()); d.speak("en", lang); let s = mom_core::read::Screen { ar: 1.777, lines: d.tongue.as_ref().unwrap().both(v, l), ..Default::default() }; let r = mom_core::read::read(&d, &s, "", &[], 1.0); (r.gold, r.reroll) };
    assert_eq!(see("es", vec![at("2, 148 Réhovar tienda 137", 0.433, 0.139)], vec![]), (Some(2148), Some((137, 0))));
    assert_eq!(see("es", vec![at("3,308", 0.433, 0.034), at("ovar tienda 137", 0.502, 0.07)], vec![]), (Some(3308), Some((137, 0))));
    assert_eq!(see("es", vec![at("1,555", 0.433, 0.033), at("tienda GRATIS (2)", 0.523, 0.062)], vec![]), (Some(1555), Some((0, 2))));
    assert_eq!(see("ru", vec![at("2, пнить товары 137", 0.433, 0.139)], vec![at("2,1483aMeHHTb TOBapbI 137", 0.433, 0.139)]), (Some(2148), Some((137, 0))));
    assert_eq!(see("ru", vec![at("1 555", 0.433, 0.033), at("Заменить товары БЕСПЛАТНО (1)", 0.502, 0.083)], vec![]), (Some(1555), Some((0, 1))));
    assert_eq!(see("ru", vec![at("Заменить товары", 0.489, 0.06)], vec![at("137", 0.557, 0.014)]).1, Some((137, 0)));
    assert_eq!(see("zh", vec![at("2,148", 0.433, 0.034), at("刷新商店 137", 0.504, 0.068)], vec![]), (Some(2148), Some((137, 0))));
    assert_eq!(see("zh", vec![at("885", 0.433, 0.034), at("刷新商店 免费 (2)", 0.504, 0.068)], vec![]), (Some(885), Some((0, 2))));
}
/// a price and the augment under it both misread: the column's TOTAL still gives the price
#[test] fn total_repairs_a_price() {
    let l = |s: &str, x: f64, y: f64| Line { s: s.into(), x, y, w: 0.05, h: 0.012, ..Default::default() }; let d = Data::from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").as_ref());
    let see = |price: &str| { let s = mom_core::read::Screen { ar: 1.777, lines: vec![l("SOUL BOOSTER", 0.22, 0.119), l("TOTAL: 2,450", 0.228, 0.234), l("POINT BOOSTER", 0.236, 0.279), l(price, 0.236, 0.295), l("VITALITY BOOSTER", 0.236, 0.434), l("1,000", 0.236, 0.449), l("ENERGY BOOSTER", 0.236, 0.501), l("LIMITED TIME OFFER", 0.70, 0.276)], ..Default::default() };
        let r = mom_core::read::read(&d, &s, "npc_dota_hero_hoodwink", &["item_energy_booster".into()], 1.0); let c = r.cols.into_iter().next().unwrap(); (c.sure, c.parts.iter().map(|p| p.price).sum::<i32>()) };
    assert_eq!(see("1,200 A 1,450"), (true, 2450)); assert_eq!(see("1,200 A 11450"), (true, 2450));
}

/// what Windows really made of a Chinese shop: signs in two pieces, a sum in two lines, a name left out, no rarity word
#[test] fn chinese_shop() {
    let l = |s: &str, x: f64, y: f64, w: f64| Line { s: s.into(), x, y, w, h: 0.013, ..Default::default() }; let mut d = Data::from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").as_ref()); d.speak("zh", "zh"); let t = d.tongue.clone().unwrap();
    let whole = vec![l("振 魂 石", 0.218, 0.113, 0.033), l("， 。 、 讠 十 ： 2 ， 450", 0.183, 0.230, 0.101 /* as wide as Windows made another one */), l("密 林 奔 走", 0.203, 0.324, 0.03), l("活 力 之 球", 0.236, 0.43, 0.034), l("能 量 之 球", 0.236, 0.499, 0.036), l("^ 灵 匣", 0.535, 0.113, 0.032), l("总 计 ： 1 ，", 0.535, 0.232, 0.044), l("0 坚 韧 球", 0.521, 0.274, 0.057), l("一 箭 穿 心", 0.518, 0.39, 0.03), l("刷 新 商 店 137", 0.514, 0.815, 0.058)];
    let parts = vec![l("宝 冕", 0.551, 0.343, 0.017), l("限 时 特 惠", 0.699, 0.271, 0.033)]; let digits = vec![l("1,200 A 1,450", 0.236, 0.296, 0.05), l("+1.5", 0.257, 0.349, 0.014), l("1,000", 0.237, 0.449, 0.021), l("138e", 0.581, 0.235, 0.032), l("v 938", 0.57, 0.362, 0.021), l("+350", 0.553, 0.416, 0.015)];
    let lines = t.both(t.parts(whole, parts), digits); let has = |s: &str| lines.iter().find(|l| l.s == s); assert!(has("TOTAL: 1,138").is_some() && has("LIMITED TIME OFFER").is_some() && has("DIADEM").is_some(), "{lines:?}");
    let sum = has("TOTAL: 2,450").expect("sum"); assert!((sum.x - 0.216).abs() < 0.003); let i = lines.iter().position(|l| l.s == mom_core::tongue::BLANK).expect("the place of the missing name"); assert!((lines[i].x - 0.236).abs() < 0.002);
    let mut s = mom_core::read::Screen { ar: 1.777, lines, ..Default::default() }; s.icons.push(mom_core::read::IconHit { i, id: "item_point_booster".into() });
    let r = mom_core::read::read(&d, &s, "npc_dota_hero_hoodwink", &["item_energy_booster".into(), "item_pers".into()], 1.0); assert_eq!(r.cols.iter().map(|c| (c.id.as_str(), c.sure, c.total)).collect::<Vec<_>>(), [("item_soul_booster", true, 2450), ("item_phylactery", true, 1138)], "{:?}", r.cols);
    assert_eq!(r.cols[0].parts.iter().find_map(|p| p.aug.as_ref()).map(|a| a.tier), Some(1));
}
/// numbers on the screen of a visitor are no shop
#[test] fn chinese_visitor_is_no_shop() {
    let l = |s: &str, x: f64, y: f64| Line { s: s.into(), x, y, w: 0.03, h: 0.013, ..Default::default() }; let mut d = Data::from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").as_ref()); d.speak("zh", "zh"); let t = d.tongue.clone().unwrap();
    let s = mom_core::read::Screen { ar: 1.777, lines: t.both(vec![l("离 开", 0.638, 0.409)], vec![l("1,146", 0.203, 0.23), l("2,000", 0.427, 0.24)]), ..Default::default() }; assert!(!mom_core::read::read(&d, &s, "", &[], 1.0).open); assert!(s.lines.iter().any(|l| l.s == "LEAVE"));
}
/// read three times in a row above the portrait, never quite right
#[test] fn chinese_hero_names_are_known_from_half_their_signs() {
    let d = data("zh", "zh"); let t = d.tongue.as_ref().unwrap();
    for (s, id) in [("斧 王 斧 王 斧 王", "axe"), ("贤 習 黑 贤 習", "dark_seer"), ("军 团 指 亩 军 团 亩", "legion_commander"), ("昆 1 昆 卡", "kunkka"), ("凯 0 凯", "kez"), ("神 諭 者", "oracle")] { assert_eq!(t.hero(s), Some(d.en(&format!("npc_dota_hero_{id}")).as_ref()), "{s}"); }
    for s in ["", "0", "《 二 一", "遑 遑"] { assert_eq!(t.hero(s), None, "{s}"); }
}
/// The data files have English or European words for some things: Dota's Brazilian word, the one of the data files and English must all be understood.
#[test] fn brazilian_words_missing_in_the_data() {
    let d = data("pt", "pt"); for (br, en) in [("BOTAS DE FORÇA", "Force Boots"), ("CHIFRE DE MINOTAURO", "Minotaur Horn"), ("APOGEU", "Apex"), ("ESPADA PENTALAMINADA", "Penta-Edged Sword"), ("GUARDA-COSTAS", "Bodyguard"), ("AVAMBRAÇO", "Vambrace")] { for s in [br, en] { assert_eq!(one(&d, s, 0.3, 0.3).to_uppercase(), en.to_uppercase(), "{s}"); } }
    assert_eq!(d.name("item_dc_force_boots"), "Botas de Força");
    for (k, br) in words()["pt"]["labels"].as_object().unwrap() { let (en, old) = k.split_once('|').unwrap(); let want = one(&d, &format!("{}: +20", br.as_str().unwrap().to_uppercase()), 0.3, 0.4); assert!(want.ends_with(": +20"), "{br}: {want}"); for s in [en, old] { assert!(one(&d, &format!("{}: +20", s.to_uppercase()), 0.3, 0.4).ends_with(": +20"), "{s}"); } }
}
/// The time left in the shop: the Chinese reader writes a wide colon, so the one of the reader for Latin letters counts.
#[test] fn the_time_left_is_read_in_chinese() { let l = |s: &str| Line { s: s.into(), x: 0.49, y: 0.03, w: 0.02, h: 0.015, ..Default::default() }; let v = data("zh", "zh").tongue.as_ref().unwrap().both(vec![l("0：31")], vec![l("0:31")]); assert_eq!(v.iter().map(|x| x.s.as_str()).collect::<Vec<_>>(), ["0:31"]); }
