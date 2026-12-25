//! A recipe against the pantry: is there enough, and what is left after cooking. From stockStatus in packages/shared/src/items.ts and the web's CookSheet.
use crate::amounts::{convert, Ingredient};
use crate::items::Item;
use crate::text::round_to;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State { Enough, Some, None, Unknown, Unlinked }
/// `need`, `have` and `missing` are in the item's own unit. `need` is None when it cannot be worked out.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status { pub state: State, pub need: Option<f64>, pub have: Option<f64>, pub missing: Option<f64>, pub unit: Option<String> }

pub fn status(ing: &Ingredient, factor: f64, item: Option<&Item>) -> Status {
    let Some(it) = item else { return Status { state: State::Unlinked, need: None, have: None, missing: None, unit: None } };
    let say = |state, need, missing| Status { state, need, missing, have: Some(it.qty), unit: it.unit.clone() };
    let some = it.qty > 0.0;
    let Some(q) = ing.quantity else { return say(if some { State::Enough } else { State::None }, None, None) };
    let Some(need) = convert(ing.quantity_max.unwrap_or(q) * factor, ing.unit.as_deref(), it.unit(), it.cup()) else { return say(if some { State::Unknown } else { State::None }, None, None) };
    if it.qty >= need - 1e-9 { return say(State::Enough, Some(need), None); }
    say(if some { State::Some } else { State::None }, Some(need), Some(need - it.qty))
}
/// Adding something there is plenty of is worth a question first.
pub fn plenty(it: &Item) -> bool { it.tracked && it.qty > 2.0 * it.step.max(0.001) }

/// One line of "I cooked this". `left` starts at what there was minus what the recipe uses, and the person corrects it.
#[derive(Clone, Debug, PartialEq)]
pub struct Used { pub item: i64, pub need: f64, pub had: f64, pub left: f64 }
/// Two lines of one item are one line here. The web's sheet lists them apart, each with a "left" that ignores the other, so neither says what will really be left.
pub fn cooking(ings: &[Ingredient], factor: f64, items: &[Item]) -> Vec<Used> {
    let mut out: Vec<Used> = vec![];
    for ing in ings {
        let Some(it) = ing.item_id.and_then(|id| items.iter().find(|i| i.id == id)) else { continue }; let Some(need) = status(ing, factor, Some(it)).need else { continue };
        if let Some(u) = out.iter_mut().find(|u| u.item == it.id) { u.need += need; } else { out.push(Used { item: it.id, need, had: it.qty, left: 0.0 }); }
    }
    for u in &mut out { u.left = round_to((u.had - u.need).max(0.0), 1000.0); }
    out
}
