//! The method of a recipe: which ingredients a step names, the amounts in front of them, and the times in it. From packages/shared/src/method.ts.
use crate::amounts::{format_quantity, parse_ingredient, parse_quantity, unit_label};
use crate::text::{group, re, round, rx, trim};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Segment { pub text: String, #[serde(skip_serializing_if = "std::ops::Not::not")] pub bold: bool }
/// A time in a text, by its place in bytes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeSpan { pub start: usize, pub end: usize, pub seconds: f64 }

/// Drops lines that are only a number or a heading ("Step 3", "Method:") and the number in front of a step.
pub fn clean_steps(steps: &[String]) -> Vec<String> {
    steps.iter().map(|s| trim(s)).filter(|s| !s.is_empty() && !rx!(r"^(?:step\s*)?\d+\s*[.):]?$").is_match(s) && !rx!(r"^(?:directions?|method|instructions?|steps?|preparation)\s*:?$").is_match(s))
        .map(|s| rx!(r"^\s*(?:step\s*)?\d+\s*[.)]\s+").replace(s, "").into_owned()).collect()
}

const LEAD: &[&str] = &["fresh", "large", "small", "medium", "big", "ripe", "dried", "dry", "ground", "whole", "raw", "cooked", "frozen", "tinned", "canned", "finely", "roughly", "thinly", "chopped", "sliced", "grated", "crushed", "minced", "unsalted", "salted", "extra", "light", "thickened", "plain", "shortcut", "free", "range", "australian", "organic", "and", "or", "of", "the", "a"];
const NEVER: &[&str] = &["cup", "cups", "can", "cans", "pinch", "taste", "other", "more", "some", "each", "extra", "optional", "serve", "about", "plus", "such", "mix", "one", "two", "large", "small"];

/// How a step might call it, longest first: "fresh fettuccine pasta", "fettuccine pasta", "pasta".
pub fn name_variants(name: &str) -> Vec<String> {
    let low = rx!(r"\([^)]*\)").replace_all(&name.to_lowercase(), " ").into_owned();
    let t: Vec<&str> = low.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '\'' | '’' | '-'))).filter(|w| !w.is_empty()).collect();
    let mut out: Vec<String> = vec![];
    let mut add = |w: &[&str]| { let s = w.join(" "); if s.chars().count() >= 3 && !(w.len() == 1 && NEVER.contains(&w[0])) && !out.contains(&s) { out.push(s); } };
    add(&t);
    let start = t.iter().take(t.len().saturating_sub(1)).take_while(|w| LEAD.contains(w)).count();
    add(&t[start..]);
    if t.len() >= 2 { add(&t[t.len() - 2..]); }
    for w in [t.get(start), t.last()].into_iter().flatten() { if w.chars().count() >= 3 && !LEAD.contains(w) { add(&[w]); } }
    out.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    out
}

/// Where an amount directly in front of an ingredient begins: "2 cloves ", "175g ", "1 1/2 tsp of ".
fn amount_before(text: &str) -> Option<usize> {
    const NUM: &str = r"(?:\d+\s+\d+/\d+|\d+(?:[.,]\d+)?\s*[¼½¾⅓⅔⅛]|\d+/\d+|\d+(?:[.,]\d+)?|[¼½¾⅓⅔⅛])";
    const UNITS: &str = "(?:cups?|tbsps?|tablespoons?|tsps?|teaspoons?|kgs?|mgs?|g|ml|l|oz|ozs|lbs?|pounds?|cloves?|cans?|tins?|slices?|pieces?|sprigs?|bunch(?:es)?|sticks?|heads?|stalks?|pinch(?:es)?|handfuls?|packets?)";
    rx!(format!(r"(?:^|[\s(])((?:about\s+|around\s+)?{NUM}\s*(?:x\s*)?(?:{UNITS}\b\.?\s*)?(?:of\s+)?)$")).captures(text).map(|c| c.get(1).unwrap().start())
}
/// "1/2 cup " doubled is "1 cup ". What cannot be read stays as it is.
pub fn scale_amount_text(text: &str, factor: f64) -> String {
    let t = trim(text); if t.ends_with(['x', 'X']) { return text.into(); }
    let end = text.trim_end_matches(crate::text::is_space).len(); let trail = if end < text.len() { &text[end..] } else { " " };
    let bare = rx!(r"\s*\bof$").replace(t, "").into_owned();
    let p = parse_ingredient(&format!("{bare} x"), None);
    let Some(q) = p.quantity.filter(|_| trim(&p.name) == "x") else { return text.into() };
    let many = p.quantity_max.map(|m| format!("–{}", format_quantity(m * factor))).unwrap_or_default();
    let unit = match p.unit.as_deref() { None => String::new(), Some(u) if rx!(r"^\d+(?:[.,]\d+)?(?:g|kg|ml|l|mg|oz|lb)\b").is_match(t) => u.into(), u => format!(" {}", unit_label(u, Some(p.quantity_max.unwrap_or(q) * factor))) };
    format!("{}{many}{unit}{}{trail}", format_quantity(q * factor), if rx!(r"\bof$").is_match(t) { " of" } else { "" })
}

/// A step in plain and bold pieces: bold is what the recipe's ingredients are called. An amount in front of one follows `factor`, or goes with `hide`.
pub fn highlight_step(step: &str, names: &[&str], hide: bool, factor: f64) -> Vec<Segment> {
    let mut all: Vec<String> = vec![]; for n in names { for v in name_variants(n) { if !all.contains(&v) { all.push(v); } } }
    all.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    let whole = || vec![Segment { text: step.into(), bold: false }];
    if all.is_empty() { return whole(); }
    let any: Vec<String> = all.iter().map(|v| v.split(' ').map(regex_lite::escape).collect::<Vec<_>>().join(r"\s+")).collect();
    let (mut out, mut at) = (vec![], 0);
    for m in re(&format!(r"\b(?:{})(?:es|s)?\b", any.join("|"))).find_iter(step) {
        let mut before = step[at..m.start()].to_string();
        if hide || factor != 1.0 { if let Some(i) = amount_before(&before) { let amount = before.split_off(i); if !hide { before += &scale_amount_text(&amount, factor); } } }
        if !before.is_empty() { out.push(Segment { text: before, bold: false }); }
        out.push(Segment { text: m.as_str().into(), bold: true }); at = m.end();
    }
    if at < step.len() { out.push(Segment { text: step[at..].into(), bold: false }); }
    if out.is_empty() { whole() } else { out }
}

/// The times in a text ("20 minutes", "1 hour 30 minutes", "10-15 min"); a range counts as its average.
pub fn find_times(text: &str) -> Vec<TimeSpan> {
    const N: &str = r"\d+(?:[.,]\d+)?|\d+\s*[¼½¾⅓⅔⅛]|[¼½¾⅓⅔⅛]|\d+\s+\d+/\d+|\d+/\d+";
    let num = |t: Option<&str>| t.and_then(|t| parse_quantity(&t.replacen(',', ".", 1))).unwrap_or(0.0);
    rx!(format!(r"\b(?:({N})\s*(hours?|hrs?)\s*(?:and\s*)?({N})\s*(minutes?|mins?)|({N})(?:\s*(?:-|–|—|to)\s*({N}))?\s*(hours?|hrs?|minutes?|mins?|seconds?|secs?))\b")).captures_iter(text).filter_map(|m| {
        let seconds = if m.get(1).is_some() { num(group(&m, 1)) * 3600.0 + num(group(&m, 3)) * 60.0 } else {
            let one = num(group(&m, 5)); let n = if m.get(6).is_some() { (one + num(group(&m, 6))) / 2.0 } else { one };
            n * match m[7].as_bytes()[0] { b'h' | b'H' => 3600.0, b'm' | b'M' => 60.0, _ => 1.0 }
        };
        let r = m.get(0).unwrap().range();
        (1.0..=172_800.0).contains(&seconds).then(|| TimeSpan { start: r.start, end: r.end, seconds: round(seconds) })
    }).collect()
}
