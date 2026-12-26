//! The things a household keeps: their names, finding and matching them, their shop groups and how they are counted. From packages/shared/src/items.ts.
use crate::amounts::{dimension_of, grams_per_cup, parse_ingredient, Dimension, Ingredient};
use crate::groups::GROUP_WORDS;
pub use crate::groups::GROUP_SECTIONS;
pub use crate::text::compare as sort_names;
use crate::text::{capital, compare, is_space, rx, squash, trim};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CountMode { #[default] Amount, Chunks, Weight }
impl CountMode {
    pub const ALL: [(CountMode, &'static str, &'static str); 3] = [(CountMode::Amount, "amount", "Amounts"), (CountMode::Chunks, "chunks", "Weight in chunks"), (CountMode::Weight, "weight", "Weight")];
    pub fn from_id(id: &str) -> CountMode { Self::ALL.iter().find(|m| m.1 == id).map(|m| m.0).unwrap_or_default() }
    pub fn id(self) -> &'static str { Self::ALL.iter().find(|m| m.0 == self).unwrap().1 }
}

/// Something the household keeps or buys. The stock (`qty`) is in its own unit; no unit means each.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub id: i64, pub name: String, pub aliases: Vec<String>, pub category: String, pub unit: Option<String>, pub qty: f64, pub step: f64, pub default_qty: f64, pub min_qty: f64,
    pub mode: CountMode, pub tracked: bool, pub grams_per_cup: Option<f64>, pub place: Option<String>, pub essential: bool,
    /// Somebody keeps count of it. Without this the amount means nothing and is not shown.
    pub counted: bool,
}
impl Item {
    pub fn title(&self) -> String { title_case(&self.name) }
    pub fn unit(&self) -> Option<&str> { self.unit.as_deref() }
    pub fn out(&self) -> bool { self.qty <= 0.0 }
    pub fn low(&self) -> bool { self.min_qty > 0.0 && self.qty <= self.min_qty }
    pub fn cup(&self) -> Option<f64> { grams_per_cup(&self.name, self.grams_per_cup) }
    /// Its name and the other ways recipes write it.
    pub fn names(&self) -> impl Iterator<Item = &str> { std::iter::once(self.name.as_str()).chain(self.aliases.iter().map(String::as_str)) }
}

pub const PLACES: &[&str] = &["Fridge", "Freezer", "Pantry", "Cupboard", "Other"];
pub fn groups() -> impl Iterator<Item = &'static str> { GROUP_SECTIONS.iter().flat_map(|s| s.1.iter().copied()) }
/// The order the groups are walked in: the store's own first, then what it leaves out.
pub fn group_order(own: &[String]) -> Vec<&'static str> {
    let mut out: Vec<&str> = own.iter().filter_map(|o| groups().find(|g| g == o)).collect();
    let rest: Vec<&str> = groups().filter(|g| !out.contains(g)).collect(); out.extend(rest); out
}

// ---------- names ----------
/// Names are kept as typed and shown like this: "free range EGGS" is "Free Range Eggs".
pub fn title_case(name: &str) -> String {
    const SMALL: &[&str] = &["and", "or", "of", "with", "in", "on", "the", "a", "an", "to", "for", "de", "la"];
    squash(name).split(' ').enumerate().map(|(i, w)| {
        let low = w.to_lowercase(); let n = w.chars().count();
        if i > 0 && SMALL.contains(&low.as_str()) { return low; }
        if (2..=3).contains(&n) && w == w.to_uppercase() && w.as_bytes().windows(2).any(|p| p.iter().all(u8::is_ascii_uppercase)) { return w.into(); } // UHT, BBQ
        let mut first = true;
        low.chars().map(|c| { let up = first && (c.is_ascii_lowercase() || ('\u{e0}'..='\u{24f}').contains(&c)); first = matches!(c, '-' | '/' | '('); if up { c.to_uppercase().collect() } else { c.to_string() } }).collect::<String>()
    }).collect::<Vec<_>>().join(" ")
}
// how something is cut or sold, not what it is. The kind of pasta is not one of them: it changes a dish.
const DROP: &[&str] = &["fresh", "large", "small", "medium", "big", "finely", "roughly", "thinly", "thickly", "chopped", "sliced", "grated", "crushed", "minced", "diced", "shredded", "ripe", "free", "range", "australian", "organic", "new", "zealand", "nz", "pure", "the", "a", "an", "of", "and", "or", "to", "taste", "optional", "bunch", "pinch"];
fn singular(w: &str) -> String {
    let ends = |all: &[&str]| all.iter().any(|e| w.ends_with(e));
    if w.len() > 4 && w.ends_with("ies") { format!("{}y", &w[..w.len() - 3]) } else if w.len() > 4 && ends(&["oes", "ches", "shes", "sses", "xes"]) { w[..w.len() - 2].into() } else if w.len() > 3 && w.ends_with('s') && !ends(&["ss", "us", "is"]) { w[..w.len() - 1].into() } else { w.into() }
}
fn no_brackets(s: &str) -> String { rx!(r"\([^)]*\)").replace_all(s, " ").into_owned() }
fn split_words(low: &str) -> impl Iterator<Item = &str> { low.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit())).filter(|w| !w.is_empty()) }
/// The words that say what it is: "Coles Free Range Eggs" is [coles, egg].
pub fn name_tokens(name: &str) -> Vec<String> { split_words(&no_brackets(&name.to_lowercase())).map(singular).filter(|w| !DROP.contains(&w.as_str())).collect() }
fn token_set(name: &str) -> Vec<String> { let mut out: Vec<String> = vec![]; for t in name_tokens(name) { if !out.contains(&t) { out.push(t); } } out }
/// Two names with the same key are the same thing, whatever the order of their words.
pub fn item_key(name: &str) -> String { let mut t = token_set(name); t.sort(); t.join(" ") }
/// What a new item made from a recipe's line is called.
pub fn clean_item_name(name: &str) -> String {
    let bare = no_brackets(name); let words: Vec<&str> = bare.split(is_space).filter(|w| !w.is_empty()).collect();
    let kept: Vec<&str> = words.iter().copied().filter(|w| !DROP.contains(&w.to_lowercase().chars().filter(char::is_ascii_lowercase).collect::<String>().as_str())).collect();
    let out = (if kept.is_empty() { words } else { kept }).join(" "); let out = trim(out.trim_end_matches([',', ';', '.'])).to_lowercase();
    if out.is_empty() { name.into() } else { capital(&out) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchKind { Broader, Narrower, Related }
pub struct Match<'a> { pub exact: Option<&'a Item>, pub candidates: Vec<(&'a Item, MatchKind)> }
/// Which items a recipe's ingredient could be. `exact` is the same words and safe to link; the others are only ever offered, because "pasta" is not "fettuccine".
pub fn match_items<'a>(name: &str, items: &'a [Item]) -> Match<'a> {
    let (key, toks) = (item_key(name), token_set(name)); let mut m = Match { exact: None, candidates: vec![] };
    if toks.is_empty() { return m; }
    let mut found: Vec<(&Item, MatchKind, f64)> = vec![];
    for item in items {
        let keys: Vec<(String, Vec<String>)> = item.names().map(|n| (item_key(n), token_set(n))).filter(|k| !k.1.is_empty()).collect();
        if keys.iter().any(|k| k.0 == key) { m.exact = m.exact.or(Some(item)); continue; }
        let mut best: Option<(MatchKind, f64)> = None;
        for (_, k) in &keys {
            let shared = k.iter().filter(|t| toks.contains(t)).count(); if shared == 0 { continue; }
            let kind = if shared == k.len() { MatchKind::Broader } else if shared == toks.len() { MatchKind::Narrower } else { MatchKind::Related };
            let score = if kind == MatchKind::Related { 0.0 } else { 10.0 } + shared as f64 / k.len().max(toks.len()) as f64;
            if best.is_none_or(|b| score > b.1) { best = Some((kind, score)); }
        }
        if let Some((k, s)) = best { found.push((item, k, s)); }
    }
    found.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| compare(&a.0.name, &b.0.name)));
    m.candidates = found.into_iter().take(4).map(|(i, k, _)| (i, k)).collect(); m
}

/// One letter more, less or different: "yoghurt" and "yogurt".
fn near(x: &str, y: &str) -> bool {
    if x == y { return true; }
    if x.len() < 5 || y.len() < 5 || x.len().abs_diff(y.len()) > 1 { return false; }
    let i = x.bytes().zip(y.bytes()).take_while(|(a, b)| a == b).count(); let (a, b) = (&x[i..], &y[i..]); let cut = |s: &str| s.get(1..).unwrap_or("").to_string();
    cut(a) == cut(b) || cut(a) == b || a == cut(b)
}
/// Items that might be the same thing, for the person to decide. `apart`: pairs ("3:7") they said are different.
pub fn find_duplicates<'a>(items: &'a [Item], apart: &[String]) -> Vec<(&'a Item, &'a Item, &'static str)> {
    let toks: Vec<Vec<String>> = items.iter().map(|i| token_set(&i.name)).collect(); let mut out = vec![];
    for x in 0..items.len() { for y in x + 1..items.len() {
        let (a, b, ta, tb) = (&items[x], &items[y], &toks[x], &toks[y]);
        if ta.is_empty() || tb.is_empty() || apart.contains(&format!("{}:{}", a.id.min(b.id), a.id.max(b.id))) { continue; }
        let within = |p: &[String], q: &[String]| p.iter().all(|t| q.contains(t));
        if ta.len() != tb.len() && (within(ta, tb) || within(tb, ta)) { out.push((a, b, "less-specific")); }
        else if ta.len() == tb.len() && ta.iter().all(|t| tb.iter().any(|u| near(t, u))) && tb.iter().all(|u| ta.iter().any(|t| near(t, u))) { out.push((a, b, "spelling")); }
    } }
    out
}

/// The shop group a name most likely belongs to. The end of a name says what it is: "avocado oil" is an oil.
pub fn guess_category(name: &str) -> &'static str {
    static WORDS: LazyLock<Vec<(&str, String)>> = LazyLock::new(|| GROUP_WORDS.iter().flat_map(|(g, ws)| ws.iter().map(|w| (*g, name_tokens(w).join(" ")))).filter(|w| !w.1.is_empty()).collect());
    let n = format!(" {} ", name_tokens(name).join(" ")); let mut best = ("Other", 0);
    for (g, t) in WORDS.iter() { let t = format!(" {t} "); if n.contains(&t) { let s = t.len() + if n.ends_with(&t) { 1000 } else { 0 }; if s > best.1 { best = (g, s); } } }
    best.0
}

// ---------- counting ----------
/// How much one tap changes it, and how much is bought when nobody says: the same to begin with.
pub fn default_amount(unit: Option<&str>, mode: CountMode) -> f64 {
    match unit { Some("g" | "ml") => 500.0, Some("kg" | "l") => if mode == CountMode::Chunks { 0.5 } else { 1.0 }, Some("cup") => 2.0, _ => 1.0 }
}
/// For taking an exact amount out after cooking.
pub fn fine_step(unit: Option<&str>) -> f64 { match unit { Some("g" | "ml") => 25.0, Some("kg" | "l") => 0.05, Some("cup") => 0.25, _ => 1.0 } }
/// The unit something gets when the way it is counted changes.
pub fn unit_for_mode(unit: Option<&str>, mode: CountMode) -> Option<String> { if mode == CountMode::Amount { None } else { Some(unit.filter(|u| matches!(*u, "g" | "kg" | "ml" | "l")).unwrap_or("g").into()) } }
/// The unit a new item made from a recipe's line is counted in.
pub fn suggest_item_unit(i: &Ingredient) -> Option<String> {
    let u = i.unit.as_deref();
    Some(match dimension_of(u) {
        Dimension::Count => return i.unit.clone(),
        Dimension::Mass => if u == Some("kg") { "kg" } else { "g" },
        Dimension::Volume if matches!(u, Some("cup" | "tbsp" | "tsp")) && grams_per_cup(&i.name, None).is_some() => "g",
        Dimension::Volume if matches!(u, Some("tbsp" | "tsp")) => return None, // spices and sauces: a jar, counted as one
        Dimension::Volume if u == Some("cup") && !poured(&i.name) => "g",
        Dimension::Volume => "ml",
    }.into())
}
fn poured(name: &str) -> bool { rx!(r"\b(?:milk|cream|water|stock|broth|juice|oil|vinegar|wine|beer|sauce|syrup|yoghurt|yogurt|buttermilk|passata|coconut|soup|cider|liqueur|custard|honey|molasses|puree|pur[éÉ]e)\b").is_match(name) }

// ---------- finding ----------
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct QuickAdd { pub qty: Option<f64>, pub unit: Option<String>, pub words: String }
/// "750 grams ch" is 750 g and "ch". A bare number has no unit: it is counted in the item's own.
pub fn parse_quick_add(text: &str) -> QuickAdd {
    let t = trim(text); let plain = QuickAdd { qty: None, unit: None, words: t.into() };
    if !t.starts_with(|c: char| c.is_ascii_digit() || ('\u{bc}'..='\u{be}').contains(&c) || ('\u{2150}'..='\u{215e}').contains(&c)) { return plain; }
    let p = parse_ingredient(t, None);
    if p.quantity.is_none() || (p.unit.is_none() && rx!(r"^\d+[a-z]").is_match(t)) { return plain; } // "7up" is a name
    QuickAdd { qty: p.quantity, unit: p.unit, words: trim(&p.name).into() }
}
/// Every word typed must start a word of the name or of another name: "chick bre" finds "Chicken Breast".
pub fn search_items<'a>(items: &'a [Item], query: &str, limit: usize) -> Vec<&'a Item> {
    let q = query.to_lowercase(); let words: Vec<&str> = split_words(&q).collect(); if words.is_empty() { return vec![]; }
    let joined = words.join(" ");
    let mut hits: Vec<(&Item, u8)> = items.iter().filter_map(|i| i.names().filter_map(|n| {
        let low = n.to_lowercase(); let toks: Vec<&str> = split_words(&low).collect();
        if !words.iter().all(|w| toks.iter().any(|t| t.starts_with(w))) { return None; }
        Some(if low.starts_with(&joined) { 0 } else if toks[0].starts_with(words[0]) { 1 } else { 2 })
    }).min().map(|s| (i, s))).collect();
    hits.sort_by(|a, b| a.1.cmp(&b.1).then(b.0.tracked.cmp(&a.0.tracked)).then_with(|| compare(&a.0.name, &b.0.name)));
    hits.into_iter().take(limit).map(|h| h.0).collect()
}
