//! The order a shop is walked in, learned from the order things were ticked off. One odd trip never turns a learned order round, and ticks that were not made while
//! walking (at the till, at home, all at once) teach nothing.
use crate::items::GROUP_SECTIONS;

/// A tick: the shop group of the thing, and when (milliseconds).
pub type Tick = (String, f64);
const TOGETHER: f64 = 6_000.0;
/// The groups of a trip and when each was reached, or None when it was no walk through a shop.
fn walked(trip: &[Tick]) -> Option<Vec<(&str, f64)>> {
    let mut t: Vec<(&str, f64)> = trip.iter().map(|(g, at)| (g.as_str(), *at)).collect(); t.sort_by(|a, b| a.1.total_cmp(&b.1));
    // half an hour without a tick is another occasion: the longest one is the shopping
    let mut parts: Vec<Vec<(&str, f64)>> = vec![]; for x in t { match parts.last_mut() { Some(p) if x.1 - p.last().unwrap().1 <= 1_800_000.0 => p.push(x), _ => parts.push(vec![x]) } }
    let t = parts.into_iter().max_by_key(Vec::len)?; let gaps: Vec<f64> = t.windows(2).map(|w| w[1].1 - w[0].1).collect();
    if t.len() < 4 || t.last()?.1 - t[0].1 < 120_000.0 || gaps.iter().filter(|g| **g < TOGETHER).count() * 2 > gaps.len() { return None; }
    let mut out: Vec<(&str, f64)> = vec![]; for (g, _) in &t { if !out.iter().any(|o| o.0 == *g) { let mut at: Vec<f64> = t.iter().filter(|x| x.0 == *g).map(|x| x.1).collect(); at.sort_by(f64::total_cmp); out.push((g, at[(at.len() - 1) / 2])); } }
    (out.len() >= 3).then_some(out)
}
/// Whether a trip can teach anything.
pub fn counts(trip: &[Tick]) -> bool { walked(trip).is_some() }

/// `base`: the order so far, set by hand (`hand`) or the ordinary one. `trips`: since then, oldest first; the last eight count. Only groups that were walked past
/// move, and only among each other's places.
pub fn order(base: &[String], hand: bool, trips: &[Vec<Tick>]) -> Vec<String> {
    let walks: Vec<Vec<(&str, f64)>> = trips.iter().filter_map(|t| walked(t)).collect(); let walks = &walks[walks.len().saturating_sub(8)..];
    let seen: Vec<usize> = (0..base.len()).filter(|i| walks.iter().any(|w| w.iter().any(|x| x.0 == base[*i]))).collect();
    // a hand-made order takes two trips to change, the ordinary one a single trip
    let before = |a: usize, b: usize| -> f64 {
        let votes: f64 = walks.iter().map(|w| { let at = |i: usize| w.iter().find(|x| x.0 == base[i]).map(|x| x.1); match (at(a), at(b)) { (Some(x), Some(y)) if (x - y).abs() >= TOGETHER => if x < y { 1.0 } else { -1.0 }, _ => 0.0 } }).sum();
        votes + if hand { 1.5 } else { 0.5 } * if a < b { 1.0 } else { -1.0 }
    };
    let mut sorted: Vec<(usize, i64)> = seen.iter().map(|a| (*a, seen.iter().filter(|b| *b != a && before(*a, **b) > 0.0).count() as i64)).collect(); sorted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut out = base.to_vec(); for (place, (from, _)) in seen.iter().zip(sorted) { out[*place] = base[from].clone(); } out
}

/// The part of the shop a group is in: "Fresh produce".
pub fn area(group: &str) -> &'static str { GROUP_SECTIONS.iter().find(|s| s.1.contains(&group)).map_or("Other", |s| s.0) }
/// The parts of the shop in the order they are reached: by the middle of their groups' places.
pub fn areas(order: &[String]) -> Vec<&'static str> {
    let mut v: Vec<(&str, usize)> = GROUP_SECTIONS.iter().map(|(s, g)| { let mut p: Vec<usize> = order.iter().enumerate().filter(|(_, x)| g.contains(&x.as_str())).map(|x| x.0).collect(); p.sort(); (*s, p.get(p.len().saturating_sub(1) / 2).copied().unwrap_or(usize::MAX)) }).collect();
    v.sort_by_key(|x| x.1); v.into_iter().map(|x| x.0).collect()
}
/// Two parts of the shop trade places; within each the order stays.
pub fn swap(order: &[String], a: &str, b: &str) -> Vec<String> {
    let mut v = areas(order); let (Some(i), Some(j)) = (v.iter().position(|x| *x == a), v.iter().position(|x| *x == b)) else { return order.to_vec() }; v.swap(i, j);
    v.iter().flat_map(|s| order.iter().filter(move |g| area(g) == *s).cloned()).collect()
}
/// What changed, in words: "Dairy & eggs comes before Bakery".
pub fn learned(was: &[String], now: &[String]) -> Option<String> { let (a, b) = (areas(was), areas(now)); let i = (0..a.len()).find(|i| a[*i] != b[*i])?; Some(format!("{} comes before {}", b[i], a[i])) }
