//! What each page can have, where the phone puts it, and every feature of the app. The names and the features are the same for all platforms; a platform only has its own
//! layout. A test fails when a layout forgets something, when a page describes something without a name, and when a feature is neither on a page nor missing with a reason.
use turbo_screens::{pages, Area::*, Layout, PageName, Screen, Where::{self, *}};

pages! {
    /// The list, the shop's map, and the list of somebody who is away.
    Shop { WhereAreYou, ShowMap, Kitchen, Trouble, Busy, Offers, Away, Still, AwayList, AwayBought, Soon, Map, Trade, Part, WrongPlace, List, Often, Bring, Empty, Trolley }
    Kitchen { TurnMap, Trouble, Busy, Map, Place, NoPlace, Empty }
    Cook { Add, Trouble, Busy, Groups, Recipes, Empty }
    Recipe { More, Trouble, Busy, About, Ingredients, Method, Notes }
    /// At the stove.
    Cooking { All, Ingredients, Steps }
    /// Importing, writing and changing a recipe.
    Write { Wrong, Busy, From, Paste, Warnings, Instead, About, Ingredients, Method, Rest, Links }
    Settings { Look, Timers, Bring, Items, Duplicates, Stores, NewStore, Trouble, Server, Notifications, Devices, Empty }
    /// The server is too old for this app.
    Outdated { Why, How }
}

/// One above the other, as a thumb scrolls.
pub const PHONE: &[Layout] = &[
    Layout { page: "Shop", put: &[(Title, &["WhereAreYou", "ShowMap", "Kitchen"]), (Side, &["Soon"]), (Main, &["Trouble", "Busy", "Offers", "Away", "Still", "AwayList", "Map", "Trade", "Part", "WrongPlace", "List", "Often", "Bring", "Empty", "Trolley", "AwayBought"])], not: &[] },
    Layout { page: "Kitchen", put: &[(Bar, &["TurnMap"]), (Main, &["Trouble", "Busy", "Map", "Place", "NoPlace", "Empty"])], not: &[] },
    Layout { page: "Cook", put: &[(Bar, &["Add"]), (Main, &["Trouble", "Busy", "Groups", "Recipes", "Empty"])], not: &[] },
    Layout { page: "Recipe", put: &[(Bar, &["More"]), (Main, &["Trouble", "Busy", "About", "Ingredients", "Method", "Notes"])], not: &[] },
    Layout { page: "Cooking", put: &[(Bar, &["All"]), (Main, &["Steps", "Ingredients"])], not: &[] },
    Layout { page: "Write", put: &[(Main, &["Wrong", "Busy", "From", "Paste", "Warnings", "Instead", "About", "Ingredients", "Method", "Rest", "Links"])], not: &[] },
    Layout { page: "Settings", put: &[(Main, &["Trouble", "Look", "Timers", "Bring", "Items", "Duplicates", "Stores", "NewStore", "Server", "Notifications", "Devices", "Empty"])], not: &[] },
    Layout { page: "Outdated", put: &[(Main, &["Why", "How"])], not: &[] },
];

/// Everything TurboPantry can do, on any platform. What is missing here is on the web page only.
pub const FEATURES: &[(&str, Where)] = &[
    ("choosing the shop, and going away", On("Shop", "WhereAreYou")), ("adding by typing, with an amount", On("Shop", "Offers")),
    ("the list, in the order of the shop", On("Shop", "List")), ("what was picked up", On("Shop", "Trolley")), ("what is probably needed soon", On("Shop", "Soon")),
    ("a first list from what many buy", On("Shop", "Often")), ("a first list from elsewhere", On("Shop", "Bring")), ("a map of the shop that draws itself", On("Shop", "Map")), ("opening the shop's map", On("Shop", "ShowMap")),
    ("what to get in one part of the shop", On("Shop", "Part")), ("saying that a part is in the wrong place", On("Shop", "WrongPlace")), ("trading the places of two parts", On("Shop", "Trade")),
    ("being away, and coming home", On("Shop", "Away")), ("a list for where you are", On("Shop", "AwayList")), ("what was bought away", On("Shop", "AwayBought")),
    ("what is in the house", On("Shop", "Offers")), ("guesses stand still while nobody is home", On("Shop", "Still")), ("the kitchen in 3D, as it was built", On("Kitchen", "Map")), ("opening the 3D kitchen", On("Shop", "Kitchen")),
    ("turning the 3D kitchen", On("Kitchen", "TurnMap")), ("what is in a cupboard", On("Kitchen", "Place")), ("what has no place yet", On("Kitchen", "NoPlace")),
    ("recipes, those that can be cooked now first", On("Cook", "Recipes")), ("groups of recipes", On("Cook", "Groups")), ("adding a recipe", On("Cook", "Add")),
    ("a recipe", On("Recipe", "About")), ("ingredients, scaled and in metric", On("Recipe", "Ingredients")), ("a method that starts timers", On("Recipe", "Method")), ("notes on a recipe", On("Recipe", "Notes")), ("changing, grouping and deleting a recipe", On("Recipe", "More")),
    ("cooking step by step", On("Cooking", "Steps")), ("ingredients at the stove", On("Cooking", "Ingredients")), ("every ingredient at the stove", On("Cooking", "All")),
    ("importing from a link", On("Write", "From")), ("importing from text", On("Write", "Paste")), ("what an import was not sure of", On("Write", "Warnings")), ("another source for the same recipe", On("Write", "Instead")),
    ("a recipe's title, photo and times", On("Write", "About")), ("writing ingredients", On("Write", "Ingredients")), ("writing the method", On("Write", "Method")), ("notes, tags and source", On("Write", "Rest")), ("linking ingredients to the pantry", On("Write", "Links")),
    ("styles and colours", On("Settings", "Look")), ("the sound of a timer", On("Settings", "Timers")), ("everything about an item", On("Settings", "Items")), ("bringing a list from another app", On("Settings", "Bring")), ("merging duplicates", On("Settings", "Duplicates")), ("shops and their order", On("Settings", "Stores")), ("adding a shop", On("Settings", "NewStore")),
    ("the server and your name", On("Settings", "Server")), ("a notification when the list changes", On("Settings", "Notifications")), ("pairing and removing devices", On("Settings", "Devices")),
    ("what to do about an old server", On("Outdated", "How")), ("why an old server will not do", On("Outdated", "Why")),
    // what a page says about itself
    ("no connection, told on the list", On("Shop", "Trouble")), ("no connection, told in the kitchen", On("Kitchen", "Trouble")), ("no connection, told at the recipes", On("Cook", "Trouble")), ("no connection, told on a recipe", On("Recipe", "Trouble")), ("no connection, told in the settings", On("Settings", "Trouble")), ("what is wrong with a recipe being written", On("Write", "Wrong")),
    ("the list is loading", On("Shop", "Busy")), ("the kitchen is loading", On("Kitchen", "Busy")), ("the recipes are loading", On("Cook", "Busy")), ("a recipe is loading", On("Recipe", "Busy")), ("an import is being read", On("Write", "Busy")),
    ("nothing on the list", On("Shop", "Empty")), ("no kitchen built yet", On("Kitchen", "Empty")), ("no recipes", On("Cook", "Empty")), ("nothing to show in the settings", On("Settings", "Empty")),
    // only on the web page
    ("building the kitchen and the shop in 3D", Missing("needs a wide screen and a mouse; the phone shows what was built")),
    ("turning the 3D kitchen freely", Missing("not built yet: the phone turns it by quarters")),
    ("easy mode", Missing("the owner has not decided whether it stays")),
    ("picture in picture for timers and a recipe", Missing("not built yet")),
    ("the app updates itself", Missing("not built yet: try-outs are installed by hand")),
    ("updating the server", Missing("not built yet: the app says where to do it in the browser")),
    ("signing in to Instagram", Missing("not built yet: done once, in the browser, for the whole server")),
    ("the guides", Missing("not built yet")),
    ("a wallpaper", Missing("not built yet")),
    ("updates of the themes", Missing("the looks come with the app here")),
    ("sending feedback", Missing("not built yet")),
];

/// The layout of the platform this runs on. Only the phone has one so far.
pub(crate) fn arrange(page: &str, s: &mut Screen) { if let Some(l) = PHONE.iter().find(|l| l.page == page) { l.arrange(s) } }

macro_rules! each { ($($p:ident),*) => {
    /// Every page with its names.
    pub const ALL: &[(&str, &[&str])] = &[$(($p::PAGE, $p::NAMES)),*];
    /// What a set of layouts forgets, places twice or invents; also a page it has no layout for.
    pub fn faults(all: &[Layout]) -> Vec<String> { let mut out = vec![]; $(match all.iter().find(|l| l.page == $p::PAGE) { Some(l) => out.extend(l.faults::<$p>()), None => out.push(format!("there is no layout for {}", $p::PAGE)) })* out }
    /// What a screen of this page describes without a name.
    pub fn unnamed(page: &str, s: &Screen) -> Vec<String> { match page { $(p if p == $p::PAGE => turbo_screens::unnamed::<$p>(s),)* _ => vec![format!("there is no page {page}")] } }
    /// Names that are on none of the screens seen: page and name.
    pub fn unseen(seen: &std::collections::BTreeSet<(&str, &str)>) -> Vec<String> { let mut out = vec![]; $(out.extend(turbo_screens::unseen::<$p>(&seen.iter().filter(|x| x.0 == $p::PAGE).map(|x| x.1).collect()));)* out }
} }
each!(Shop, Kitchen, Cook, Recipe, Cooking, Write, Settings, Outdated);
