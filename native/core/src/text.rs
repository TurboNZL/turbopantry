//! Text the way the TypeScript sees it, so that both give the same answers: what counts as a space, how numbers are written, how names are sorted.
use regex_lite::{Captures, Regex, RegexBuilder};
use std::cmp::Ordering;

const SPACES: &str = r"\s\u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}";
pub(crate) fn is_space(c: char) -> bool { matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}') }
pub(crate) fn trim(s: &str) -> &str { s.trim_matches(is_space) }
/// Every run of spaces becomes one, and none at the ends.
pub(crate) fn squash(s: &str) -> String { s.split(is_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ") }

/// A pattern that ignores capitals, with JavaScript's idea of a space.
pub(crate) fn re(p: &str) -> Regex {
    let p = p.replace(r"[^\s", "[^\u{1}").replace(r"[\s", "[\u{1}").replace(r"\s", "[\u{1}]").replace(r"\S", "[^\u{1}]").replace('\u{1}', SPACES);
    RegexBuilder::new(&p).case_insensitive(true).build().expect("a pattern of this file")
}
/// `rx!("...")`: made once, on first use.
macro_rules! rx { ($p:expr) => {{ static R: std::sync::LazyLock<regex_lite::Regex> = std::sync::LazyLock::new(|| $crate::text::re(&$p)); &*R }}; }
pub(crate) use rx;
pub(crate) fn group<'a>(c: &Captures<'a>, i: usize) -> Option<&'a str> { c.get(i).map(|m| m.as_str()) }

/// Math.round: halves go up.
pub(crate) fn round(n: f64) -> f64 { let f = n.floor(); if n - f >= 0.5 { f + 1.0 } else { f } }
pub(crate) fn round_to(n: f64, places: f64) -> f64 { round(n * places) / places }
/// "Boxes" from "boxes".
pub(crate) fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }

/// How names sort: as a browser does it for English, for the letters that turn up in a kitchen. Marks and digits come before letters, accents and capitals only
/// decide between names that are otherwise the same.
pub fn compare(a: &str, b: &str) -> Ordering {
    let key = |s: &str| s.chars().map(weigh).collect::<Vec<_>>();
    let (x, y) = (key(a), key(b));
    let part = |k: &[(u32, u32, bool)], f: fn(&(u32, u32, bool)) -> u32| k.iter().map(f).collect::<Vec<_>>();
    part(&x, |w| w.0).cmp(&part(&y, |w| w.0)).then_with(|| part(&x, |w| w.1).cmp(&part(&y, |w| w.1))).then_with(|| part(&x, |w| w.2 as u32).cmp(&part(&y, |w| w.2 as u32)))
}
const MARKS: &str = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
fn weigh(c: char) -> (u32, u32, bool) {
    if is_space(c) { return (1, 0, false); }
    if let Some(i) = MARKS.find(c) { return (2 + i as u32, 0, false); }
    let (base, accent) = plain(c); let low = base.to_ascii_lowercase();
    if low.is_ascii_alphanumeric() { (100 + low as u32, accent, base.is_ascii_uppercase()) } else { (1000 + c as u32, 0, false) }
}
fn plain(c: char) -> (char, u32) {
    const T: &[(&str, char)] = &[("àáâãäå", 'a'), ("ÀÁÂÃÄÅ", 'A'), ("ç", 'c'), ("Ç", 'C'), ("èéêë", 'e'), ("ÈÉÊË", 'E'), ("ìíîï", 'i'), ("ÌÍÎÏ", 'I'), ("ñ", 'n'), ("Ñ", 'N'), ("òóôõö", 'o'), ("ÒÓÔÕÖ", 'O'), ("ùúûü", 'u'), ("ÙÚÛÜ", 'U'), ("ýÿ", 'y'), ("Ý", 'Y'), ("ā", 'a'), ("ē", 'e'), ("ī", 'i'), ("ō", 'o'), ("ū", 'u'), ("Ā", 'A'), ("Ē", 'E'), ("Ī", 'I'), ("Ō", 'O'), ("Ū", 'U')];
    for (set, base) in T { if let Some(i) = set.chars().position(|x| x == c) { return (*base, i as u32 + if set.chars().count() == 1 { 9 } else { 1 }); } }
    (c, 0)
}
