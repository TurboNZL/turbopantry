//! Away from home: a list of its own, on this phone alone. Nothing of it reaches the kitchen, the list or the order of a shop at home, so all of it stands apart and
//! the rest of the app only asks whether it is on. What it does change at home is time: while nobody is there, nothing is used up, and those days do not count.
//! It never ends by itself; when it seems forgotten it asks.
use crate::kitchen::DAY;
use serde::{Deserialize, Serialize};

/// Something to buy there. `got`: when it was bought. `home`: it comes along home.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Thing { pub id: i64, pub item_id: Option<i64>, pub name: String, pub qty: Option<f64>, pub unit: Option<String>, pub category: String, pub got: Option<f64>, pub home: bool }
/// `until`: when they thought they would be back. `empty`: nobody is at home. `asked`: when they last said that they are still away.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stay { pub from: f64, pub until: Option<f64>, pub empty: bool, pub asked: Option<f64>, pub things: Vec<Thing> }
/// A time when nobody was at home.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pause { pub from: f64, pub to: f64 }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Away { pub stay: Option<Stay>, pub pauses: Vec<Pause> }

/// The day by the calendar where the phone is.
pub fn day(t: f64, offset: f64) -> i64 { ((t + offset * 60_000.0) / DAY).floor() as i64 }
/// The same, without the days nobody was at home: between two of these lie the days in which things were used up.
pub fn home_day(t: f64, offset: f64, pauses: &[Pause]) -> i64 { let d = day(t, offset); d - pauses.iter().map(|p| (d.min(day(p.to, offset)) - day(p.from, offset)).max(0)).sum::<i64>() }

impl Stay {
    /// When they are, or were, back: on the day they said once that has passed, else not yet.
    pub fn back(&self, now: f64) -> f64 { self.until.map_or(now, |u| u.min(now)).max(self.from) }
    /// Whether it seems forgotten: the day they gave has come, or a week went by.
    pub fn ask(&self, now: f64, offset: f64) -> bool { match self.until { Some(u) => day(now, offset) >= day(u, offset), None => day(now, offset) - day(self.asked.unwrap_or(self.from).max(self.from), offset) >= 7 } }
}
impl Away {
    /// The days that do not count at home, those of now with them.
    pub fn pauses(&self, now: f64) -> Vec<Pause> { let mut p = self.pauses.clone(); p.extend(self.stay.as_ref().filter(|s| s.empty).map(|s| Pause { from: s.from, to: s.back(now) })); p }
    pub fn start(&mut self, now: f64, days: i64, empty: bool) { self.stay = Some(Stay { from: now, until: (days > 0).then(|| now + days as f64 * DAY), empty, ..Stay::default() }); }
    pub fn end(&mut self, now: f64) -> Option<Stay> { let p = self.pauses(now); let s = self.stay.take()?; self.pauses = p; if self.pauses.len() > 20 { self.pauses.remove(0); } Some(s) }
    /// It was ended by mistake.
    pub fn again(&mut self, s: Stay) { if s.empty { self.pauses.retain(|p| p.from != s.from); } self.stay = Some(s); }
}
