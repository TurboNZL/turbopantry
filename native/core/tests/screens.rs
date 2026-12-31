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
    json!({ "server": { "url": "https://pantry.example.org", "token": "t", "access": { "id": "i", "secret": "s" } }, "user": "Sam", "settings": { "store": 5 },
        "items": [item(1, "eggs", "Eggs", 6.0, json!({ "essential": true, "place": "Fridge", "aliases": ["free range eggs x"] })), item(2, "flour", "Flour & baking", 100.0, json!({ "unit": "g", "minQty": 200, "step": 50, "mode": "chunks", "counted": true })), item(3, "milk", "Milk & cream", 0.0, json!({})), item(4, "odd", "No such group", 1.0, json!({}))],
        "list": [{ "id": 11, "itemId": 1, "name": "eggs", "qty": 6, "category": "Eggs", "step": 6, "note": "big ones" }, { "id": 12, "itemId": null, "name": "string", "qty": null, "category": "?" }],
        "recipes": [{ "id": 7, "title": "Pancakes", "totalMinutes": 70, "servings": 4, "tags": ["sweet"], "groupIds": [1], "imageUrl": null }], "groups": [{ "id": 1, "name": "Weekend", "count": 1 }], "shops": [{ "id": 5, "name": "Corner", "order": ["Eggs"] }], "kitchen": { "items": [{ "itemId": 1, "bought": ["2026-12-01T00:00:00Z", "2026-12-08T00:00:00Z", "2026-12-15T00:00:00Z"], "said": null, "used": null }], "trips": [] }, "layout": { "blocks": [{ "id": "a", "kind": "block", "x": 1, "y": 1, "w": 2, "d": 2, "h": 6, "rot": 90, "label": "Fridge", "color": "#8fb8de" }, { "id": "b", "kind": "wall", "x": 0, "y": 0, "w": 8, "d": 1, "h": 8, "rot": 0, "label": "", "color": "#a4a4a4" }] }, "opened": [recipe] })
}
fn core() -> Core { let mut c = Core::default(); call(&mut c, "start", json!({ "now": 1_798_000_000_000u64, "offset": 780, "kept": kept() })); c }
fn act(c: &mut Core, a: &str, of: Value, value: Value) -> Value { call(c, "act", json!({ "act": a, "of": of, "value": value, "fields": {} })) }

/// The ways to each screen there is.
fn ways() -> Vec<Vec<(&'static str, Value, Value)>> {
    let n = Value::Null; let tab = |t: &str| ("tab", Value::Null, json!(t)); let page = |t: &str| ("page", Value::Null, json!(t)); let r = ("recipe", json!(7), Value::Null); let set = ("settings", Value::Null, Value::Null); let do_ = |a: &'static str, of: Value| (a, of, Value::Null);
    let away = |more: Vec<(&'static str, Value, Value)>| { let mut v = vec![do_("leaving", Value::Null), ("leaveWho", Value::Null, json!("no")), ("leaveDays", Value::Null, json!("7")), do_("leave", Value::Null)]; v.extend(more); v };
    vec![
        vec![tab("shop")], vec![tab("shop"), ("find", n.clone(), json!("2 mi"))], vec![do_("got", json!(11))], vec![do_("shopMap", n.clone())], vec![do_("shopMap", n.clone()), do_("part", json!("Bakery")), do_("trade", n.clone())], vec![do_("got", json!(11)), do_("finish", n.clone())], vec![do_("line", json!(11))], vec![do_("line", json!(12))], vec![do_("paste", n.clone())], vec![do_("leaving", n.clone())], away(vec![]), away(vec![do_("new", n.clone())]), away(vec![do_("add", json!(1)), do_("often", json!("Sunscreen")), do_("awayGot", json!(1)), do_("imHome", n.clone())]), away(vec![("find", n.clone(), json!("2 mi"))]), away(vec![("find", n.clone(), json!("m"))]), away(vec![r.clone(), do_("toList", json!(7))]), vec![do_("newShopSheet", n.clone())],
        vec![("find", n.clone(), json!("m"))], vec![do_("thing", json!(1))], vec![do_("settings", n.clone()), do_("page", json!("items"))], vec![do_("kitchen", n.clone())], vec![do_("kitchen", n.clone()), do_("turnKitchen", n.clone()), do_("place", json!("Fridge"))], vec![do_("thing", json!(2))], vec![do_("itemAll", json!(1))],
        vec![tab("cook")], vec![tab("cook"), ("group", n.clone(), json!("9"))], vec![tab("cook"), do_("groups", json!(7))], vec![r.clone()], vec![r.clone(), ("servings", json!([7, 1]), n.clone()), do_("timer", json!({ "label": "P", "seconds": 60 }))], vec![r.clone(), do_("cook", json!(7))], vec![r.clone(), do_("toList", json!(7))], vec![r, do_("write", json!(7))], vec![do_("write", n.clone())], vec![do_("import", n.clone())],
        vec![set.clone(), page("look")], vec![set.clone(), page("items")], vec![set.clone(), page("duplicates")], vec![set.clone(), page("stores")], vec![set.clone(), page("stores"), do_("shop", json!(5))], vec![set.clone(), page("server")], vec![set, page("server"), do_("pairing", n.clone())],
        vec![("link", n.clone(), json!(pantry_core::words::encode_pair_code(&pantry_core::words::Server { url: "https://x.org".into(), token: "t".into(), access: None })))], vec![do_("disconnect", n)],
    ]
}
fn go(way: &[(&'static str, Value, Value)]) -> Core { let mut c = core(); for (a, of, v) in way { act(&mut c, a, of.clone(), v.clone()); } c }

/// What this app describes with, and so what its own painter draws until the shared one does.
const DRAWN: [&str; 16] = ["text", "switch", "choices", "pick", "number", "buttons", "field", "line", "tile", "picture", "step", "map", "code", "busy", "blank", "appearance"];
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
    // a kitchen nobody has used yet
    let mut c = Core::default(); let mut k = kept(); for x in ["items", "list", "kitchen"] { k[x] = json!([]); } call(&mut c, "start", json!({ "kept": k })); let s = call(&mut c, "screen", json!({})).to_string(); assert!(s.contains("Often on a list") && s.contains("Paste a list"));
    // a code is only there after the server has answered
    let mut c = go(&[("pairing", Value::Null, Value::Null)]); let r = call(&mut c, "act", json!({ "act": "makeCode", "fields": { "address": "https://x.org" } })); let id = &r["deeds"].as_array().unwrap().iter().find(|d| d["do"] == "request").unwrap()["id"]; call(&mut c, "answer", json!({ "id": id, "status": 201, "body": "{\"code\":\"TP1-x\"}" })); named(&call(&mut c, "screen", json!({})), "part", &mut parts);
    assert_eq!(parts, DRAWN.iter().map(|x| x.to_string()).collect(), "a part the painter has no way to draw, or one that was not tried");
}
#[test]
fn secrets_go_to_the_server_and_nowhere_else() {
    let mut c = core(); let s = call(&mut c, "screen", json!({})).to_string(); assert!(!s.contains("\"t\"") && !s.contains("secret"));
    let r = call(&mut c, "wake", json!({})); for d in r["deeds"].as_array().unwrap() { if d.to_string().contains("CF-Access") { assert!(d["url"].as_str().unwrap().starts_with("https://pantry.example.org/api/"), "{d}"); } }
}
/// What was shown stays when the server sends something else than data: a sign-in page, for example.
#[test]
fn an_answer_that_is_not_ours() {
    let mut c = Core::default(); let r = call(&mut c, "start", json!({ "kept": kept() })); act(&mut c, "tab", Value::Null, json!("shop"));
    for d in r["deeds"].as_array().unwrap().iter().filter(|d| d["do"] == "request") { let r = call(&mut c, "answer", json!({ "id": d["id"], "status": 302, "body": "<html>" })); assert_eq!(r["deeds"], json!([])); }
    let s = call(&mut c, "screen", json!({})).to_string(); assert!(s.contains("Cloudflare Access did not let this device in") && s.contains("Eggs"));
}
/// A phone that was paired before its server knew about the kitchen is told what to do, and goes on by itself after the update.
#[test]
fn a_server_from_before() {
    let mut c = Core::default(); let r = call(&mut c, "start", json!({ "kept": kept() })); let health = |r: &Value| r["deeds"].as_array().unwrap().iter().find(|d| d["url"].as_str().is_some_and(|u| u.ends_with("/health"))).unwrap()["id"].clone();
    call(&mut c, "answer", json!({ "id": health(&r), "status": 200, "body": "{\"name\":\"TurboPantry\"}" })); assert!(call(&mut c, "screen", json!({})).to_string().contains("Update your server"));
    let r = call(&mut c, "wake", json!({})); call(&mut c, "answer", json!({ "id": health(&r), "status": 200, "body": "{\"name\":\"TurboPantry\",\"features\":[\"kitchen\"]}" })); assert_eq!(call(&mut c, "screen", json!({}))["screen"]["title"], "Shop");
}
/// The user's rule: platforms may arrange a page differently, but every feature stands somewhere or is left out with a reason.
#[test]
fn every_feature_has_its_place() {
    use pantry_core::pages::{faults, unnamed, ALL, FEATURES, PHONE};
    assert_eq!(faults(PHONE), Vec::<String>::new()); assert_eq!(feature_faults(FEATURES, ALL), Vec::<String>::new());
    let mut seen = BTreeSet::new(); let mut cores: Vec<Core> = ways().iter().map(|w| go(w)).collect();
    for tab in ["shop", "cook"] { let mut new = Core::default(); let mut k = kept(); for x in ["items", "list", "kitchen", "recipes"] { k[x] = json!([]); } call(&mut new, "start", json!({ "kept": k })); act(&mut new, "tab", Value::Null, json!(tab)); cores.push(new); }
    // what only an answer of the server brings: no connection, a server that is too old, two names for one thing, an import that is not sure
    let requests = |r: &Value| -> Vec<(Value, String)> { r["deeds"].as_array().unwrap().iter().filter(|d| d["do"] == "request").map(|d| (d["id"].clone(), d["url"].as_str().unwrap().to_string())).collect() };
    let settled = |c: &mut Core, r: Value, status: u64, body: &str| for (id, _) in requests(&r) { call(c, "answer", json!({ "id": id, "status": status, "body": body })); };
    for way in ways().into_iter().chain([vec![("recipe", json!(8), Value::Null)]]) { cores.push(go(&way)); let mut c = Core::default(); let r = call(&mut c, "start", json!({ "now": 1_798_000_000_000u64, "offset": 780, "kept": kept() })); settled(&mut c, r, 0, ""); for (a, of, v) in &way { act(&mut c, a, of.clone(), v.clone()); } cores.push(c); }
    let mut c = core(); let r = call(&mut c, "wake", json!({})); for (id, url) in requests(&r) { if url.ends_with("/health") { call(&mut c, "answer", json!({ "id": id, "status": 200, "body": "{\"name\":\"TurboPantry\"}" })); } } cores.push(c);
    let mut c = core(); act(&mut c, "settings", Value::Null, Value::Null); let r = act(&mut c, "page", Value::Null, json!("duplicates")); settled(&mut c, r, 200, &json!([{ "a": item(1, "egg", "Eggs", 1.0, json!({})), "b": item(2, "eggs", "Eggs", 1.0, json!({})), "reason": "spelling" }]).to_string()); cores.push(c);
    for (status, body) in [(0, "".to_string()), (200, json!({ "recipe": { "title": "Soup" }, "warnings": ["No amounts were found"], "alternative": { "label": "Example", "url": "https://example.org" } }).to_string()), (1, String::new())] {
        let mut c = core(); act(&mut c, "import", Value::Null, Value::Null); let r = call(&mut c, "act", json!({ "act": "fetch", "fields": { "url": "https://x.org" } })); if status != 1 { settled(&mut c, r, status, &body); } cores.push(c);
    }
    let mut bare = Core::default(); call(&mut bare, "start", json!({ "kept": { "server": { "url": "https://x.org", "token": "t" } } })); for t in ["shop", "cook"] { act(&mut bare, "tab", Value::Null, json!(t)); let (p, w) = bare.page(); assert_eq!(unnamed(p, &w.screen), Vec::<String>::new()); seen.extend(names_on(&w.screen).map(|n| (p, n))); }
    act(&mut bare, "kitchen", Value::Null, Value::Null); let (p, w) = bare.page(); assert_eq!(unnamed(p, &w.screen), Vec::<String>::new()); seen.extend(names_on(&w.screen).map(|n| (p, n)));
    for c in &cores { let (p, w) = c.page(); if p.is_empty() { continue; } assert_eq!(unnamed(p, &w.screen), Vec::<String>::new()); seen.extend(names_on(&w.screen).map(|n| (p, n))); }
    assert_eq!(pantry_core::pages::unseen(&seen), Vec::<String>::new());
}
/// What a painter is told once, and what comes with each message, so that no platform has a rule of its own for it.
#[test]
fn a_painter_has_nothing_to_make_up() {
    let mut c = core(); let h = call(&mut c, "hello", json!({})); for w in Words::NAMES { assert!(h["words"][w].as_str().is_some_and(|x| !x.is_empty()), "{w}"); } assert_eq!(h["words"]["how"].as_array().unwrap().len(), 3); assert_eq!(call(&mut Core::default(), "screen", json!({}))["screen"]["join"]["icons"].as_array().unwrap().len(), 8); assert_eq!(h["look"]["style"], "liquid");
    let r = call(&mut c, "start", json!({ "kept": kept() })); let l = r["deeds"].as_array().unwrap().iter().find(|d| d["do"] == "listen").unwrap(); assert_eq!(l["pictures"], json!({ "CF-Access-Client-Id": "i", "CF-Access-Client-Secret": "s" }), "never the sign-in"); assert_eq!(l["tries"][5], 30_000);
    let said = |r: &Value| r["deeds"].as_array().unwrap().iter().find(|d| d["do"] == "copy" || d["do"] == "say").unwrap().clone(); assert_eq!(said(&act(&mut c, "copy", json!("x"), Value::Null))["seconds"], 4.5);
    let r = act(&mut c, "state", json!(1), json!("out")); let id = r["deeds"].as_array().unwrap().iter().find(|d| d["do"] == "request").unwrap()["id"].clone(); assert!(id.is_u64());
}
/// The suite is told of every command, and each one answers once: at once, or when what it waits for came or the host gave up.
#[test]
fn every_voice_command_is_answered_once() {
    let mut c = core(); let d = call(&mut c, "commands", json!({})); let all = d["commands"].as_array().unwrap(); assert_eq!(all.len(), 8); assert!(call(&mut c, "hello", json!({}))["patience"].as_u64().unwrap() < 5000);
    let spoken = |r: &Value| r["deeds"].as_array().unwrap().iter().filter(|d| d["do"] == "speak").cloned().collect::<Vec<_>>();
    for (n, k) in all.iter().enumerate() {
        let id = k["id"].as_str().unwrap(); assert!(!k["sentences"].as_array().unwrap().is_empty()); assert_eq!(k["private"], !matches!(id, "add_item" | "out_item" | "low_item" | "remove_item"), "{id}");
        let mut a = spoken(&call(&mut c, "voice", json!({ "to": n, "command": id, "captures": { "item": "milk", "dish": "pancakes" } }))); assert!(a.is_empty(), "{id} did not ask the server"); a.extend(spoken(&call(&mut c, "late", json!({ "to": n }))));
        assert_eq!(a.len(), 1, "{id}"); assert_eq!(a[0]["to"], n); assert!(!a[0]["speech"].as_str().unwrap().is_empty());
    }
    for (n, bad) in [json!({ "to": 90 }), json!({ "to": 91, "command": "add_item", "captures": 7 }), json!({ "to": 92, "command": "add_item", "captures": { "item": ", and ,, and" } })].into_iter().enumerate() { let mut a = spoken(&call(&mut c, "voice", bad)); if a.is_empty() { a = spoken(&call(&mut c, "late", json!({ "to": 90 + n }))); } assert_eq!(a.len(), 1); }
}
#[test]
fn an_unreadable_question_does_no_harm() { let mut c = core(); for (n, a) in [("act", "{"), ("answer", "[]"), ("nothing", "{}"), ("start", "{\"kept\":{\"items\":7}}")] { c.call(n, a); } assert!(c.call("screen", "").contains("key")); }
#[test]
fn the_painters_names_are_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../android/app/src/main/kotlin/app/turbopantry/Kinds.kt");
    let want = format!("// Written by native/core/tests/screens.rs (WRITE=1 cargo test -p pantry-core --test screens). Do not edit.\n@file:Suppress(\"EnumEntryName\")\npackage app.turbopantry\n\n{}{}{}{}{}{}{}{}{}\n/** What the app says by itself, from the core. */\n{}", kotlin("PartKind", &DRAWN), kotlin("Tone", Tone::VARIANTS), kotlin("MarkKind", Mark::VARIANTS), kotlin("SetKind", Set::VARIANTS), kotlin("Spread", Spread::VARIANTS), kotlin("Typing", Typing::VARIANTS), kotlin("IconName", Icon::VARIANTS), kotlin("Deed", Deed::VARIANTS), kotlin("Step", Step::VARIANTS), kotlin_words());
    if std::env::var("WRITE").is_ok() { std::fs::write(path, &want).unwrap(); }
    assert_eq!(std::fs::read_to_string(path).unwrap_or_default(), want, "run: WRITE=1 cargo test -p pantry-core --test screens");
}
/// Three everyday jobs with little on the screen: settings in the dock, a line that can be swiped away, the kitchen behind a button on the list, one step at the stove.
#[test]
fn the_simpler_take() {
    let mut c = core(); let s = call(&mut c, "screen", json!({})); assert_eq!(s["tabs"].as_array().unwrap().len(), 3); assert!(s["screen"]["tools"].is_null(), "no gear beside the box");
    assert!(s.to_string().contains("\"removeLine\""));
    act(&mut c, "tab", Value::Null, json!("settings")); let s = call(&mut c, "screen", json!({})); assert_eq!((s["tab"].as_str(), s["screen"]["title"].as_str(), s["screen"]["back"].is_null()), (Some("settings"), Some("Settings"), true));
    act(&mut c, "tab", Value::Null, json!("shop")); act(&mut c, "kitchen", Value::Null, Value::Null); let s = call(&mut c, "screen", json!({})); assert_eq!((s["screen"]["title"].as_str(), s["screen"]["back"].is_null()), (Some("My kitchen"), false)); act(&mut c, "back", Value::Null, Value::Null); assert_eq!(call(&mut c, "screen", json!({}))["screen"]["title"], "Shop");
    act(&mut c, "tab", Value::Null, json!("cook")); act(&mut c, "recipe", json!(7), Value::Null); act(&mut c, "cook", json!(7), Value::Null); let s = call(&mut c, "screen", json!({})); let parts: Vec<&Value> = s["screen"]["sections"].as_array().unwrap().iter().flat_map(|x| x["parts"].as_array().unwrap()).collect(); assert_eq!(parts.iter().filter(|p| p["part"] == "step").count(), 1, "one step at a time");
}
