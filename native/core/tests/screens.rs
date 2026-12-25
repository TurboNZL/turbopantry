//! Every action on every screen is answered, every kind of part is used somewhere, and the painter's list of names is up to date.
use pantry_core::{app::Deed, Core};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use strum::VariantNames;
use turbo_screens::*;

fn call(c: &mut Core, name: &str, a: Value) -> Value { serde_json::from_str(&c.call(name, &a.to_string())).unwrap() }
fn acts(v: &Value, out: &mut Vec<Value>) { match v { Value::Object(o) => { if o.get("act").is_some_and(Value::is_string) && o.get("part").is_none() { out.push(v.clone()); } o.values().for_each(|x| acts(x, out)) } Value::Array(l) => l.iter().for_each(|x| acts(x, out)), _ => {} } }
fn named(v: &Value, key: &str, out: &mut BTreeSet<String>) { match v { Value::Object(o) => { if let Some(s) = o.get(key).and_then(Value::as_str) { out.insert(s.into()); } o.values().for_each(|x| named(x, key, out)) } Value::Array(l) => l.iter().for_each(|x| named(x, key, out)), _ => {} } }
fn item(id: i64, name: &str, cat: &str, qty: f64, more: Value) -> Value { let mut v = json!({ "id": id, "name": name, "category": cat, "qty": qty, "step": 1, "defaultQty": 1, "minQty": 0, "mode": "amount", "tracked": true, "aliases": [], "essential": false }); for (k, x) in more.as_object().unwrap() { v[k] = x.clone(); } v }
fn kept() -> Value {
    let recipe = json!({ "id": 7, "title": "Pancakes", "description": "Thin ones", "imageUrl": "/images/a.jpg", "sourceUrl": "https://example.org", "sourceName": "Example", "servings": 4, "prepMinutes": 5, "cookMinutes": 65, "totalMinutes": 70, "tags": ["sweet"], "notes": "Rest it", "groupIds": [1],
        "ingredients": [{ "raw": "2 eggs", "quantity": 2, "name": "eggs", "itemId": 1, "section": "Batter" }, { "raw": "250 g flour", "quantity": 250, "unit": "g", "name": "flour", "itemId": 2 }, { "raw": "1/0 cup milk", "quantity": null, "name": "milk", "itemId": 3 }, { "raw": "2 egg yolks", "quantity": 2, "name": "egg yolks" }], "steps": ["Beat 2 eggs for 5 minutes.", "Fry."] });
    json!({ "server": { "url": "https://pantry.example.org", "token": "t", "access": { "id": "i", "secret": "s" } }, "user": "Sam", "settings": { "showPlaces": true },
        "items": [item(1, "eggs", "Eggs", 6.0, json!({ "essential": true, "place": "Fridge", "aliases": ["free range eggs x"] })), item(2, "flour", "Flour & baking", 100.0, json!({ "unit": "g", "minQty": 200, "step": 50, "mode": "chunks" })), item(3, "milk", "Milk & cream", 0.0, json!({})), item(4, "odd", "No such group", 1.0, json!({}))],
        "list": [{ "id": 11, "itemId": 1, "name": "eggs", "qty": 6, "category": "Eggs", "step": 6, "note": "big ones" }, { "id": 12, "itemId": null, "name": "string", "qty": null, "category": "?" }],
        "recipes": [{ "id": 7, "title": "Pancakes", "totalMinutes": 70, "servings": 4, "tags": ["sweet"], "groupIds": [1], "imageUrl": null }], "groups": [{ "id": 1, "name": "Weekend", "count": 1 }], "shops": [{ "id": 5, "name": "Corner", "order": ["Eggs"] }], "opened": [recipe] })
}
fn core() -> Core { let mut c = Core::default(); call(&mut c, "start", json!({ "now": 1_798_000_000_000u64, "offset": 780, "kept": kept() })); c }
fn act(c: &mut Core, a: &str, of: Value, value: Value) -> Value { call(c, "act", json!({ "act": a, "of": of, "value": value, "fields": {} })) }

/// The ways to each screen there is.
fn ways() -> Vec<Vec<(&'static str, Value, Value)>> {
    let n = Value::Null; let tab = |t: &str| ("tab", Value::Null, json!(t)); let page = |t: &str| ("page", Value::Null, json!(t)); let r = ("recipe", json!(7), Value::Null);
    vec![
        vec![tab("shopping")], vec![tab("shopping"), ("find", n.clone(), json!("2 mi"))], vec![tab("shopping"), ("browse", n.clone(), n.clone())], vec![tab("shopping"), ("list", json!(1), n.clone())],
        vec![tab("pantry")], vec![tab("pantry"), ("find", n.clone(), json!("3 cakes"))], vec![tab("pantry"), ("out", json!(1), n.clone())], vec![tab("pantry"), ("item", json!(2), n.clone())], vec![tab("pantry"), ("itemAll", json!(1), n.clone())],
        vec![tab("recipes")], vec![tab("recipes"), ("group", n.clone(), json!("9"))], vec![tab("recipes"), ("groups", json!(7), n.clone())], vec![r.clone()], vec![r.clone(), ("servings", json!([7, 1]), n.clone()), ("timer", json!({ "label": "P", "seconds": 60 }), n.clone())], vec![r.clone(), ("cook", json!(7), n.clone())], vec![r.clone(), ("cooked", json!(7), n.clone())], vec![r, ("write", json!(7), n.clone())], vec![("write", n.clone(), n.clone())], vec![("import", n.clone(), n.clone())],
        vec![tab("settings"), page("look")], vec![tab("settings"), page("items")], vec![tab("settings"), page("duplicates")], vec![tab("settings"), page("stores")], vec![tab("settings"), page("stores"), ("shop", json!(5), n.clone())], vec![tab("settings"), page("server")], vec![tab("settings"), page("server"), ("pairing", n.clone(), n.clone())],
        vec![("link", n.clone(), json!(pantry_core::words::encode_pair_code(&pantry_core::words::Server { url: "https://x.org".into(), token: "t".into(), access: None })))], vec![("disconnect", n.clone(), n)],
    ]
}
fn go(way: &[(&'static str, Value, Value)]) -> Core { let mut c = core(); for (a, of, v) in way { act(&mut c, a, of.clone(), v.clone()); } c }

#[test]
fn every_action_on_every_screen_is_answered() {
    let (mut parts, mut icons, mut n) = (BTreeSet::new(), BTreeSet::new(), 0);
    for way in ways() {
        let s = call(&mut go(&way), "screen", json!({})); assert!(s["key"].is_string(), "{way:?}"); named(&s, "part", &mut parts); named(&s, "icon", &mut icons);
        let mut all = vec![]; acts(&s, &mut all); assert!(!all.is_empty(), "{way:?} has nothing to do");
        for a in all { for v in [Value::Null, json!(true), json!("1")] {
            n += 1; let r = call(&mut go(&way), "act", json!({ "act": a["act"], "of": a["of"], "value": v, "fields": { "title": "T", "name": "N", "ingredients": "1 egg", "code": "x", "url": "https://x.org" } }));
            assert!(r["deeds"].is_array(), "{a} gave {r}"); assert!(!r.to_string().contains("Nothing does"), "{a} is not known");
        } }
    }
    assert!(n > 1000, "{n}");
    // a code is only there after the server has answered
    let mut c = go(&[("pairing", Value::Null, Value::Null)]); let r = call(&mut c, "act", json!({ "act": "makeCode", "fields": { "address": "https://x.org" } })); let id = &r["deeds"].as_array().unwrap().iter().find(|d| d["do"] == "request").unwrap()["id"]; call(&mut c, "answer", json!({ "id": id, "status": 201, "body": "{\"token\":\"new\"}" })); named(&call(&mut c, "screen", json!({})), "part", &mut parts);
    assert_eq!(parts, Part::VARIANTS.iter().map(|x| x.to_string()).collect(), "a part nobody uses, or one that was not tried");
}
#[test]
fn secrets_go_to_the_server_and_nowhere_else() {
    let mut c = core(); let s = call(&mut c, "screen", json!({})).to_string(); assert!(!s.contains("\"t\"") && !s.contains("secret"));
    let r = call(&mut c, "wake", json!({})); for d in r["deeds"].as_array().unwrap() { if d.to_string().contains("CF-Access") { assert!(d["url"].as_str().unwrap().starts_with("https://pantry.example.org/api/"), "{d}"); } }
}
/// What was shown stays when the server sends something else than data: a sign-in page, for example.
#[test]
fn an_answer_that_is_not_ours() {
    let mut c = Core::default(); let r = call(&mut c, "start", json!({ "kept": kept() })); act(&mut c, "tab", Value::Null, json!("shopping"));
    for d in r["deeds"].as_array().unwrap().iter().filter(|d| d["do"] == "request") { let r = call(&mut c, "answer", json!({ "id": d["id"], "status": 302, "body": "<html>" })); assert_eq!(r["deeds"], json!([])); }
    let s = call(&mut c, "screen", json!({})).to_string(); assert!(s.contains("Cloudflare Access did not let this device in") && s.contains("Eggs"));
}
#[test]
fn an_unreadable_question_does_no_harm() { let mut c = core(); for (n, a) in [("act", "{"), ("answer", "[]"), ("nothing", "{}"), ("start", "{\"kept\":{\"items\":7}}")] { c.call(n, a); } assert!(c.call("screen", "").contains("key")); }
#[test]
fn the_painters_names_are_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../android/app/src/main/kotlin/app/turbopantry/Kinds.kt");
    let want = format!("// Written by native/core/tests/screens.rs (WRITE=1 cargo test -p pantry-core --test screens). Do not edit.\n@file:Suppress(\"EnumEntryName\")\npackage app.turbopantry\n\n{}{}{}{}{}{}{}{}", kotlin("PartKind", Part::VARIANTS), kotlin("Tone", Tone::VARIANTS), kotlin("MarkKind", Mark::VARIANTS), kotlin("SetKind", Set::VARIANTS), kotlin("Spread", Spread::VARIANTS), kotlin("Typing", Typing::VARIANTS), kotlin("IconName", Icon::VARIANTS), kotlin("Deed", Deed::VARIANTS));
    if std::env::var("WRITE").is_ok() { std::fs::write(path, &want).unwrap(); }
    assert_eq!(std::fs::read_to_string(path).unwrap_or_default(), want, "run: WRITE=1 cargo test -p pantry-core --test screens");
}
