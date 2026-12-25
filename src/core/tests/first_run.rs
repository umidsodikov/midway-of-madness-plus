//! What the first real run with this version showed.
use mom_core::{build::*, data::*, engine::*, game::*, plan::*, read::*, recap::recap};
fn data() -> Data { Data::from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").as_ref()) }
const DAWN: &str = "npc_dota_hero_dawnbreaker";
const OWN: [&str; 4] = ["dawnbreaker_fire_wreath", "dawnbreaker_celestial_hammer", "dawnbreaker_luminosity_dc", "dawnbreaker_solar_guardian"];
fn dawn(level: i32, ranks: [i32; 4]) -> Game { Game { event: true, id: "1".into(), state: "game_in_progress".into(), hero: DAWN.into(), level, alive: true, skills: OWN.iter().zip(ranks).enumerate().map(|(i, (n, r))| Skill { name: n.to_string(), level: r, ult: i == 3 }).collect(), ..Default::default() } }

#[test] fn a_free_reroll_needs_gold_for_what_it_brings() {
    let d = data(); let shop = |g: i32| { let c = Ctx { hero: DAWN.into(), diff: 5, round: 8, gold: g, factor: 1.0, cap: 9, ..Default::default() }; plan(&d, &c, &Build::default(), &ShopRead { open: true, factor: 1.0, reroll: Some((0, 2)), ..Default::default() }, &[]) };
    assert!(shop(148).iter().all(|s| s.kind != Kind::Reroll)); assert!(shop(0).iter().all(|s| s.kind != Kind::Reroll)); assert!(shop(900).iter().any(|s| s.kind == Kind::Reroll));
}
#[test] fn skills_carry_dotas_own_names() {
    let mut e = Engine::new(data(), Profile::default(), Run::default(), None); e.game(1000, dawn(1, [0; 4])); let v = e.view(1000); assert_eq!(v["skills"]["list"][0]["name"], "Starbreaker");
    for (h, o) in e.d.skills.as_object().unwrap() { for s in o["o"].as_array().into_iter().flatten() { let s = s.as_str().unwrap(); assert!(e.d.official(s).is_some(), "{h}: {s}"); } }
}
#[test] fn a_souvenir_for_the_ultimate_puts_it_first() {
    let learn = |souv: &str, lvl: i32, ranks: [i32; 4]| { let mut e = Engine::new(data(), Profile::default(), Run::default(), None); e.game(1000, dawn(1, [0; 4])); if !souv.is_empty() { e.act("souv", &format!("{REL}{souv}"), &true.into()); } e.game(2000, dawn(lvl, ranks)); e.skills().next.unwrap_or_default() };
    assert_eq!(learn("pulsar_explosion", 1, [0; 4]), OWN[3]); assert_eq!(learn("gleaming_hammer", 1, [0; 4]), OWN[3]); assert_ne!(learn("", 1, [0; 4]), OWN[3]);
    assert_eq!(learn("pulsar_explosion", 6, [2, 1, 1, 1]), OWN[3]); assert_eq!(learn("pulsar_explosion", 18, [4, 4, 4, 3]), OWN[3]); assert_ne!(learn("gleaming_hammer", 18, [4, 4, 3, 3]), OWN[3]);   // only the first of the two adds a rank
    let mut e = Engine::new(data(), Profile::default(), Run::default(), None); for (l, r) in [(1, [0; 4]), (3, [1, 1, 0, 1]), (6, [2, 1, 1, 1])] { e.game(l as i64 * 1000, dawn(l, r)); } assert_eq!(e.skills().next.unwrap(), OWN[3]);   // the souvenir was not seen, the early ultimate gives it away
}
#[test] fn the_last_run_stays_on_show() {
    let mut e = Engine::new(data(), Profile { diff: 5, ..Default::default() }, Run::default(), None); let bag = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    e.game(1000, dawn(1, [0; 4])); e.game(2000, Game { alive: false, ..dawn(2, [1, 0, 0, 0]) }); e.game(3000, Game { items: bag(&["item_satanic"]), ..dawn(3, [1, 0, 0, 0]) }); assert!(e.view(3000)["recap"].is_null());
    e.game(4000, Game { won: Some(true), state: "post_game".into(), items: bag(&["item_satanic"]), ..dawn(3, [1, 0, 0, 0]) }); let v = e.view(4000); assert_eq!(v["state"], "done"); assert_eq!((&v["recap"]["won"], &v["recap"]["deaths"]), (&true.into(), &1.into()));
    // a new start of the app, no game: it is still there
    let p: Profile = serde_json::from_str(&serde_json::to_string(&e.p).unwrap()).unwrap(); let e = Engine::new(data(), p, Run::default(), None); assert_eq!(e.view(5000)["recap"]["hero"]["name"], "Dawnbreaker");
}
#[test] fn the_recap_tells_good_from_bad() {
    let d = data(); let shop = |round, left, worth, bought: &[&str]| ShopLog { round, gold: 3000, left, worth, bought: bought.iter().map(|s| s.to_string()).collect(), ..Default::default() }; let name = |i: &str| serde_json::json!({"id": i});
    let r = Run { hero: DAWN.into(), diff: 5, round: 12, won: Some(false), counted: true, deaths: vec![3, 7, 7, 7, 9], items: vec!["item_satanic".into()], shops: vec![shop(7, 2000, 4000, &[]), shop(8, 100, 12000, &["item_boots"])], ..Default::default() };
    let v = recap(&d, &r, &[], &name); let s = v["bad"].to_string(); assert!(!s.contains("4,000") && s.contains("2,000 gold") && s.contains("Stage 2-2 (3)"), "{s}"); assert!(v["good"].to_string().contains("Satanic"));
    // gold that finished an item in the next shop was well kept
    let r = Run { shops: vec![shop(7, 2000, 11000, &[]), shop(8, 100, 14000, &["item_satanic"])], ..r }; assert!(!recap(&d, &r, &[], &name)["bad"].to_string().contains("next shop"));
}
/// parts are sold with an augment inside: what was paid above the value of the bag is shown, and a stage that could not be read is not listed twice
#[test] fn the_recap_counts_gold_in_augments() {
    let d = data(); let shop = |round, gold, left, worth| ShopLog { round, gold, left, worth, ..Default::default() };
    let r = Run { hero: DAWN.into(), diff: 1, round: 14, won: Some(true), shops: vec![shop(2, 1116, 416, 950), shop(3, 1713, 163, 2150), shop(13, 4637, 112, 5000), shop(13, 5287, 268, 7000)], ..Default::default() };
    let v = recap(&d, &r, &[], &|i: &str| serde_json::json!({"id": i})); let s = v["shops"].as_array().unwrap(); assert_eq!(s.iter().map(|x| x["beside"].as_i64().unwrap()).collect::<Vec<_>>(), [250, 600, 2275, 5294]); assert_eq!(s[3]["round"], 14); assert_eq!(v["beside"], 5294);
}
#[test] fn a_worn_grand_finale_is_read() { let l = Line { s: "up NEXT: CRAND FINALE".into(), x: 0.4615, y: 0.0676, w: 0.08, h: 0.01, ..Default::default() }; assert_eq!(round_of(&Screen { ar: 16.0 / 9.0, lines: vec![l], ..Default::default() }), Some((14, true))); }
#[test] fn something_still_missing_only_breaks_a_tie() {
    let d = data(); for h in d.heroes() { let c = Ctx { hero: h, diff: 5, round: 1, factor: 1.0, cap: 9, ..Default::default() }; let all = Ctx { coll: d.antiques.iter().cloned().collect(), ..c.clone() }; let score = |b: &Build| b.goals.iter().map(|g| g.points).sum::<f64>(); let (a, b) = (score(&choose(&d, &c, None)), score(&choose(&d, &all, None))); assert!(a >= b - 1.6, "{}: {a} against {b}", c.hero); }
}
#[test] fn pieces_of_finale_are_read() { let s = |t: &str| round_of(&Screen { ar: 16.0 / 9.0, lines: vec![Line { s: t.into(), x: 0.47, y: 0.05, w: 0.1, h: 0.02, ..Default::default() }], ..Default::default() }).map(|r| r.0); assert_eq!((s("UP NEXT: STACE 1: LE"), s("UP NEXT: STACE 1: Flu"), s("STAGE 1-1"), s("STAGE 2: FINALE")), (Some(4), Some(4), Some(1), Some(9))); }
#[test] fn more_options_and_late_items_are_on_the_page() {
    let mut e = Engine::new(data(), Profile { diff: 5, ..Default::default() }, Run::default(), None); e.game(1000, Game { gold: 900, ..dawn(1, [0; 4]) }); let v = e.view(1000); let now = v["building"]["id"].clone();
    let o = v["options"].as_array().unwrap(); assert!(o.len() >= 3 && o.iter().all(|x| x["id"] != now && !x["parts"].as_array().unwrap().is_empty()), "{o:?}");
    let l = v["late"].as_array().unwrap(); assert!(l.len() >= 8 && l.windows(2).all(|w| w[0]["win"].as_i64() >= w[1]["win"].as_i64())); for h in e.d.heroes() { assert!(e.d.late[&h].len() >= 5, "{h}"); }
    e.p.set.insert("more_options".into(), false); e.p.set.insert("late_items".into(), false); let v = e.view(1000); assert!(v["options"].is_null() && v["late"].is_null());
}
#[test] fn antiques_say_what_they_give() {
    let mut d = data(); for l in ["en", "ru", "es", "zh", "pt"] { d.lang = l.into(); for a in &d.antiques { assert!(!d.gives(a).is_empty(), "{l} {a}"); } }
    d.lang = "en".into(); assert_eq!(d.gives("item_dc_elven_tunic").len(), 4); assert!(d.gives("item_dc_elven_tunic").contains(&"+30% Evasion".to_string())); assert!(d.gives("item_necronomicon_3").contains(&"+20 Strength".to_string()) && d.gives("item_necronomicon").contains(&"+8 Strength".to_string()));
    assert!(d.gives("item_dc_trident").iter().all(|x| !x.starts_with("+0")) && d.gives("item_treads_of_ermacor").iter().all(|x| !x.contains(".0")));
    let mut e = Engine::new(d, Profile::default(), Run::default(), None); let b = e.book(); let a = b["antiques"].as_array().unwrap(); assert!(a.iter().all(|x| !x["gives"].as_array().unwrap().is_empty() && !b["does"][x["id"].as_str().unwrap()].is_null() && !b["does"][x["parts"][0]["id"].as_str().unwrap()].is_null()));
    e.p.set.insert("antique_text".into(), false); let b = e.book(); assert!(b["antiques"][0]["gives"].is_null() && b["does"].is_null());
}
#[test] fn team_items_are_shown_and_can_be_ticked() {
    let mut e = Engine::new(data(), Profile { diff: 5, ..Default::default() }, Run::default(), None); e.game(1000, Game { gold: 900, ..dawn(1, [0; 4]) }); e.act("mate", "npc_dota_hero_oracle", &true.into());
    let on = |e: &Engine, k: &str| { let v = e.view(1000); v["team"]["has"].as_array().unwrap().iter().find(|x| x["key"] == k).unwrap()["on"] == true }; let planned = |e: &Engine, id: &str| e.run.build.as_ref().unwrap().goals.iter().any(|g| g.id == id);
    // every item of the list that a build wants leaves it once the team has it, and may come back
    let mut left = 0; for g in e.d.t["TEAM_AURA"].as_array().unwrap().clone() { let k = g["k"].as_str().unwrap(); assert!(!on(&e, k)); let ids: Vec<&str> = g["ids"].as_array().unwrap().iter().map(|i| i.as_str().unwrap()).collect(); let was = ids.iter().any(|i| planned(&e, i)); assert!(e.act("teamhas", k, &true.into())); assert!(on(&e, k) && !ids.iter().any(|i| planned(&e, i)), "{k}"); left += was as i32; e.act("teamhas", k, &false.into()); assert!(!on(&e, k)); } let _ = left;
    // read from the screen: ticked by itself, a click takes it back
    e.run.team_has.clear(); e.run.mate_items.insert("npc_dota_hero_oracle".into(), vec!["item_guardian_greaves".into()]); assert!(on(&e, "heal")); let v = e.view(1000); let h = v["team"]["has"].as_array().unwrap().iter().find(|x| x["key"] == "heal").unwrap().clone(); assert_eq!((&h["who"], &h["name"]), (&"Oracle".into(), &"Guardian Greaves".into()));
    e.act("teamhas", "heal", &false.into()); assert!(!on(&e, "heal")); assert!(!e.act("teamhas", "nothing", &true.into()));
    e.p.set.insert("team_items".into(), false); assert!(e.view(1000)["team"]["has"].is_null());
}
#[test] fn started_in_the_middle_of_a_run_the_first_shop_shows_one_plan() {
    // the round is far from what the app thought, so it is only believed at the second look; the plan has to wait for it
    let l = |s: &str, x: f64, y: f64, w: f64| Line { s: s.into(), x, y, w, h: 0.012, ..Default::default() };
    let sc = Screen { ar: 16.0 / 9.0, lines: vec![l("UP NEXT: STAGE 2-3", 0.469, 0.068, 0.061), l("SOUL BOOSTER", 0.22, 0.116, 0.085), l("TOTAL: 2,450", 0.228, 0.234, 0.057), l("POINT BOOSTER", 0.236, 0.278, 0.06), l("1,450", 0.26, 0.295, 0.025), l("VITALITY BOOSTER", 0.236, 0.432, 0.069), l("1,000", 0.236, 0.449, 0.021), l("ENERGY BOOSTER", 0.236, 0.501, 0.066),
        l("QUICKENING CHARM", 0.374, 0.116, 0.107), l("TOTAL: 600", 0.389, 0.235, 0.049), l("PERSEVERANCE", 0.394, 0.28, 0.057), l("600", 0.422, 0.35, 0.02), l("PHYLACTERY", 0.545, 0.116, 0.066), l("TOTAL: 1,138", 0.542, 0.235, 0.06), l("PERSEVERANCE", 0.551, 0.28, 0.057), l("DIADEM", 0.551, 0.345, 0.029), l("938", 0.57, 0.362, 0.021), l("200", 0.58, 0.504, 0.013), l("Re-roll Shop 137", 0.504, 0.817, 0.082)], ..Default::default() };
    let mut e = Engine::new(data(), Profile { diff: 5, ..Default::default() }, Run::default(), None);
    e.game(1000, Game { hero: "npc_dota_hero_hoodwink".into(), level: 12, clock: 900, gold: 2148, skills: vec![], items: ["item_force_staff", "item_lesser_crit", "item_bracer", "item_pers", "item_boots", "item_energy_booster"].map(String::from).to_vec(), ..dawn(12, [0; 4]) });
    for i in 0..5 { e.screen(2000 + i * 300, &sc, &Extra::default(), Some(true)); }
    let plans: Vec<&String> = e.log.iter().filter(|l| l.starts_with("plan (")).collect(); assert_eq!((e.run.round, plans.len()), (8, 1), "{plans:?}");
}
/// an augment is shown on the item that was built from the part it was put in
#[test] fn augments_stay_with_their_item() {
    let d = data(); let aug = |on: &str| OwnAug { id: d.affixes[0].id.clone(), tier: 1, on: Some(on.into()) };
    let r = Run { hero: DAWN.into(), diff: 1, round: 9, won: Some(true), items: vec!["item_satanic".into(), "item_phase_boots".into()], augs: vec![aug("item_phase_boots"), aug("item_blades_of_attack"), aug("item_cloak")], ..Default::default() };
    let v = recap(&d, &r, &[], &|i: &str| serde_json::json!({"id": i})); assert_eq!(v["augments"].as_array().unwrap().iter().map(|a| a["on"].as_u64()).collect::<Vec<_>>(), [Some(1), Some(1), None]);
}
/// the row next to the gold tells every souvenir, whatever gave it; it counts for the collection after the first boss
#[test] fn every_souvenir_is_kept() {
    let line = |s: &str, x, y| Line { s: s.into(), x, y, w: 0.05, h: 0.015, ..Default::default() }; let id = |s: &str| format!("{REL}{s}");
    let sc = |who: &str, stage: &str| Screen { ar: 1.777, lines: vec![line(who, 0.35, 0.85), line(stage, 0.48, 0.07)], ..Default::default() }; let row = |v: &[&str]| Extra { souvs: v.iter().map(|s| s.to_string()).collect(), ..Default::default() };
    let mut e = Engine::new(data(), Profile::default(), Run::default(), None); let hero = "npc_dota_hero_mars".to_string();
    e.game(0, Game { event: true, id: "1".into(), state: "game_in_progress".into(), hero, level: 1, gold: 100, alive: true, ..Default::default() }); e.run.mates = vec!["npc_dota_hero_lina".into()]; let mut t = 0;
    let mut see = |e: &mut Engine, who: &str, stage: &str, v: &[&str]| for _ in 0..3 { t += 600; e.screen(t, &sc(who, stage), &row(v), Some(false)); };
    let (a, b, c) = (id("colosseum"), id("boomstick"), id("gatling_core")); let pair = format!("{}|{}", id("proximity_mine"), id("bombastic_ordnance"));
    see(&mut e, "MARS", "STAGE 1-2", &[&a]); assert_eq!(e.run.souvs, [a.clone()]); assert!(!e.p.coll.contains(&a));
    see(&mut e, "LINA", "STAGE 1-3", &[&c]); see(&mut e, "", "STAGE 1-3", &[&c]); assert_eq!(e.run.souvs.len(), 1);
    see(&mut e, "MARS", "STAGE 1-FINALE", &[&a, &b]); see(&mut e, "MARS", "SIDESHOW 1", &[&b, &pair]); assert_eq!(e.run.souvs, [a.clone(), b.clone(), id("proximity_mine")]); assert!(e.run.souvs.iter().all(|s| e.p.coll.contains(s)));
    e.act("coll", &a, &serde_json::json!(false)); see(&mut e, "MARS", "SIDESHOW 1", &[&a, &b]); assert!(!e.p.coll.contains(&a));
}
/// the last run is for the time between two games: from the hero pick on it makes room
#[test] fn the_last_run_hides_while_a_game_is_on() {
    let mut e = Engine::new(data(), Profile::default(), Run::default(), None); e.game(1000, dawn(1, [0; 4])); e.game(2000, Game { won: Some(true), state: "post_game".into(), ..dawn(3, [1, 0, 0, 0]) }); assert!(!e.view(2000)["recap"].is_null());
    e.game(3000, Game::default()); let v = e.view(3000); assert!(!v["recap"].is_null() && !v["build"].is_null() && !v["skills"].is_null());   // the menu: the last run and the usual cards
    let next = |state: &str, hero: &str| Game { event: true, id: "2".into(), state: state.into(), hero: hero.into(), level: 1, alive: true, ..Default::default() };
    for (i, (s, h)) in [("wait_for_players_to_load", ""), ("hero_selection", ""), ("strategy_time", DAWN), ("pre_game", DAWN), ("game_in_progress", DAWN)].into_iter().enumerate() { let t = 4000 + i as i64 * 1000; e.game(t, next(s, h)); assert!(e.view(t)["recap"].is_null(), "{s}"); }
    assert_eq!(e.view(9000)["state"], "run"); e.game(10000, Game::default()); assert!(!e.view(10000)["recap"].is_null());
}
#[test] fn an_added_picture_only_adds() {
    let mut e = Engine::new(data(), Profile::default(), Run::default(), None); let id = |s: &str| format!("{REL}{s}"); let l = |v: &[&str]| v.iter().map(|s| id(s)).collect::<Vec<_>>(); e.p.coll.insert(id("boomstick"));
    let v = e.picture(1000, &[("souvenirs".into(), 2, 4, vec![], vec![]), ("souvenirs".into(), 2, 4, l(&["colosseum", "gatling_core"]), l(&["boomstick", "sea_legs"]))]); assert_eq!((v.len(), &v[0]["read"], &v[0]["new"]), (1, &4.into(), &2.into())); assert_eq!(e.p.coll.len(), 3); assert_eq!(e.p.ach["souvenirs"].n, 2);
    e.picture(2000, &[("souvenirs".into(), 1, 4, l(&["colosseum"]), l(&["gatling_core", "boomstick", "sea_legs"]))]); assert_eq!((e.p.ach["souvenirs"].n, e.p.coll.len()), (2, 3));   // an older one
    e.picture(3000, &[("souvenirs".into(), 3, 4, l(&["sea_legs", "tailwind", "curiosity", "overload", "tag_team"]), vec![])]); assert_eq!(e.p.coll.len(), 3);   // more than the game counts
}
#[test] fn everything_says_what_it_does() {
    let mut d = data(); let cd = "item_dark_carnival_affix_mars_gods_rebuke_dc_AbilityCooldown_AbilityManaCost";
    assert_eq!(d.does(cd, 1), "Cooldown: -10%\nMana Cost: -7%"); assert_eq!(d.does("item_dark_carnival_affix_mars_arena_of_blood_dc_spear_damage", 0), "Spear damage: +80 / +120 / +160 / +200"); assert!(d.does("item_dark_carnival_affix_item_stat_bonus", 2).ends_with("by 50%."));
    for l in ["en", "ru", "es", "zh", "pt"] { d.lang = l.into(); for a in &d.affixes { assert!(!d.does(&a.id, 4).is_empty(), "{l} {}", a.id); } for i in d.items.keys().chain(d.souvs.keys()).filter(|i| d.cost(i) > 0) { assert!(!d.does(i, 0).is_empty(), "{l} {i}"); } }
}
#[test] fn a_late_item_shows_how_it_is_built_and_the_bag_stays_after_the_run() {
    let mut e = Engine::new(data(), Profile { diff: 5, ..Default::default() }, Run::default(), None); let g = Game { gold: 900, ..dawn(1, [0; 4]) }; e.game(1000, g); let v = e.view(1000);
    for o in v["late"].as_array().unwrap() { let h = &o["how"][0]; assert_eq!(h["id"], o["id"]); let sum: i64 = h["parts"].as_array().unwrap().iter().map(|p| p["need"].as_i64().unwrap()).sum::<i64>() + h["recipe"].as_i64().unwrap(); assert_eq!(sum, h["need"].as_i64().unwrap(), "{}", o["id"]); assert!(v["does"][o["id"].as_str().unwrap()].is_string()); }
    e.run.won = Some(true); e.run.items = vec!["item_cyclone".into()]; e.g.items.clear(); let v = e.view(1000); assert_eq!(v["items"][0]["id"], "item_cyclone"); let n = v["build"]["goals"].as_array().unwrap().len(); assert!(n > 0); let k = v["team"]["has"][0]["key"].as_str().unwrap().to_string(); e.act("teamhas", &k, &true.into()); assert_eq!(e.view(1000)["build"]["goals"].as_array().unwrap().len(), n);
}
#[test] fn a_hero_unticked_by_hand_counts_again_once_dota_or_a_win_says_so() {
    let mut p = Profile::default(); for h in ["npc_dota_hero_invoker", "npc_dota_hero_largo"] { p.hand.insert(h.into(), false); }
    mom_core::ach::add(&mut p.ach, "Defeat Cogliacci on Puppet King or higher with every hero", 1, 31, 5, &["npc_dota_hero_invoker".into()], &["npc_dota_hero_largo".into()]);
    let e = Engine::new(data(), p, Run::default(), None); let k = e.king(); assert!(k.contains("npc_dota_hero_invoker") && !k.contains("npc_dota_hero_largo"));
}
#[test] fn antiques_are_the_last_line_and_counted_from_the_collection() {
    let mut e = Engine::new(data(), Profile::default(), Run::default(), None); let a = e.d.antiques[0].clone(); e.act("coll", &a, &true.into()); let b = e.book(); let r = b["achievements"].as_array().unwrap().last().unwrap(); assert_eq!((r["key"].as_str(), r["n"].as_i64(), r["m"].as_i64(), r["read"].as_i64()), (Some("antiques"), Some(1), Some(22), Some(0)));
}
/// a real run: two souvenirs of its own and four that were taken from teammates or from an effect over the row
#[test] fn souvenirs_of_teammates_are_not_mine() {
    let line = |s: &str, x, y| Line { s: s.into(), x, y, w: 0.05, h: 0.015, ..Default::default() }; let id = |s: &str| format!("{REL}{s}"); let hero = "npc_dota_hero_keeper_of_the_light".to_string();
    let mut e = Engine::new(data(), Profile::default(), Run::default(), None); e.game(0, Game { event: true, id: "1".into(), state: "game_in_progress".into(), hero, level: 1, gold: 100, alive: true, ..Default::default() }); e.run.mates = vec!["npc_dota_hero_lina".into()]; let mut t = 0;
    let mut see = |e: &mut Engine, who: &str, v: &[&str], n: usize| for _ in 0..n { t += 800; e.screen(t, &Screen { ar: 1.777, lines: vec![line(who, 0.301, 0.853), line("STAGE 2-2", 0.48, 0.07)], ..Default::default() }, &Extra { souvs: v.iter().map(|s| id(s)).collect(), ..Default::default() }, Some(false)); };
    see(&mut e, "KEEPER", &["celestial_saddle"], 4); assert_eq!(e.run.souvs, [id("celestial_saddle")]);
    see(&mut e, "KEEPER OF THE LIGHT", &["sugarsnaps", "celestial_saddle", "sugarsnaps"], 5);
    see(&mut e, "KEEPER", &["brightest_core", "side_gunner"], 1); see(&mut e, "1'44", &["brightest_core", "side_gunner"], 6); see(&mut e, "", &["wisp_spirits"], 30);
    see(&mut e, "KEEPER OF THE LIGHT", &["brightest_core", "side_gunner"], 1); see(&mut e, "LINA", &["brightest_core", "side_gunner"], 9); assert_eq!(e.run.souvs, [id("celestial_saddle")]);
    see(&mut e, "THE LIGHT", &["celestial_saddle", "goblins_greed"], 4); assert_eq!(e.run.souvs, [id("celestial_saddle"), id("goblins_greed")]);
}

/// the shop before the first finale was once taken for the one before the last fight
#[test] fn a_worn_stage_finale_is_not_the_grand_finale() { let s = |t: &str| round_of(&Screen { ar: 16.0 / 9.0, lines: vec![Line { s: t.into(), x: 0.47, y: 0.05, w: 0.1, h: 0.02, ..Default::default() }], ..Default::default() }).map(|r| r.0);
    for (t, n) in [("up NEXT: STAC 1: FINALE", 4), ("P NEXT: STA 1: FINALE", 4), ("up NEXT: s TA 1: FINALE", 4), ("TACE 2: FINALE", 9), ("UP 2: FINALE", 9), ("up NEXT: STA 2-1", 6), ("up NEXT: CRAND FINALE", 14), ("up NEXT: CRAN FINALE", 14), ("GRAND FINALE", 14)] { assert_eq!(s(t), Some(n), "{t}"); }
    for t in ["UP NEXT: FINALE", "TACE FINALE", "STAGE 1-2 COMPLETE"] { assert_eq!(s(t), None, "{t}"); } }
/// runs saved with that mistake are shown right as well
#[test] fn a_shop_saved_under_a_stage_far_ahead_goes_back_to_its_place() {
    let shops: Vec<ShopLog> = [2, 3, 14, 6, 7, 8, 9, 11, 12, 13, 14].iter().map(|r| ShopLog { round: *r, gold: 1000, left: 400, worth: 2000, ..Default::default() }).collect(); let d = data();
    let r = Run { hero: "npc_dota_hero_void_spirit".into(), diff: 5, won: Some(false), round: 15, shops, ..Default::default() }; let v = mom_core::recap::recap(&d, &r, &[], &|i| serde_json::json!({"id": i}));
    let s = v["shops"].as_array().unwrap(); assert_eq!(s.iter().map(|s| s["round"].as_i64().unwrap()).collect::<Vec<_>>(), [2, 3, 4, 6, 7, 8, 9, 11, 12, 13, 14]); assert_eq!(s.last().unwrap()["paid"], v["spent"]);
}

/// Dota's list says only "COMPLETE!" once an achievement is finished, so the last step has to come from elsewhere
#[test] fn finished_achievements_are_noticed() {
    let d = data(); let all: Vec<String> = d.heroes(); let ach = |e: &Engine, k: &str| { let v = e.book(); let a = v["achievements"].as_array().unwrap().iter().find(|a| a["key"] == k).unwrap().clone(); (a["n"].as_i64().unwrap(), a["m"].as_i64().unwrap()) };
    let mut p = Profile::default(); mom_core::ach::add(&mut p.ach, "Defeat Cogliacci on Puppet King or higher with every hero", 30, 31, 5, &all[..30], &all[30..]); mom_core::ach::add(&mut p.ach, "Unlock every hero", 21, 22, 5, &[], &[]);
    let mut e = Engine::new(data(), p.clone(), Run::default(), None); assert_eq!((ach(&e, "heroes"), ach(&e, "unlock")), ((30, 31), (21, 22)));
    e.act("king", &all[30], &true.into()); assert_eq!((ach(&e, "heroes"), ach(&e, "unlock")), ((31, 31), (22, 22)));
    // a list whose pictures agree with its number counts at the first look, any other at the second
    let look = |e: &mut Engine, t: i64, n: i64, done: &[String]| { let x = Extra { ach: vec![("unlock".into(), n, 22, done.to_vec(), vec![])], ..Default::default() }; e.screen(t, &Screen::default(), &x, Some(false)); };
    let mut e = Engine::new(data(), p.clone(), Run::default(), None); look(&mut e, 100, 22, &all[..22]); assert_eq!(ach(&e, "unlock"), (22, 22));
    let mut e = Engine::new(data(), p, Run::default(), None); look(&mut e, 100, 22, &[]); assert_eq!(ach(&e, "unlock"), (21, 22)); look(&mut e, 200, 22, &[]); assert_eq!(ach(&e, "unlock"), (22, 22));
}

/// the collection and the achievement for souvenirs are one and the same
#[test] fn souvenirs_count_the_same_in_both_places() {
    let d = data(); let mut all: Vec<String> = d.souvs.values().filter(|s| s.pool).map(|s| s.id.clone()).collect(); all.sort(); let m = all.len() as i64;
    let row = |e: &Engine| { let v = e.book(); let a = v["achievements"].as_array().unwrap().iter().find(|a| a["key"] == "souvenirs").unwrap().clone(); let have = v["souvenirs"].as_array().unwrap().iter().filter(|s| s["have"] == true).count() as i64; (a["n"].as_i64().unwrap(), have, a["read"].as_i64().unwrap()) };
    let mut e = Engine::new(data(), Profile::default(), Run::default(), None); assert_eq!(row(&e), (0, 0, 0)); e.act("coll", &all[0], &true.into()); assert_eq!(row(&e), (1, 1, 0));
    let mut p = Profile::default(); mom_core::ach::add(&mut p.ach, "Collect every souvenir", 10, m, 5, &all[..10], &all[10..]); p.coll.extend(all[..10].iter().cloned());
    let mut e = Engine::new(data(), p.clone(), Run::default(), None); assert_eq!(row(&e), (10, 10, m)); e.act("coll", &all[20], &true.into()); assert_eq!(row(&e), (11, 11, m)); e.act("coll", &all[20], &false.into()); e.act("coll", &all[0], &false.into()); assert_eq!(row(&e), (9, 9, m));
    // only Dota's number was read since: two of them are not known by name
    mom_core::ach::add(&mut p.ach, "Collect every souvenir", 12, m, 9, &[], &[]); let e = Engine::new(data(), p, Run::default(), None); assert_eq!(row(&e), (12, 10, m - 2));
}
