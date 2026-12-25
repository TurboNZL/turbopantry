//! Which pantry item each line of a recipe is. From the web's IngredientLinker.
use crate::amounts::Ingredient;
use crate::items::{clean_item_name, item_key, match_items, title_case, Item, MatchKind};
use serde::Serialize;

/// `alias`: remember the recipe's wording as another name of the item.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Choice { Item { id: i64, #[serde(skip_serializing_if = "std::ops::Not::not")] alias: bool }, New { name: String }, None }

pub fn new_name(i: &Ingredient) -> String { title_case(&clean_item_name(&i.name)) }
/// The best guess: the same words; else a clear relative ("Eggs" for "Coles free range eggs"), remembered as another name; else a new item, because a line that
/// only shares a word is something else.
pub fn guess(i: &Ingredient, items: &[Item]) -> Choice {
    if let Some(id) = i.item_id.filter(|id| items.iter().any(|x| x.id == *id)) { return Choice::Item { id, alias: false }; }
    let m = match_items(&i.name, items);
    if let Some(x) = m.exact { return Choice::Item { id: x.id, alias: false }; }
    match m.candidates.iter().find(|c| c.1 != MatchKind::Related) { Some((x, _)) => Choice::Item { id: x.id, alias: true }, None => Choice::New { name: new_name(i) } }
}
/// Whether the wording would teach the item anything.
pub fn teaches(i: &Ingredient, item: &Item) -> bool { let k = item_key(&i.name); !item.names().any(|n| item_key(n) == k) }
