//! Hero advice uses what won and lost in every public run.
use mom_core::{advise::picks, data::Data};
fn data() -> Data { Data::from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").as_ref()) }
#[test]
fn weak_pairs_are_named_and_pushed_down() {
    let d = data(); let (h, a) = ("npc_dota_hero_spirit_breaker", vec!["npc_dota_hero_legion_commander".to_string()]);
    let (own, with) = d.team_points(h, &a, 5).unwrap(); assert!(own < -2.0 && with[0] < -2.0, "{own} {with:?}");
    let place = |al: &[String]| { let p = picks(&d, al, 5, &Default::default(), &Default::default()); let i = p.iter().position(|x| x.id == h).unwrap(); (i, p[i].score, p[i].why.clone()) };
    let (_, alone, _) = place(&[]); let (_, both, why) = place(&a); assert!(both < alone, "{both} {alone}"); assert!(why.iter().any(|w| w.starts_with("weaker with")), "{why:?}");
}
#[test]
fn without_the_team_part_the_plain_win_rates_are_used() {
    let mut d = data(); d.model["team"] = serde_json::Value::Null; assert!(d.team_points("npc_dota_hero_axe", &[], 5).is_none());
    assert!(picks(&d, &[], 5, &Default::default(), &Default::default()).iter().any(|p| p.score != 0.0));
}
