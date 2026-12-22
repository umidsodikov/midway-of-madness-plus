//! What an augment is worth and where it goes. An item is named only when the augment makes that item clearly stronger than the others would get.
use crate::{build::Ctx, data::*, tune};
#[derive(Debug, Clone, PartialEq)]
pub enum Place { /// any item with a free socket
    Any, /// this item, and why
    Item(String, String), /// helps nothing you have
    Nothing(String) }

fn free(d: &Data, c: &Ctx, id: &str) -> i32 { d.item(id).map(|i| i.sockets).unwrap_or(0) - c.augs.iter().filter(|a| a.on.as_deref() == Some(id)).count() as i32 }

pub fn place(d: &Data, c: &Ctx, id: &str) -> Place {
    let Some(a) = d.affix(id) else { return Place::Nothing(d.tr("unknown")) };
    let mut bag: Vec<&String> = c.bag.iter().filter(|i| free(d, c, i) > 0).collect(); bag.sort(); bag.dedup();
    if bag.is_empty() { return Place::Nothing(d.tr("no free socket")); }
    let open: i32 = bag.iter().map(|i| free(d, c, i)).sum::<i32>() - c.augs.iter().filter(|a| a.on.is_none()).count() as i32;
    if open <= 0 { return Place::Nothing(d.tr("no free socket")); }
    let pick = |v: Vec<(&String, f64)>, why: &str, none: &str| { let mut v: Vec<_> = v.into_iter().filter(|x| x.1 > 0.0).collect(); v.sort_by(|a, b| b.1.total_cmp(&a.1));
        match v.as_slice() { [] => Place::Nothing(d.tr(none)), [a] => Place::Item(a.0.clone(), d.tr(why)), [a, b, ..] if a.1 >= b.1 * tune::NAMED_ITEM_LEAD => Place::Item(a.0.clone(), d.tr(why)), _ => Place::Any } };
    match a.pool.as_str() {
        "Item" => match a.short.as_str() {
            // a share of the item's own numbers: the more the item gives, the more is added
            "item_stat_bonus" => pick(bag.iter().map(|i| { let it = &d.items[*i]; (*i, it.cost as f64 * if it.active { 0.7 } else { 1.0 }) }).collect(), "it has the biggest stats", "no item"),
            "item_active_bonus" => pick(bag.iter().map(|i| { let it = &d.items[*i]; (*i, if it.active && it.cooldown > 0.0 { it.cost as f64 } else { 0.0 }) }).collect(), "its active gets stronger", "you have no item with an active"),
            "item_extra_charge" => pick(bag.iter().map(|i| { let it = &d.items[*i]; (*i, if it.active && it.cooldown > 0.0 { it.cost as f64 * it.cooldown.min(60.0) / 30.0 } else { 0.0 }) }).collect(), "its active gets a second use", "you have no item with an active"),
            _ => pick(bag.iter().map(|i| (*i, c.augs.iter().filter(|a| a.on.as_deref() == Some(i.as_str())).count() as f64)).collect(), "it holds the most augments", "no item with other augments yet"),
        },
        "Eldritch" => Place::Nothing(d.tr("only a weakness")),
        "Shard" if !c.shard => Place::Nothing(d.say("needs {name}", &[("name", &d.name("item_aghanims_shard"))])),
        "Scepter" if !c.scepter => Place::Nothing(d.say("needs {name}", &[("name", &d.name("item_ultimate_scepter"))])),
        "Souvenir" if !c.souvs.contains(&a.target) => Place::Nothing(d.say("you don't have {name}", &[("name", &d.name(&a.target))])),
        _ if !a.hero.is_empty() && a.hero != c.hero => Place::Nothing(d.tr("another hero's skill")),
        // skills and souvenirs work from any socket
        _ => Place::Any,
    }
}
/// win points of buying this augment now
pub fn points(d: &Data, c: &Ctx, id: &str, tier: usize, pen: bool) -> f64 {
    if matches!(place(d, c, id), Place::Nothing(_)) { return -9.0; }
    tune::AUGMENT_POINTS + d.aug_points(&c.hero, id) + tune::TIER_POINTS[tier.min(4)] + if pen { tune::PENALTY_POINTS } else { 0.0 }
}
/// win points of a souvenir
pub fn souvenir(d: &Data, c: &Ctx, id: &str) -> f64 {
    let Some(v) = d.souvs.get(id) else { return -9.0 }; if c.souvs.iter().any(|s| s == id) { return -9.0; }
    if !v.core.is_empty() && !v.core.contains(&c.hero) && !v.flex.contains(&c.hero) && v.flex.is_empty() { return -9.0; }
    let e = &d.t["ECON_SOUV"][id]; let left = (14 - c.round.clamp(1, 14)) as f64 / 13.0;
    // souvenirs that bring gold pay off over the rounds that are left
    let gold = e["v"].as_f64().map(|v| { let k = e["keep"].as_f64().unwrap_or(0.0); v * (k + (1.0 - k) * left) }).unwrap_or(0.0);
    tune::SOUVENIR_POINTS + d.souv_points(&c.hero, id) + gold + if c.want_souv && !c.coll.contains(id) { tune::COLLECT_SOUVENIR } else { 0.0 }
}
