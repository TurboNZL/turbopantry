//! What is probably in the house. Worked out from when things were bought, what somebody said and what was cooked. Two promises: a guess always says that it is
//! one, and it never takes the place of what a person said. With little to go on it says less: "bought 40 days ago" instead of a guess.
use crate::away::{home_day, Pause};
use crate::items::Item;
use crate::stock::{self, State as Stock};
use crate::amounts::Ingredient;
use serde::{Deserialize, Serialize};

pub const DAY: f64 = 86_400_000.0;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State { Have, Low, Out, /** bought once, too long ago to say */ Unsure, #[default] Never }
/// `at`: when, in milliseconds. `why`: the recipe it was used for, when cooking is what says it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Word { pub state: State, pub why: String, pub at: f64 }
/// What is known about one item: when it was bought (oldest first), what a person said last, and what cooking suggests.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Known { pub item_id: i64, pub bought: Vec<f64>, pub said: Option<Word>, pub used: Option<Word> }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status { pub state: State, pub guess: bool, pub why: String, /** how far through its usual time it is: 1 is due. 0 when that is not known */ pub due: f64 }

/// Whole days between two moments, by the calendar where the phone is (`offset` in minutes): yesterday evening is a day ago.
pub fn days_ago(at: f64, now: f64, offset: f64) -> i64 { let day = |t: f64| ((t + offset * 60_000.0) / DAY).floor() as i64; (day(now) - day(at)).max(0) }
fn bought(d: i64) -> String { match d { 0 => "bought today".into(), 1 => "bought yesterday".into(), d => format!("bought {d} days ago") } }
/// "6 days", "3 weeks"
fn span(d: f64) -> String { let d = d.round() as i64; if d >= 18 { let w = (d as f64 / 7.0).round() as i64; format!("{w} weeks") } else if d == 1 { "day".into() } else { format!("{d} days") } }

/// How many days it usually lasts: the middle of the last six gaps between shops. None before the third time it was bought, and none when the gaps have no pattern.
/// `away`: when nobody was at home; those days do not count.
pub fn rhythm(bought: &[f64], offset: f64, away: &[Pause]) -> Option<f64> {
    let mut days: Vec<i64> = bought.iter().map(|t| home_day(*t, offset, away)).collect(); days.sort(); days.dedup();
    let mut gaps: Vec<f64> = days.windows(2).map(|w| (w[1] - w[0]) as f64).collect(); let skip = gaps.len().saturating_sub(6); gaps.drain(..skip); if gaps.len() < 2 { return None; }
    let mut s = gaps.clone(); s.sort_by(f64::total_cmp); let mid = if s.len() % 2 == 1 { s[s.len() / 2] } else { (s[s.len() / 2 - 1] + s[s.len() / 2]) / 2.0 };
    let near = gaps.iter().filter(|g| (*g - mid).abs() <= (mid * 0.4).max(2.0)).count(); (near * 3 >= gaps.len() * 2).then_some(mid)
}

pub fn status(it: &Item, k: Option<&Known>, now: f64, offset: f64, away: &[Pause]) -> Status {
    let none = Known::default(); let k = k.unwrap_or(&none); let last = k.bought.iter().copied().fold(0.0, f64::max); let fresh = |w: &&Word| w.at >= last;
    let (said, used) = (k.said.as_ref().filter(fresh), k.used.as_ref().filter(fresh)); let sure = |state, why: String| Status { state, guess: false, why, due: 0.0 }; let guess = |state, why: String, due| Status { state, guess: true, why, due };
    if it.counted { let state = if it.out() { State::Out } else if it.low() || said.is_some_and(|w| w.state == State::Low) { State::Low } else { State::Have }; return sure(state, String::new()); }
    if let Some(w) = said { // stays until it is bought again, whatever else is known
        let d = days_ago(w.at, now, offset); let when = match d { 0 => "you said so today".into(), 1 => "you said so yesterday".into(), d => format!("you said so {d} days ago") };
        return sure(w.state, match used.filter(|u| u.at > w.at && w.state == State::Have) { Some(u) => format!("{when}, used for {} since", u.why), None => when });
    }
    if let Some(u) = used { return guess(u.state, format!("used for {}", u.why), 0.0); }
    if last == 0.0 { return if it.qty > 0.0 { guess(State::Have, String::new(), 0.0) } else { sure(State::Never, "not bought yet".into()) }; }
    let d = days_ago(last, now, offset); if d == 0 { return sure(State::Have, bought(0)); }
    let lived = (home_day(now, offset, away) - home_day(last, offset, away)).max(0); // the days it could have been used
    match rhythm(&k.bought, offset, away) {
        None if lived <= 14 => guess(State::Have, bought(d), 0.0),
        None => guess(State::Unsure, bought(d), 0.0),
        Some(r) => { let due = lived as f64 / r; if due < 0.8 { guess(State::Have, bought(d), due) } else if due < 1.2 { guess(State::Low, format!("you buy it about every {}", span(r)), due) } else if due < 3.0 { guess(State::Out, format!("usually gone after {}", span(r)), due) } else { guess(State::Unsure, bought(d), 0.0) } } // they stopped buying it
    }
}
/// In a list: "probably have", "Running low".
pub fn words(s: &Status) -> &'static str {
    match (s.state, s.guess) { (State::Have, true) => "probably have", (State::Low, true) => "probably low", (State::Out, true) => "probably out", (State::Have, _) => "got it", (State::Low, _) => "running low", (State::Out, _) => "out", (State::Unsure, _) => "not sure", (State::Never, _) => "need" }
}

/// What to offer before anybody asks: what is low or out, the most overdue first, and what a person said before what is guessed.
pub fn soon<'a>(all: impl Iterator<Item = (&'a Item, Status)>, most: usize) -> Vec<&'a Item> {
    let mut v: Vec<(&Item, Status)> = all.filter(|(_, s)| matches!(s.state, State::Low | State::Out)).collect();
    v.sort_by(|a, b| a.1.guess.cmp(&b.1.guess).then(b.1.due.total_cmp(&a.1.due)).then_with(|| crate::items::sort_names(&a.0.name, &b.0.name))); v.into_iter().take(most).map(|x| x.0).collect()
}

/// A line of a recipe going on the list. `need`: on which side it starts. `qty` and `unit`: how much to put on the list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Side { pub need: bool, pub qty: Option<f64>, pub unit: Option<String> }
pub fn side(ing: &Ingredient, factor: f64, it: Option<&Item>, s: Option<&Status>, last_days: Option<i64>) -> Side {
    let whole = |need| Side { need, qty: ing.quantity.map(|q| crate::text::round_to(ing.quantity_max.unwrap_or(q) * factor, 1000.0)), unit: ing.unit.clone() };
    let (Some(it), Some(s)) = (it, s) else { return whole(true) };
    if it.counted { let st = stock::status(ing, factor, Some(it)); return match st.state { Stock::Enough | Stock::Unknown => whole(false), _ => match st.missing { Some(m) => Side { need: true, qty: Some(crate::text::round_to(m, 1000.0)), unit: it.unit.clone() }, None => whole(true) } }; }
    whole(match s.state { State::Have => false, State::Unsure => last_days.is_none_or(|d| d > 90), _ => true })
}

/// What cooking probably finished. Only things that are bought to be used at once: a jar or a bag of flour lasts longer than anybody can guess.
pub fn used_up(it: &Item) -> Option<State> {
    if it.counted { return None; }
    match it.category.as_str() {
        "Beef & lamb" | "Chicken & turkey" | "Pork & bacon" | "Mince & sausages" | "Fish & seafood" | "Salad & greens" => Some(State::Out),
        "Milk & cream" => Some(if it.name.to_lowercase().contains("cream") { State::Out } else { State::Low }),
        "Eggs" => Some(State::Low), _ => None,
    }
}
