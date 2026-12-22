//! Print the build for a hero at some moments. usage: buildshow <data folder> <hero...>
use mom_core::{build::*, data::*};
fn main() { let a: Vec<String> = std::env::args().collect(); let d = Data::from_dir(a[1].as_ref());
    let hs: Vec<String> = if a.len() > 2 { a[2..].iter().map(|h| format!("{HERO}{h}")).collect() } else { d.heroes() };
    for h in hs { for (diff, round, gold) in [(2, 2, 900), (5, 2, 900), (5, 8, 3000)] { let c = Ctx { hero: h.clone(), diff, round, gold, factor: 1.0, cap: 9, bag: if round > 7 { vec!["item_power_treads".into(), "item_sange".into(), "item_point_booster".into()] } else { vec![] }, ..Default::default() };
        let t = std::time::Instant::now(); let b = choose(&d, &c, None); let f = |v: &[Goal]| v.iter().map(|g| format!("{} {}({}{})", d.name(&g.id), g.points, d.cost(&g.id), if g.by > 0 { format!(",r{}", g.by) } else { String::new() })).collect::<Vec<_>>().join(", ");
        println!("{} d{diff} r{round} budget {} cost {} [{} ms]\n   {}\n   fill {} | extra {} | alt {}", d.name(&h), b.budget, b.cost, t.elapsed().as_millis(), f(&b.goals), f(&b.fill), f(&b.extra), f(&b.alt)); } } }
