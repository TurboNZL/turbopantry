//! The order a shop is walked in, learned from the order things were ticked off. One odd trip never turns a learned order round, and ticks that were not made while
//! walking (at the till, at home, all at once) teach nothing.
use crate::items::GROUP_SECTIONS;

/// A tick: the shop group of the thing, and when (milliseconds).
pub type Tick = (String, f64);
const TOGETHER: f64 = 6_000.0;
/// The part of a trip that was a walk through a shop, or None when there was none.
fn walked(trip: &[Tick]) -> Option<Vec<(&str, f64)>> {
    let mut t: Vec<(&str, f64)> = trip.iter().map(|(g, at)| (g.as_str(), *at)).collect(); t.sort_by(|a, b| a.1.total_cmp(&b.1));
    // half an hour without a tick is another occasion: the longest one is the shopping
    let mut parts: Vec<Vec<(&str, f64)>> = vec![]; for x in t { match parts.last_mut() { Some(p) if x.1 - p.last().unwrap().1 <= 1_800_000.0 => p.push(x), _ => parts.push(vec![x]) } }
    let t = parts.into_iter().max_by_key(Vec::len)?; let gaps: Vec<f64> = t.windows(2).map(|w| w[1].1 - w[0].1).collect(); let mut groups: Vec<&str> = t.iter().map(|x| x.0).collect(); groups.sort(); groups.dedup();
    (t.len() >= 4 && groups.len() >= 3 && t.last()?.1 - t[0].1 >= 120_000.0 && gaps.iter().filter(|g| **g < TOGETHER).count() * 2 <= gaps.len()).then_some(t)
}
/// Whether a trip can teach anything.
pub fn counts(trip: &[Tick]) -> bool { walked(trip).is_some() }

/// The places in `base` that were reached change places among each other; the others stay where they are. `at`: when a place was reached, for each trip.
fn sort<'a>(base: &[&'a str], prior: f64, walks: &[Vec<(&str, f64)>]) -> Vec<&'a str> {
    // when a place was reached is the middle of its ticks: one thing picked up on the way back does not move it
    let at: Vec<Vec<Option<f64>>> = walks.iter().map(|w| base.iter().map(|b| { let mut t: Vec<f64> = w.iter().filter(|x| x.0 == *b).map(|x| x.1).collect(); t.sort_by(f64::total_cmp); t.get(t.len().saturating_sub(1) / 2).copied() }).collect()).collect();
    let seen: Vec<usize> = (0..base.len()).filter(|i| at.iter().any(|w| w[*i].is_some())).collect();
    let before = |a: usize, b: usize| -> f64 { at.iter().map(|w| match (w[a], w[b]) { (Some(x), Some(y)) if (x - y).abs() >= TOGETHER => if x < y { 1.0 } else { -1.0 }, _ => 0.0 }).sum::<f64>() + if a < b { prior } else { -prior } };
    let mut sorted: Vec<(usize, usize)> = seen.iter().map(|a| (*a, seen.iter().filter(|b| *b != a && before(*a, **b) > 0.0).count())).collect(); sorted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut out = base.to_vec(); for (place, (from, _)) in seen.iter().zip(sorted) { out[*place] = base[from]; } out
}
/// `base`: the order so far, set by hand (`hand`) or the ordinary one. `trips`: since then, oldest first; the last eight count. First the parts of the shop, whole,
/// because where the milk is the cheese is not far; then the groups within each part. A hand-made order takes two trips to change, the ordinary one a single trip.
pub fn order(base: &[String], hand: bool, trips: &[Vec<Tick>]) -> Vec<String> {
    let walks: Vec<Vec<(&str, f64)>> = trips.iter().filter_map(|t| walked(t)).collect(); if walks.is_empty() { return base.to_vec(); }
    let walks = &walks[walks.len().saturating_sub(8)..]; let prior = if hand { 1.5 } else { 0.5 };
    let whole: Vec<Vec<(&str, f64)>> = walks.iter().map(|w| w.iter().map(|x| (area(x.0), x.1)).collect()).collect();
    sort(&areas(base), prior, &whole).into_iter().flat_map(|a| sort(&base.iter().map(String::as_str).filter(|g| area(g) == a).collect::<Vec<_>>(), prior, walks)).map(Into::into).collect()
}

/// Where a shop's order comes from. The screens only ask for a `Plan`; another source (a list of aisles, say) is one more line here and nothing else changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source { /** the order most supermarkets have */ Usual, ByHand, /** from this many trips */ Learned(usize) }
pub struct Plan { pub order: Vec<String>, pub source: Source }
/// `by_hand`: the order somebody made, and what they left out comes last. `trips`: only those made since then.
pub fn plan(by_hand: &[String], trips: &[Vec<Tick>]) -> Plan {
    let base: Vec<String> = crate::items::group_order(by_hand).into_iter().map(Into::into).collect(); let n = trips.iter().filter(|t| counts(t)).count();
    Plan { order: order(&base, !by_hand.is_empty(), trips), source: if n > 0 { Source::Learned(n) } else if by_hand.is_empty() { Source::Usual } else { Source::ByHand } }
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
