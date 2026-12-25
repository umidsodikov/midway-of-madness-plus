//! The downloaded model replaces the built-in one only when it is whole and has more runs.
use mom_core::data::Data;
fn with(m: Option<String>) -> f64 { Data::load(&|f| if f == "win_model.json" { m.clone() } else { None }).model["runs"].as_f64().unwrap() }
#[test]
fn downloaded_model_only_when_whole_and_newer() {
    let base = with(None); let v: serde_json::Value = serde_json::from_str(include_str!("../data/win_model.json")).unwrap();
    let mut new = v.clone(); new["runs"] = (base + 1.0).into(); assert_eq!(with(Some(new.to_string())), base + 1.0);
    let mut old = v.clone(); old["runs"] = (base - 1.0).into(); assert_eq!(with(Some(old.to_string())), base);
    let mut easy = new.clone(); easy["min_diff"] = serde_json::Value::Null; assert_eq!(with(Some(easy.to_string())), base);   // trained on difficulty 1 too
    let mut plain = new.clone(); plain["team"] = serde_json::Value::Null; assert_eq!(with(Some(plain.to_string())), base);   // an older kind of model, without teams
    let mut cut = new.clone(); cut["g"]["item"] = serde_json::json!({}); assert_eq!(with(Some(cut.to_string())), base);
    let t = new.to_string(); assert_eq!(with(Some(t[..t.len() / 2].to_string())), base); assert_eq!(with(Some("<html>".into())), base);
}
