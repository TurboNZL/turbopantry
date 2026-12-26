//! The answers the TypeScript wrote down (native/vectors, packages/shared/src/vectors.test.ts) are the answers here.
use pantry_core::{amounts::*, items::*, links, method, stock, words};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

fn rows(file: &str) -> Vec<(String, Vec<Value>, Value)> { serde_json::from_str(&std::fs::read_to_string(format!("{}/../vectors/{file}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap() }
fn pantry() -> Vec<Item> { serde_json::from_value(rows("pantry")[0].2.clone()).unwrap() }
/// 2 and 2.0 are the same number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => { let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap()); x == y || (x - y).abs() <= 1e-12 * x.abs().max(y.abs()) }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}
fn check(file: &str, answer: impl Fn(&str, &[Value]) -> Value) {
    let (all, mut wrong) = (rows(file), vec![]);
    for (name, args, want) in &all { let got = answer(name, args); if !same(&got, want) { wrong.push(format!("{name}{}\n   want {want}\n   got  {got}", json!(args))); } }
    assert!(!all.is_empty()); assert!(wrong.is_empty(), "{} of {} wrong:\n{}", wrong.len(), all.len(), wrong.iter().take(25).cloned().collect::<Vec<_>>().join("\n"));
}
fn s(a: &[Value], i: usize) -> &str { a[i].as_str().unwrap_or("") }
fn o(a: &[Value], i: usize) -> Option<&str> { a[i].as_str() }
fn n(a: &[Value], i: usize) -> f64 { a[i].as_f64().unwrap() }
fn t<T: DeserializeOwned>(a: &[Value], i: usize) -> T { serde_json::from_value(a[i].clone()).unwrap() }

#[test]
fn amounts() {
    check("amounts", |name, a| match name {
        "parseIngredient" => json!(parse_ingredient(s(a, 0), o(a, 1))),
        "splitAmount" => { let (amount, rest) = split_amount(s(a, 0)); json!({ "amount": amount, "rest": rest }) }
        "normaliseQuantityText" => json!(normalise_quantity_text(s(a, 0))),
        "sectionHeading" => json!(section_heading(s(a, 0))),
        "parseIngredientBlock" => json!(parse_ingredient_block(s(a, 0))),
        "ingredientsToBlock" => json!(ingredients_to_block(&t::<Vec<Ingredient>>(a, 0))),
        "parseQuantity" => json!(parse_quantity(s(a, 0))),
        "canonicalUnit" => json!(canonical_unit(s(a, 0))),
        "formatQuantity" => json!(format_quantity(n(a, 0))),
        "roundNice" => json!(round_nice(n(a, 0))),
        "formatStock" => json!(format_stock(n(a, 0), o(a, 1))),
        "prettyStock" => json!(pretty_stock(n(a, 0), o(a, 1))),
        "dimensionOf" => json!(dimension_of(o(a, 0))),
        "convertAmount" => json!(convert(n(a, 0), o(a, 1), o(a, 2), a[3].as_f64())),
        "gramsPerCupFor" => json!(grams_per_cup(s(a, 0), a[1].as_f64())),
        "displayAmount" => { let (amount, converted) = display_amount(&t(a, 0), n(a, 1), t(a, 2), a[3].as_f64()); json!({ "amount": amount, "converted": converted }) }
        "unscalableLines" => json!(unscalable_lines(&t::<Vec<Ingredient>>(a, 0))),
        x => panic!("{x}?"),
    });
}
#[test]
fn method_() {
    check("method", |name, a| match name {
        "findTimes" => { let x = s(a, 0); let at = |b: usize| x[..b].encode_utf16().count(); json!(method::find_times(x).iter().map(|t| json!({ "start": at(t.start), "end": at(t.end), "seconds": t.seconds })).collect::<Vec<_>>()) }
        "highlightStep" => { let names: Vec<String> = t(a, 1); json!(method::highlight_step(s(a, 0), &names.iter().map(String::as_str).collect::<Vec<_>>(), a[2]["hideQuantities"] == true, a[2]["factor"].as_f64().unwrap_or(1.0))) }
        "nameVariants" => json!(method::name_variants(s(a, 0))),
        "scaleAmountText" => json!(method::scale_amount_text(s(a, 0), n(a, 1))),
        "cleanSteps" => json!(method::clean_steps(&t::<Vec<String>>(a, 0))),
        x => panic!("{x}?"),
    });
}
#[test]
fn items() {
    let all = pantry();
    check("items", |name, a| match name {
        "GROUP_SECTIONS" => json!(GROUP_SECTIONS.iter().map(|(s, g)| json!({ "section": s, "groups": g })).collect::<Vec<_>>()),
        "PLACES" => json!(PLACES),
        "COUNT_MODE_LABELS" => Value::Object(CountMode::ALL.iter().map(|m| (m.1.to_string(), json!(m.2))).collect()),
        "titleCase" => json!(title_case(s(a, 0))),
        "nameTokens" => json!(name_tokens(s(a, 0))),
        "itemKey" => json!(item_key(s(a, 0))),
        "cleanItemName" => json!(clean_item_name(s(a, 0))),
        "guessCategory" => json!(guess_category(s(a, 0))),
        "matchItems" => { let m = match_items(s(a, 0), &all); json!({ "exact": m.exact.map(|i| i.id), "candidates": m.candidates.iter().map(|(i, k)| json!([i.id, k])).collect::<Vec<_>>() }) }
        "searchItems" => json!(search_items(&all, s(a, 0), n(a, 1) as usize).iter().map(|i| i.id).collect::<Vec<_>>()),
        "findDuplicates" => json!(find_duplicates(&all, &t::<Vec<String>>(a, 0)).iter().map(|(x, y, r)| json!([x.id, y.id, r])).collect::<Vec<_>>()),
        "groupOrder" => json!(group_order(&t::<Option<Vec<String>>>(a, 0).unwrap_or_default())),
        "parseQuickAdd" => json!(parse_quick_add(s(a, 0))),
        "fineStep" => json!(fine_step(o(a, 0))),
        "defaultsForUnit" => { let d = default_amount(o(a, 0), CountMode::from_id(s(a, 1))); json!({ "step": d, "defaultQty": d }) }
        "sorted" => { let mut w: Vec<String> = t(a, 0); w.sort_by(|x, y| sort_names(x, y)); json!(w) }
        "suggestItemUnit" => json!(suggest_item_unit(&t(a, 0))),
        x => panic!("{x}?"),
    });
}
#[test]
fn stock_() {
    check("stock", |name, a| match name {
        "plentyInStock" => json!(stock::plenty(&t(a, 0))),
        "stockStatus" => json!(stock::status(&t(a, 0), n(a, 1), t::<Option<Item>>(a, 2).as_ref())),
        x => panic!("{x}?"),
    });
}
#[test]
fn links_() {
    let all = pantry();
    check("links", |name, a| match name {
        "defaultChoices" => Value::Object(t::<Vec<Ingredient>>(a, 0).iter().map(|i| (i.raw.clone(), json!(links::guess(i, &all)))).collect()),
        x => panic!("{x}?"),
    });
}
#[test]
fn words_() {
    check("words", |name, a| match name {
        "clock" => json!(words::clock(n(a, 0))),
        "spoken" => json!(words::spoken(n(a, 0))),
        "patchForMode" => { let m = CountMode::from_id(s(a, 1)); let u = unit_for_mode(o(a, 0), m); let d = default_amount(u.as_deref(), m); json!({ "mode": m, "unit": u, "step": d, "defaultQty": d }) }
        "encodePairCode" => json!(words::encode_pair_code(&t(a, 0))),
        "decodePairCode" => json!(words::decode_pair_code(s(a, 0))),
        x => panic!("{x}?"),
    });
}
#[test]
fn cooking_with_one_item_on_two_lines() {
    let all = pantry(); let ings: Vec<Ingredient> = ["100 g butter", "250 g plain flour", "1 cup plain flour", "2 eggs", "3 onions"].iter().zip([6, 2, 2, 1, 0]).map(|(l, id)| Ingredient { item_id: (id > 0).then_some(id), ..parse_ingredient(l, None) }).collect();
    let u = stock::cooking(&ings, 1.0, &all); assert_eq!(u.iter().map(|u| (u.item, u.need, u.left)).collect::<Vec<_>>(), [(6, 100.0, 0.0), (2, 375.0, 375.0), (1, 2.0, 4.0)]);
}
// These two rules began here, not in the TypeScript: their questions and answers are written by hand.
#[test]
fn addresses_that_only_work_at_home() {
    for a in ["http://192.168.1.20:47900", "http://10.0.2.2:80/", "http://172.20.0.1", "http://pantry.local:47900", "http://raspberrypi:47900", "http://127.0.0.1:1", "http://[fe80::1]:80", "http://[::1]:80"] { assert!(words::only_at_home(a), "{a}"); }
    for a in ["https://pantry.example.com", "http://172.32.0.1", "http://100.64.0.3:47900", "https://10.example.org", "http://[2001:db8::1]:80", "https://localhost.example.org"] { assert!(!words::only_at_home(a), "{a}"); }
}
#[test]
fn away_() {
    use pantry_core::away::*; const NOW: f64 = 1_798_000_000_000.0; let st = |a: &[Value]| t::<Stay>(a, 0);
    check("away", |name, a| match name {
        "homeDay" => json!(home_day(n(a, 0), 780.0, &t::<Vec<Pause>>(a, 1))),
        "ask" => json!(st(a).ask(NOW, 780.0)),
        "back" => json!(st(a).back(NOW)),
        "pauses" => json!(t::<Away>(a, 0).pauses(NOW)),
        _ => panic!("{name}"),
    });
}
#[test]
fn kitchen_() {
    use pantry_core::kitchen::*; const NOW: f64 = 1_798_000_000_000.0;
    check("kitchen", |name, a| match name {
        "status" => json!(status(&t(a, 0), t::<Option<Known>>(a, 1).as_ref(), NOW, 780.0, &a.get(2).map(|p| t::<Vec<pantry_core::away::Pause>>(&[p.clone()], 0)).unwrap_or_default())),
        "rhythm" => json!(rhythm(&t::<Vec<f64>>(a, 0), 780.0, &a.get(1).map(|p| t::<Vec<pantry_core::away::Pause>>(&[p.clone()], 0)).unwrap_or_default())),
        "used_up" => json!(used_up(&Item { category: s(a, 0).into(), name: s(a, 1).into(), counted: a[2] == true, ..Item::default() })),
        "side" => { let st = t::<Option<State>>(a, 3).map(|state| Status { state, guess: true, why: String::new(), due: 0.0 }); json!(side(&t(a, 0), n(a, 1), t::<Option<Item>>(a, 2).as_ref(), st.as_ref(), a[4].as_i64())) }
        x => panic!("{x}?"),
    });
}
#[test]
fn walk_() {
    use pantry_core::walk::*;
    check("walk", |name, a| match name {
        "order" => json!(order(&t::<Vec<String>>(a, 0), a[1] == true, &t::<Vec<Vec<Tick>>>(a, 2))),
        "counts" => json!(counts(&t::<Vec<Tick>>(a, 0))),
        "learned" => json!(learned(&t::<Vec<String>>(a, 0), &t::<Vec<String>>(a, 1))),
        "swap" => json!(swap(&t::<Vec<String>>(a, 0), s(a, 1), s(a, 2))),
        x => panic!("{x}?"),
    });
}
#[test]
fn the_ordinary_order_goes_through_the_shop_once() { use pantry_core::walk::*; let o: Vec<String> = group_order(&[]).into_iter().map(Into::into).collect(); assert_eq!(areas(&o), GROUP_SECTIONS.iter().map(|s| s.0).collect::<Vec<_>>()); }
