//! What the server sends, and what is kept on the device. Fields as in packages/shared; what an older or newer server leaves out has a default.
use crate::amounts::{Ingredient, UnitMode};
use serde::{Deserialize, Serialize};

macro_rules! shapes { ($($(#[$m:meta])* $n:ident { $($f:ident: $t:ty),* $(,)? })*) => { $($(#[$m])* #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] #[serde(rename_all = "camelCase", default)] pub struct $n { $(pub $f: $t),* })* } }
shapes! {
    /// A line of the shopping list. Every line is a pantry item.
    Entry { id: i64, item_id: Option<i64>, name: String, qty: Option<f64>, unit: Option<String>, note: String, category: String, step: f64, recipe_id: Option<i64> }
    Summary { id: i64, title: String, image_url: Option<String>, total_minutes: Option<f64>, servings: Option<f64>, tags: Vec<String>, group_ids: Vec<i64>, item_ids: Vec<i64> }
    Recipe { id: i64, title: String, description: String, image_url: Option<String>, source_url: Option<String>, source_name: Option<String>, servings: Option<f64>, prep_minutes: Option<f64>, cook_minutes: Option<f64>, total_minutes: Option<f64>, ingredients: Vec<Ingredient>, steps: Vec<String>, tags: Vec<String>, notes: String, group_ids: Vec<i64> }
    Group { id: i64, name: String, count: i64 }
    /// A shop, and the order its groups are walked in.
    Shop { id: i64, name: String, order: Vec<String>, order_at: Option<String> }
    /// A finished shop as the server keeps it: each tick is the shop group and when.
    Trip { store_id: Option<i64>, at: String, ticks: Vec<(String, f64)> }
    /// What the server knows of an item's comings and goings.
    Said { state: crate::kitchen::State, why: String, at: String }
    Fact { item_id: i64, bought: Vec<String>, said: Option<Said>, used: Option<Said> }
    Facts { items: Vec<Fact>, trips: Vec<Trip> }
    /// Something ticked off in the shop being walked.
    Got { entry_id: i64, group: String, at: f64 }
    /// A shop: the one being walked, or one that is finished and not at the server yet. `lines`: what the list had, to put back.
    Walk { id: String, store_id: Option<i64>, at: f64, ticks: Vec<Got>, lines: Vec<Entry> }
    Device { id: i64, label: String, last_used: Option<String> }
    Pair { a: crate::items::Item, b: crate::items::Item, reason: String }
    Alternative { url: String, label: String }
    Import { recipe: Recipe, warnings: Vec<String>, alternative: Option<Alternative> }
}
/// The person's choices on this device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings { pub unit_mode: UnitMode, pub show_quantities: bool, pub step_quantities: bool, pub timer_sound: bool, pub notify: bool, pub store: Option<i64> }
impl Default for Settings { fn default() -> Self { Settings { unit_mode: UnitMode::Original, show_quantities: true, step_quantities: true, timer_sound: true, notify: false, store: None } } }
