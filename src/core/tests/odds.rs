//! The note on what to expect: only tested numbers, never a promise.
use mom_core::{advise::*, data::Data};
use serde_json::json;
#[test]
fn numbers_come_from_the_model_and_are_left_out_when_missing() {
    let mut d = Data::from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data").as_ref());
    d.model["rates"] = json!({"runs": {"by_diff": {"5": [34.6, 900], "8": [28.0, 900]}}, "by_diff": {"5": {"all": [57.2, 900], "top": [73.5, 180]}, "8": {"all": [46.0, 90], "top": [65.0, 90]}}});
    let get = |d: &Data, n: i32| { let (t, f) = odds(d, n); f.iter().fold(t.to_string(), |t, (k, v)| t.replace(&format!("{{{k}}}"), v)) };
    let t = get(&d, 5); assert!(t.starts_with("On Puppet King, 35% of public runs are won.") && t.contains("57% won") && t.contains("74% won, so about 26 in 100 still lost") && !t.contains('{'), "{t}");
    assert!(get(&d, 11).starts_with("On level 8 and up, 28%")); assert_eq!(get(&d, 6), ODDS_PLAIN);
    d.model["rates"] = serde_json::Value::Null; assert_eq!(get(&d, 5), ODDS_PLAIN);
}
