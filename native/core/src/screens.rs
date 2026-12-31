//! What is on each screen, in which order and in which words. Reads the state in app.rs and changes nothing.
use crate::amounts::{display_amount, format_quantity, format_stock, ingredients_to_block, pretty_stock, unit_label, unscalable_lines, UnitMode};
use crate::app::{OLD, UPDATE, Core, Draft, ItemForm, Place, Sheet, Timer, Topic};
use crate::away::{Stay, Thing};
use crate::items::{item_key, match_items, parse_quick_add, search_items, sort_names, title_case, CountMode, Item, MatchKind, GROUP_SECTIONS, PLACES};
use crate::links::{self, Choice as Link};
use crate::map;
use crate::method::{find_times, highlight_step};
use crate::model::{Entry, Recipe as Dish, Summary};
use crate::pages::{self, Cook, Cooking, Kitchen, Outdated, Recipe, Settings, Shop, Write};
use crate::kitchen::{words, State, Status};
use crate::text::{civil, millis};
use crate::walk;
use crate::words::{clock, minutes, spoken};
use serde_json::{json, Value};
use turbo_screens::*;

const TABS: &[(&str, &str, Icon)] = &[("shop", "Shop", Icon::ShoppingCart), ("cook", "Cook", Icon::ChefHat), ("settings", "Settings", Icon::Settings)];
/// What a first list usually starts with.
const OFTEN: &[&str] = &["Milk", "Bread", "Eggs", "Bananas", "Butter", "Cheese", "Coffee", "Pasta", "Toilet Paper"];
const PAGES: &[(&str, &str)] = &[("look", "Appearance"), ("items", "Items"), ("duplicates", "Duplicates"), ("stores", "Stores"), ("server", "Server")];
/// "5 things", "1 thing"
fn count(n: usize, one: &str) -> String { format!("{n} {one}{}", if n == 1 { "" } else { "s" }) }
/// An amount that changes by `step`: `name` gets `[what, ±step]`, or `[what]` and the text that was typed.
fn amount(q: f64, unit: Option<&str>, step: f64, of: &str, name: &str, what: impl Into<Value>, least: f64) -> Amount {
    let w = what.into(); let text = format_quantity(q); let to = |by: f64| act(name).of(json!([w, by]));
    Amount { text: if text.is_empty() { "0".into() } else { text }, unit: unit_label(unit, Some(q)), of: of.into(), less: (q > least).then(|| to(-step)), more: Some(to(step)), set: Some(act(name).of(json!([w]))) }
}
/// A line of a menu with a picture, and one of a few to choose from.
fn pic(icon: Icon, label: impl Into<String>, a: Act) -> MenuItem { item(label, a).icon(icon) }
fn choice(label: impl Into<String>, on: bool, a: Act) -> MenuItem { item(label, a).lit(on) }
fn photo(url: String) -> Picture { Picture { url, icon: Some(Icon::BookOpen), ..Picture::default() } }
fn number(label: &str, note: &str, amount: Amount) -> Part { Part::Number { label: label.into(), note: note.into(), amount } }
fn blank(icon: Icon, text: &str) -> Part { Part::Blank { icon, text: text.into() } }
/// A section, by the name the layouts know it by (pages.rs).
fn section(name: impl PageName, id: impl Into<String>, title: impl Into<String>, set: Set, parts: Vec<Part>) -> Section { turbo_screens::section(id, title, set, parts).named(name) }
fn bare(name: impl PageName, id: &str, parts: Vec<Part>) -> Section { section(name, id, "", Set::Bare, parts) }
fn card(name: impl PageName, id: &str, title: &str, parts: Vec<Part>) -> Section { section(name, id, title, Set::Card, parts) }
fn mark(s: State) -> Mark { match s { State::Have => Mark::Good, State::Low => Mark::Warn, State::Out => Mark::Bad, _ => Mark::None } }
fn held(i: &Item) -> String { if i.out() { "out".into() } else { format_stock(i.qty, i.unit()) } }
/// Which ingredients a step is about: those whose name stands in it, whole ("brown sugar" is not also "sugar").
fn used(r: &Dish, step: &str) -> Vec<usize> {
    let names: Vec<&str> = r.ingredients.iter().map(|i| i.name.as_str()).collect(); let said: Vec<String> = highlight_step(step, &names, false, 1.0).into_iter().filter(|s| s.bold).map(|s| s.text).collect();
    r.ingredients.iter().enumerate().filter(|(_, i)| said.iter().any(|w| matches!(highlight_step(w, &[i.name.as_str()], false, 1.0).as_slice(), [s] if s.bold))).map(|x| x.0).collect()
}
/// "probably · bought 3 days ago"
fn because(s: &Status) -> String { match (s.guess && !matches!(s.state, State::Unsure), s.why.is_empty()) { (true, true) => "probably".into(), (true, false) => format!("probably · {}", s.why), _ => s.why.clone() } }

impl Core {
    /// Everything there is to see.
    pub fn window(&self) -> Window { self.page().1 }
    /// The same, with the name of its page (pages.rs); the first screen has none, the kit draws it.
    pub fn page(&self) -> (&'static str, Window) {
        let open = self.stay().map_or_else(|| self.list.iter().filter(|e| !self.in_trolley(e.id)).count(), |s| s.things.iter().filter(|t| t.got.is_none()).count()); let place = self.stack.last(); let tab = self.tab(); let out = self.server.is_none() || self.joining.is_some() || self.shut.is_some() || self.entering;
        let (page, key, mut screen): (&'static str, String, Screen) = match place {
            _ if out => ("", "connect".into(), self.connecting()),
            Some(Place::Recipe(id)) => (Recipe::PAGE, format!("recipe {id}"), self.recipe_page(*id)),
            Some(Place::Cook(id)) => (Cooking::PAGE, format!("cook {id}"), self.cooking(*id)),
            Some(Place::Kitchen) => (Kitchen::PAGE, "kitchen".into(), self.kitchen()),
            Some(Place::Import) => (Write::PAGE, format!("import {}", self.drafts * u64::from(self.draft.is_some())), self.form_page("Import a recipe")),
            Some(Place::Edit(r)) => (Write::PAGE, format!("edit {}", self.drafts), self.form_page(if r.is_some() { "Edit recipe" } else { "New recipe" })),
            None if tab == "settings" => (Settings::PAGE, "settings".into(), self.settings_page()),
            _ if self.old => (Outdated::PAGE, "old".into(), self.outdated()),
            None => { let (page, s) = match tab { "cook" => (Cook::PAGE, self.recipes_page()), _ => (Shop::PAGE, self.shopping()) }; (page, tab.into(), s) }
        };
        pages::arrange(page, &mut screen);
        if place.is_some() && !out { screen.back = Some(act("back")); }
        screen.sheet = self.sheet.as_ref().and_then(|s| self.sheet_of(s));
        (page, Window {
            key, depth: self.stack.len(), tab: if out { String::new() } else { tab.into() },
            tabs: if !out { TABS.iter().map(|(id, l, i)| Tab { id: (*id).into(), label: (*l).into(), icon: *i, count: if *id == "shop" && open > 0 { open.to_string() } else { String::new() } }).collect() } else { vec![] },
            screen, running: self.timers.iter().map(|t| self.timer(t)).collect(), again: self.wait(),
        })
    }
    fn find_box(&self, hint: &str) -> Option<Find> { let f = self.find.get(&self.find_key()); Some(Find { hint: hint.into(), clear: "Clear".into(), text: f.map(|f| f.0.clone()).unwrap_or_default(), turn: f.map_or(0, |f| f.1), live: act("find"), enter: act("enter") }) }
    /// Why a page may be out of date or empty.
    fn state(&self, t: Topic, trouble: impl PageName, busy: impl PageName) -> Vec<Section> {
        let known = self.known.contains(&t);
        match &self.trouble { Some(w) => vec![bare(trouble, "trouble", vec![text(Tone::Warn, if known { format!("{w} This is what was here last.") } else { w.clone() })])], None if !known => vec![bare(busy, "busy", vec![Part::Busy { text: "Loading…".into() }])], None => vec![] }
    }
    fn timer(&self, t: &Timer) -> Line {
        let left = t.ends.map_or(t.left, |e| ((e - self.now) / 1000.0).max(0.0));
        Line { id: format!("timer {}", t.id), icon: Some(Icon::Timer), title: t.label.clone(), value: if t.rang { "Done".into() } else { clock(left) }, mark: if t.rang { Mark::Good } else { Mark::Accent }, keys: [
            (!t.rang).then(|| if t.ends.is_some() { key(Icon::Pause, "Pause the timer", act("pause").of(t.id)) } else { key(Icon::Play, "Go on", act("pause").of(t.id)) }), Some(key(Icon::Plus, "One minute more", act("longer").of(t.id))), Some(key(Icon::X, "Stop the timer", act("stop").of(t.id)))].into_iter().flatten().collect(), ..Line::default() }
    }

    // ---------- shop ----------
    fn shopping(&self) -> Screen {
        let typed = self.typed(); let mut s = Screen { title: "Shop".into(), find: self.find_box("Milk, 750 g chicken…"), ..Screen::default() };
        if !typed.is_empty() { s.sections = vec![section(Shop::Offers, "offers", "", Set::Lines, self.offers())]; return s; }
        if let Some(stay) = self.stay() { self.away_page(&mut s, stay); return s; }
        s.sections = self.state(Topic::List, Shop::Trouble, Shop::Busy); let known = self.known.contains(&Topic::List) && self.known.contains(&Topic::Items);
        let mut shops = vec![choice("Usual order", self.shop().is_none(), act("store"))]; shops.extend(self.shops.iter().map(|x| choice(&x.name, self.settings.store == Some(x.id), act("store").of(x.id)))); shops.push(pic(Icon::Plus, "Another shop", act("newShopSheet")).apart()); shops.push(pic(Icon::MapPin, "Away from home", act("leaving")));
        if !self.list.is_empty() || !self.shops.is_empty() || !self.known_of.is_empty() { s.by_title = vec![menu_key(Icon::Store, "Where are you?", shops).word(self.shop().map_or("Any shop", |x| &x.name)).named(Shop::WhereAreYou)]; if !self.list.is_empty() { s.by_title.push(key(Icon::Map, "Map of the shop", act("shopMap")).lit(self.shop_map).named(Shop::ShowMap)); } }
        if self.layout.blocks.iter().any(|b| b.place().is_some()) { s.by_title.push(key(Icon::Refrigerator, "My kitchen", act("kitchen")).named(Shop::Kitchen)); }
        let (got, open): (Vec<&Entry>, Vec<&Entry>) = self.list.iter().partition(|e| self.in_trolley(e.id)); let soon = self.to_offer();
        if got.is_empty() && !soon.is_empty() { s.sections.push(section(Shop::Soon, "soon", "Probably need soon", Set::Bare, vec![Part::Buttons { buttons: soon.iter().map(|i| button(i.title(), act("add").of(i.id)).icon(Icon::Plus)).collect() }])); }
        if self.shop_map && !self.list.is_empty() { let foot = std::mem::take(&mut s.sections); s.sections = foot.into_iter().filter(|x| x.id == "trouble").collect(); self.shop_plan(&mut s, &open); if !got.is_empty() { s.foot = self::foot([done(got.len(), self.list.len())]); } return s; }
        // in the order of the shop; what stands in the same part of it is one card, and a part that is reached twice comes twice
        s.sections.extend(self.walked(open).into_iter().enumerate().map(|(n, (a, p))| section(Shop::List, format!("{a} {n}"), a, Set::Lines, p.into_iter().map(|e| self.entry(e).into()).collect())));
        // until something was bought for the first time: what most lists start with, and other ways to fill one
        let new = known && self.known_of.iter().all(|k| k.bought.is_empty() && k.said.is_none()) && self.unsent.is_empty() && got.is_empty();
        if new { let left: Vec<Button> = OFTEN.iter().filter(|n| !self.list.iter().any(|e| item_key(&e.name) == item_key(n))).map(|n| button(*n, act("often").of(*n)).icon(Icon::Plus)).collect(); if !left.is_empty() { s.sections.push(section(Shop::Often, "often", "Often on a list", Set::Bare, vec![Part::Buttons { buttons: left }])); }
            s.sections.push(section(Shop::Bring, "bring", "Or bring something along", Set::Lines, vec![Line { id: "paste".into(), icon: Some(Icon::ClipboardList), title: "Paste a list".into(), act: Some(act("paste")), ..Line::default() }.into(), Line { id: "file".into(), icon: Some(Icon::ClipboardList), title: "Bring a list from a PDF".into(), act: Some(act("bringFile")), ..Line::default() }.into(), Line { id: "import".into(), icon: Some(Icon::Link2), title: "Import a recipe".into(), act: Some(act("import")), ..Line::default() }.into()])); }
        if self.list.is_empty() && known && !new { s.sections.push(bare(Shop::Empty, "none", vec![blank(Icon::ShoppingCart, "Nothing to buy.")])); }
        if !got.is_empty() { s.sections.push(section(Shop::Trolley, "trolley", "In the trolley", Set::Lines, got.iter().map(|e| self.entry(e).into()).collect())); s.foot = foot([done(got.len(), self.list.len())]); }
        s
    }
    /// What is to get, by the parts of the shop in the order they are walked.
    pub(crate) fn walked<'a>(&self, mut left: Vec<&'a Entry>) -> Vec<(&'static str, Vec<&'a Entry>)> {
        let mut parts: Vec<(&str, Vec<&Entry>)> = vec![];
        for g in self.plan().order { let (mine, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|e| e.category == g); left = rest; if mine.is_empty() { continue; } let a = walk::area(&g); match parts.last_mut() { Some(p) if p.0 == a => p.1.extend(mine), _ => parts.push((a, mine)) } }
        if !left.is_empty() { parts.push(("Other", left)); }
        parts
    }
    /// Away from home: a list of its own. That it is on stands at the top, with one tap to end it.
    fn away_page(&self, s: &mut Screen, stay: &Stay) {
        let ask = stay.ask(self.now, self.offset); let home = button("I'm home", act("imHome"));
        s.sections.push(card(Shop::Away, "away", if ask { "Are you home again?" } else { "Away from home" }, if ask { vec![quiet("Until you say so, this list stays apart from the one at home."), Part::Buttons { buttons: vec![home.strong(), button("Still away", act("stillAway"))] }] }
            else { vec![quiet(match stay.until { Some(u) => format!("Until {}. This list is only on this phone, and home does not notice it.", self.date(u)), None => "This list is only on this phone, and home does not notice it.".into() }), home.icon(Icon::House).part()] }));
        let line = |t: &Thing| -> Part { let title = title_case(&t.name); Line { id: format!("away {}", t.id), value: t.qty.map(|q| format_stock(q, t.unit.as_deref())).unwrap_or_default(), ticked: Some(t.got.is_some()), dim: t.got.is_some(), act: Some(act("awayGot").of(t.id)), keys: vec![key(Icon::X, format!("Take off {title}"), act("awayOff").of(t.id))], menu: vec![pic(Icon::Trash2, "Take off the list", act("awayOff").of(t.id)).bad()], title, ..Line::default() }.into() };
        let (got, open): (Vec<&Thing>, Vec<&Thing>) = stay.things.iter().partition(|t| t.got.is_some());
        if stay.empty { s.sections.push(bare(Shop::Still, "still", vec![quiet("Nobody is home, so nothing at home is being used up: it stands still until you are back.")])); }
        for a in walk::areas(&walk::plan(&[], &[]).order) { let mine: Vec<Part> = open.iter().filter(|t| walk::area(&t.category) == a).map(|t| line(t)).collect(); if !mine.is_empty() { s.sections.push(section(Shop::AwayList, format!("away {a}"), a, Set::Lines, mine)); } }
        if stay.things.is_empty() { s.sections.push(bare(Shop::Empty, "none", vec![blank(Icon::ShoppingCart, "Type what you need where you are.")])); }
        if !got.is_empty() { s.sections.push(section(Shop::AwayBought, "away got", "Bought here", Set::Lines, got.into_iter().map(line).collect())); }
    }
    /// The shop, drawn from its order: nobody has to build it. What is still to get stands higher.
    fn shop_plan(&self, s: &mut Screen, open: &[&Entry]) {
        let to_get = |a: &str| open.iter().filter(|e| walk::area(&e.category) == a).count(); let parts: Vec<&str> = walk::areas(&self.plan().order).into_iter().filter(|a| *a != "Other" || to_get(a) > 0).collect();
        let at = self.spot.as_deref().filter(|a| parts.contains(a)).or(parts.iter().copied().find(|a| to_get(a) > 0)).unwrap_or(parts[0]).to_string(); let spots = map::aisles(parts.len());
        let path = spots.iter().map(|p| (if p.x == 0.0 { p.w + 0.35 } else { p.x - 0.35 }, p.y + p.d / 2.0)).collect(); // up the middle, from shelf to shelf
         const COLOURS: &[&str] = &["#5f9a55", "#b0605a", "#6d8fc0", "#b98a4c", "#9a7a55", "#b0709a", "#5aa3b8", "#7d6bb8", "#6f8f8a", "#8a8a96"];
        let boxes = map::back_to_front(&spots).into_iter().map(|i| { let (p, a, n) = (&spots[i], parts[i], to_get(parts[i])); let c = COLOURS[GROUP_SECTIONS.iter().position(|s| s.0 == a).unwrap_or(0) % COLOURS.len()]; Solid { x: p.x, y: p.y, z: 0.0, w: p.w, d: p.d, h: if n > 0 { 1.5 } else { 0.5 }, colour: c.into(), tag: (i + 1).to_string(), label: a.into(), note: if n > 0 { format!("{n} to get") } else { String::new() }, on: a == at, faint: false, act: Some(act("part").of(a)) } }).collect();
        s.sections.push(bare(Shop::Map, "map", vec![Part::Map { boxes, path, label: "The shop, in the order you walk it".into(), front: true }]));
        if self.trading { s.sections.push(bare(Shop::Trade, "trade", vec![quiet(format!("Tap what {at} trades places with.")), button("Leave it", act("noTrade")).part()])); return; }
        let mine: Vec<Part> = open.iter().filter(|e| walk::area(&e.category) == at).map(|e| self.entry(e).into()).collect();
        s.sections.push(if mine.is_empty() { section(Shop::Part, "part", at.as_str(), Set::Bare, vec![quiet("Nothing to get here.")]) } else { section(Shop::Part, "part", at.as_str(), Set::Lines, mine) }); s.sections.push(bare(Shop::WrongPlace, "wrong place", vec![button("Wrong place?", act("trade")).icon(Icon::ArrowUpDown).part()]));
    }
    fn entry(&self, e: &Entry) -> Line {
        let title = title_case(&e.name); let on = self.in_trolley(e.id); let from = e.recipe_id.and_then(|r| self.recipes.iter().find(|x| x.id == r)).map(|r| r.title.clone());
        Line { id: format!("entry {}", e.id), value: Core::much(e), ticked: Some(on), dim: on, note: [from, (!e.note.is_empty()).then(|| e.note.clone())].into_iter().flatten().collect::<Vec<_>>().join(" · "), act: Some(act("got").of(e.id)), keys: vec![key(Icon::Ellipsis, format!("More for {title}"), act("line").of(e.id))], menu: vec![pic(Icon::Trash2, "Take off the list", act("removeLine").of(e.id)).bad()], title, ..Line::default() }
    }
    /// What the words typed could mean, best first.
    fn offers(&self) -> Vec<Part> {
        let p = parse_quick_add(self.typed());
        let mut out: Vec<Part> = self.suggestions().into_iter().map(|i| { let st = self.status(i); let unit = p.unit.as_deref().or(if i.counted || i.mode != CountMode::Amount { i.unit() } else { None });
            Line { id: format!("item {}", i.id), title: i.title(), note: if st.state == State::Never || self.stay().is_some() { String::new() } else if i.counted && !i.out() { format!("{} · {}", words(&st), held(i)) } else { words(&st).into() }, mark: if self.stay().is_some() { Mark::None } else { mark(st.state) }, guess: st.guess, value: if self.stay().map_or(self.listed(i.id), |s| s.things.iter().any(|t| t.item_id == Some(i.id) && t.got.is_none())) { "on the list".into() } else { p.qty.map(|q| format_stock(q, unit)).unwrap_or_default() }, act: Some(act("add").of(i.id)), keys: if self.stay().is_some() { vec![] } else { vec![key(Icon::Ellipsis, format!("More for {}", i.title()), act("thing").of(i.id))] }, menu: if self.stay().is_some() { vec![] } else { vec![pic(Icon::Refrigerator, "Do I have it?", act("thing").of(i.id))] }, ..Line::default() }.into() }).collect();
        if self.exact().is_none() && !p.words.is_empty() { out.push(Line { id: "new".into(), icon: Some(Icon::Plus), title: title_case(&p.words), value: p.qty.map(|q| format_stock(q, p.unit.as_deref())).unwrap_or_default(), act: Some(act("new")), ..Line::default() }.into()); }
        out
    }

    // ---------- the kitchen ----------
    /// The kitchen that was built, opened from the list. What is in the house is otherwise found by typing there.
    fn kitchen(&self) -> Screen {
        let mut s = Screen { title: "My kitchen".into(), sections: self.state(Topic::Kitchen, Kitchen::Trouble, Kitchen::Busy), ..Screen::default() };
        if self.layout.blocks.iter().any(|b| b.place().is_some()) {
            s.by_title = vec![key(Icon::RotateCw, "Turn it", act("turnKitchen")).named(Kitchen::TurnMap)];
            let all: Vec<(&Item, Status)> = self.items.iter().map(|i| (i, self.status(i))).collect(); self.kitchen_plan(&mut s, &all);
        } else { s.sections.push(bare(Kitchen::Empty, "none", vec![blank(Icon::Refrigerator, "No kitchen has been built yet. It is built in the browser.")])); }
        s
    }
    fn thing(&self, i: &Item, st: &Status) -> Part { self.line_of(i, st).into() }
    fn line_of(&self, i: &Item, st: &Status) -> Line { Line { id: format!("item {}", i.id), title: i.title(), note: if i.counted { String::new() } else { because(st) }, mark: mark(st.state), guess: st.guess, icon: i.essential.then_some(Icon::Pin), value: if self.listed(i.id) { "on the list".into() } else { self.held(i) }, act: Some(act("thing").of(i.id)), ..Line::default() } }
    /// The kitchen as it was built. A place knows what is kept in it by its name.
    fn kitchen_plan(&self, s: &mut Screen, all: &[(&Item, Status)]) {
        let same = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase(); let known = |x: &&(&Item, Status)| x.1.state != State::Never;
        let inside = |p: &str| -> Vec<&(&Item, Status)> { let mut v: Vec<&(&Item, Status)> = all.iter().filter(known).filter(|x| x.0.place.as_deref().is_some_and(|q| same(p, q))).collect(); v.sort_by(|a, b| (a.1.state == State::Have).cmp(&(b.1.state == State::Have)).then_with(|| sort_names(&a.0.name, &b.0.name))); v };
        let blocks = &self.layout.blocks; let places: Vec<&str> = blocks.iter().filter_map(|b| b.place()).collect(); let at = self.spot.as_deref().filter(|a| places.contains(a)).or(places.iter().copied().find(|p| !inside(p).is_empty())).or(places.first().copied()).unwrap_or("").to_string();
        let solids: Vec<map::Solid> = blocks.iter().map(|b| map::solid(b, self.turn, 24.0)).collect(); let mut told: Vec<String> = vec![];
        let boxes = map::back_to_front(&solids).into_iter().map(|i| { let (b, p) = (&blocks[i], &solids[i]); let name = b.place().filter(|n| { let new = !told.iter().any(|t| same(t, n)); if new { told.push((*n).into()); } new }); let mine = name.map(&inside).unwrap_or_default(); let low = mine.iter().filter(|x| x.1.state != State::Have).count();
            Solid { x: p.x, y: p.y, z: p.z, w: p.w, d: p.d, h: p.h, colour: b.color.clone(), tag: String::new(), label: name.unwrap_or("").into(), note: if low > 0 { format!("{low} low or out") } else if mine.is_empty() { String::new() } else { mine.len().to_string() }, on: b.place().is_some_and(|n| same(n, &at)), faint: b.wall(), act: b.place().map(|n| act("place").of(n)) } }).collect();
        s.sections.push(bare(Kitchen::Map, "map", vec![Part::Map { boxes, path: vec![], label: "Your kitchen".into(), front: false }]));
        let mine: Vec<Part> = inside(&at).into_iter().map(|(i, st)| self.thing(i, st)).collect(); s.sections.push(if mine.is_empty() { section(Kitchen::Place, "place", at.as_str(), Set::Bare, vec![quiet("Nothing is kept here yet. Open something in the kitchen and choose where it is kept.")]) } else { section(Kitchen::Place, "place", at.as_str(), Set::Lines, mine) });
        let mut loose: Vec<&(&Item, Status)> = all.iter().filter(known).filter(|x| !x.0.place.as_deref().is_some_and(|q| places.iter().any(|p| same(p, q)))).collect(); loose.sort_by(|a, b| sort_names(&a.0.name, &b.0.name));
        if !loose.is_empty() { s.sections.push(section(Kitchen::NoPlace, "loose", "Not in a place yet", Set::Lines, loose.into_iter().map(|(i, st)| self.thing(i, st)).collect())); }
    }
    fn outdated(&self) -> Screen { Screen { title: "Update first".into(), tools: vec![], sections: vec![bare(Outdated::Why, "why", vec![text(Tone::Plain, OLD)]), how_to_update()], ..Screen::default() } }

    // ---------- recipes ----------
    fn recipes_page(&self) -> Screen {
        let typed = self.typed().to_lowercase(); let words: Vec<&str> = typed.split_whitespace().collect();
        let mut s = Screen { title: "Cook".into(), find: self.find_box("Search, or an ingredient"), tools: vec![menu_key(Icon::Plus, "Add a recipe", vec![pic(Icon::Link2, "Import from a link or text", act("import")), pic(Icon::Pencil, "Write one", act("write"))]).named(Cook::Add)], sections: self.state(Topic::Recipes, Cook::Trouble, Cook::Busy), ..Screen::default() };
        if !self.groups.is_empty() { s.sections.push(bare(Cook::Groups, "groups", vec![Part::Choices { options: self.groups.iter().map(|g| Choice { id: g.id.to_string(), label: format!("{} {}", g.name, g.count), group: String::new() }).collect(), on: self.group.iter().map(i64::to_string).collect(), many: false, beside: None, act: act("group"), set: Spread::Chips }])); }
        // what the phone knows is shown at once: titles and tags of all, ingredients of those opened here; the server knows the rest
        let hit = |r: &Summary| (!typed.is_empty() && self.found.0 == self.typed() && self.found.1.contains(&r.id)) || self.about(r, &words);
        let mut some: Vec<&Summary> = self.recipes.iter().filter(|r| self.group.is_none_or(|g| r.group_ids.contains(&g)) && hit(r)).collect(); some.sort_by_key(|r| self.missing(r)); let some: Vec<Part> = some.into_iter().map(|r| self.tile(r)).collect(); // what can be cooked now comes first
        if !some.is_empty() { s.sections.push(section(Cook::Recipes, "recipes", "", Set::Grid, some)); }
        else if self.known.contains(&Topic::Recipes) { s.sections.push(bare(Cook::Empty, "none", vec![blank(Icon::BookOpen, if self.recipes.is_empty() { "No recipes yet. Import one from a website, or write it yourself." } else { "Nothing matches that." })])); }
        s
    }
    fn picture(&self, u: &Option<String>) -> String { match u.as_deref() { Some(u) if u.starts_with("/images/") => format!("{}{u}", self.server.as_ref().map_or("", |s| &s.url)), u => u.unwrap_or("").into() } }
    /// Whether every word is in its title, its tags, or what the phone knows of the rest.
    pub(crate) fn about(&self, r: &Summary, words: &[&str]) -> bool { words.iter().all(|w| r.title.to_lowercase().contains(w) || r.tags.iter().any(|t| t.contains(w)) || self.recipe(r.id).is_some_and(|o| o.description.to_lowercase().contains(w) || o.ingredients.iter().any(|i| i.name.to_lowercase().contains(w)))) }
    /// How many of its ingredients are probably not in the house.
    pub(crate) fn missing(&self, r: &Summary) -> usize { r.item_ids.iter().filter(|i| self.item(**i).is_none_or(|x| matches!(self.status(x).state, State::Out | State::Never))).count() }
    fn tile(&self, r: &Summary) -> Part {
        let note: Vec<String> = [r.total_minutes.filter(|m| *m > 0.0).map(minutes), Some(match self.missing(r) { _ if self.stay().is_some() => String::new(), 0 if r.item_ids.is_empty() => String::new(), 0 => "probably have it all".into(), n => format!("need {n}") }).filter(|t| !t.is_empty())].into_iter().flatten().collect();
        Tile { id: format!("recipe {}", r.id), title: r.title.clone(), note: note.join(" · "), picture: photo(self.picture(&r.image_url)), badge: String::new(), mark: Mark::default(), share: None, by: None, act: Some(act("recipe").of(r.id)), menu: vec![pic(Icon::FolderPlus, "Groups", act("groups").of(r.id)), pic(Icon::Trash2, "Delete", delete_recipe(r.id, &r.title)).bad()] }.into()
    }
    /// "4 servings", or "1½× batch" for a recipe that does not say how many it serves.
    fn servings_of(&self, r: &Dish) -> Amount {
        let known = r.servings.is_some_and(|s| s > 0.0); let n = r.servings.filter(|s| *s > 0.0).unwrap_or(1.0) * self.factor(r); let step = if known { 1.0 } else { 0.5 };
        Amount { unit: if !known { "× batch".into() } else if n == 1.0 { "serving".into() } else { "servings".into() }, ..amount(n, None, step, "servings", "servings", r.id, step) }
    }
    /// All of them, or only those of `only`.
    fn ingredients(&self, r: &Dish, only: Option<&[usize]>) -> Vec<Part> {
        let (f, mut out, mut head) = (self.factor(r), vec![], &None);
        for (n, i) in r.ingredients.iter().enumerate() {
            if only.is_some_and(|o| !o.contains(&n)) { continue; }
            if only.is_none() && i.section != *head { head = &i.section; if let Some(h) = head { out.push(text(Tone::Title, h)); } }
            let it = i.item_id.and_then(|id| self.item(id)); let on = self.ticked.contains(&(r.id, n)); let plain = i.quantity.is_none();
            out.push(Line { id: format!("line {n}"), lead: if self.settings.show_quantities { display_amount(i, f, self.settings.unit_mode, it.and_then(|x| x.grams_per_cup)).0 } else { String::new() }, title: if plain { i.raw.clone() } else { i.name.clone() }, note: if plain { String::new() } else { i.note.clone().unwrap_or_default() }, value: if self.stay().is_some() { "" } else { it.map(|x| self.status(x)).map_or("need", |s| words(&s)) }.into(), ticked: Some(on), dim: on, long: true, act: Some(act("tick").of(json!([r.id, n]))), ..Line::default() }.into());
        }
        out
    }
    /// A step: its ingredients stand out, and each time in it starts a timer.
    fn spans(&self, r: &Dish, step: &str) -> Vec<Span> {
        let names: Vec<&str> = r.ingredients.iter().map(|i| i.name.as_str()).collect(); let mut out = vec![];
        for s in highlight_step(step, &names, !self.settings.show_quantities || !self.settings.step_quantities, self.factor(r)) {
            if s.bold { out.push(Span { text: s.text, bold: true, act: None }); continue; }
            let mut at = 0; let plain = |a: usize, b: usize, out: &mut Vec<Span>| if a < b { out.push(Span { text: s.text[a..b].into(), ..Span::default() }) };
            for t in find_times(&s.text) { plain(at, t.start, &mut out); out.push(Span { text: s.text[t.start..t.end].into(), bold: false, act: Some(act("timer").of(json!({ "label": r.title, "seconds": t.seconds, "says": format!("Start a {} timer", spoken(t.seconds)) }))) }); at = t.end; }
            plain(at, s.text.len(), &mut out);
        }
        out
    }
    fn recipe_page(&self, id: i64) -> Screen {
        let Some(r) = self.recipe(id) else { let t = self.recipes.iter().find(|r| r.id == id); return Screen { title: t.map(|t| t.title.clone()).unwrap_or_default(), sections: match &self.trouble { Some(w) => vec![bare(Recipe::Trouble, "trouble", vec![text(Tone::Warn, w)])], None => vec![bare(Recipe::Busy, "busy", vec![Part::Busy { text: "Loading…".into() }])] }, ..Screen::default() } };
        let f = self.factor(r); let s = &self.settings; let mut menu = vec![pic(Icon::ChefHat, "I cooked this", act("cooked").of(id)), pic(Icon::Pencil, "Edit", act("write").of(id)), pic(Icon::FolderPlus, "Groups", act("groups").of(id))];
        if let Some(u) = &r.source_url { menu.push(pic(Icon::ExternalLink, format!("Open {}", r.source_name.as_deref().unwrap_or("the source")), act("open").of(u.as_str()))); }
        menu.push(choice("Amounts in the steps", s.step_quantities, act("set").of("steps")).apart()); menu.push(pic(Icon::Trash2, "Delete", delete_recipe(id, &r.title)).bad().apart());
        let mut top = vec![]; if r.image_url.is_some() { top.push(Part::Picture(photo(self.picture(&r.image_url)))); }
        top.push(text(Tone::Big, &r.title));
        let time = |m: Option<f64>| m.filter(|m| *m > 0.0); let (p, c) = (time(r.prep_minutes), time(r.cook_minutes));
        let total = time(r.total_minutes).or((p.is_some() || c.is_some()).then(|| p.unwrap_or(0.0) + c.unwrap_or(0.0))).map(|t| format!("{}{}", minutes(t), p.zip(c).map(|(p, c)| format!(" (prep {}, cook {})", minutes(p), minutes(c))).unwrap_or_default()));
        let facts: Vec<String> = total.into_iter().chain(r.source_name.clone()).chain((!r.tags.is_empty()).then(|| r.tags.join(", "))).collect(); if !facts.is_empty() { top.push(quiet(facts.join(" · "))); }
        if !r.description.is_empty() { top.push(text(Tone::Plain, &r.description)); }
        let mut ings = vec![];
        if !r.ingredients.is_empty() {
            if s.show_quantities { ings.push(number("Making", "", self.servings_of(r))); }
            let modes = UnitMode::ALL.iter().map(|m| (m.1, m.2)).chain([("off", "Hide amounts")]); ings.push(pick("Amounts", options(modes), if s.show_quantities { UnitMode::ALL.iter().find(|m| m.0 == s.unit_mode).unwrap().1 } else { "off" }, act("amounts")));
            let stuck = unscalable_lines(&r.ingredients); if f != 1.0 && s.show_quantities && !stuck.is_empty() { ings.push(text(Tone::Warn, format!("{} could not be read, so {} as written: {}", if stuck.len() == 1 { "The amount in this line" } else { "The amounts in these lines" }, if stuck.len() == 1 { "it stays" } else { "they stay" }, stuck.join("; ")))); }
            ings.extend(self.ingredients(r, None));
        } else { ings.push(quiet("No ingredients.")); }
        let steps: Vec<Part> = if r.steps.is_empty() { vec![quiet("No method written down.")] } else { r.steps.iter().enumerate().map(|(n, x)| Part::Step { number: n + 1, spans: self.spans(r, x), done: false, now: false, act: None }).collect() };
        let mut sections = vec![bare(Recipe::About, "top", top), card(Recipe::Ingredients, "ingredients", "Ingredients", ings), card(Recipe::Method, "method", "Method", steps)]; if !r.notes.is_empty() { sections.push(card(Recipe::Notes, "notes", "Notes", vec![text(Tone::Plain, &r.notes)])); }
        // its title stands large on the page itself
        Screen { sections, tools: vec![menu_key(Icon::Ellipsis, "More", menu).named(Recipe::More)],
            foot: foot([button("Add to list", act("toList").of(id)).strong().when(!r.ingredients.is_empty()), button("Cook it", act("cook").of(id)).when(!r.steps.is_empty() || !r.ingredients.is_empty())]), ..Screen::default() }
    }
    /// The recipe for somebody at the stove: large, one step at a time, and the screen stays on.
    fn cooking(&self, id: i64) -> Screen {
        let Some(r) = self.recipe(id) else { return Screen::default() }; let c = &self.cook; let last = r.steps.len().saturating_sub(1); let mut sections = vec![];
        if let Some(x) = r.steps.get(c.at) { sections.push(section(Cooking::Steps, format!("step {}", c.at), "", Set::Bare, vec![Part::Step { number: c.at + 1, spans: self.spans(r, x), done: false, now: true, act: Some(act("step").of(c.at)) }])); }
        let uses = r.steps.get(c.at).map(|x| used(r, x));
        let only = uses.as_deref().filter(|_| !c.all);
        if !r.ingredients.is_empty() && only.is_none_or(|u| !u.is_empty()) { let mut p = vec![]; if only.is_none() && self.settings.show_quantities { p.push(number("Making", "", self.servings_of(r))); } p.extend(self.ingredients(r, only).into_iter().map(|mut x| { if let Part::Line(l) = &mut x { l.value.clear(); } x })); sections.push(card(Cooking::Ingredients, "ingredients", if only.is_none() { "All ingredients" } else { "For this step" }, p)); }
        let tools = if r.ingredients.is_empty() { vec![] } else { vec![key(Icon::ListChecks, "All ingredients", act("allIngredients")).lit(c.all).named(Cooking::All)] };
        Screen { title: r.title.clone(), full: true, sections, tools, look: format!("step {}", c.at),
            foot: vec![button("Back", act("turn").of(-1)).when(c.at > 0).part(), quiet(format!("Step {} of {}", c.at + 1, last + 1)), if c.at < last { button("Next", act("turn").of(1)).strong() } else { button("Done", act("cooked").of(id)).strong() }.part()], ..Screen::default() }
    }

    // ---------- writing and importing ----------
    fn form_page(&self, title: &str) -> Screen {
        let mut s = Screen { title: title.into(), ..Screen::default() }; let busy = !self.busy.is_empty();
        if !self.wrong.is_empty() { s.sections.push(bare(Write::Wrong, "wrong", vec![text(Tone::Bad, &self.wrong)])); }
        if busy { s.sections.push(bare(Write::Busy, "busy", vec![Part::Busy { text: self.busy.clone() }])); }
        let Some(d) = &self.draft else {
            s.sections.push(card(Write::From, "from", "", vec![field("url", "Link to a recipe", "", Typing::Address), quiet("Most recipe websites, Osta share links and Instagram posts. You can check and change everything before it is saved.")]));
            s.sections.push(card(Write::Paste, "paste", "Or paste the text", vec![area("caption", "Caption or recipe", "", 5), area("comment", "Comment with the recipe, if there is one", "", 2)])); s.foot = foot([button("Read it", act("fetch")).strong().when(!busy)]); return s;
        };
        let r = &d.recipe; let num = |n: Option<f64>| n.map(|n| n.to_string()).unwrap_or_default();
        for w in &d.warnings { s.sections.push(bare(Write::Warnings, "warning", vec![text(Tone::Warn, w)])); }
        if let Some(a) = &d.alternative { s.sections.push(bare(Write::Instead, "instead", vec![button(format!("Import from {} instead", a.label), act("fetch").of(a.url.as_str())).when(!busy).part()])); }
        let mut top = vec![]; if d.picture.is_some() { top.push(Part::Picture(photo(self.picture(&d.picture)))); }
        top.push(Part::Buttons { buttons: [Some(button(if d.picture.is_some() { "Another photo" } else { "Add a photo" }, act("photo")).icon(Icon::Camera).when(!busy)), d.picture.is_some().then(|| button("No photo", act("noPhoto")))].into_iter().flatten().collect() });
        top.extend([field("title", "Title", &r.title, Typing::Title), area("description", "Description", &r.description, 2), field("servings", "Servings", num(r.servings), Typing::Number), field("prep", "Preparation, in minutes", num(r.prep_minutes), Typing::Number), field("cook", "Cooking, in minutes", num(r.cook_minutes), Typing::Number)]);
        s.sections.push(card(Write::About, "top", "", top));
        s.sections.push(card(Write::Ingredients, "ingredients", "Ingredients", vec![area("ingredients", "One on each line", ingredients_to_block(&r.ingredients), 8), quiet("A line that starts with # is a heading.")]));
        s.sections.push(card(Write::Method, "steps", "Method", vec![area("steps", "One step on each line", r.steps.join("\n"), 8)]));
        s.sections.push(card(Write::Rest, "rest", "", vec![area("notes", "Notes", &r.notes, 2), field("tags", "Tags, with commas between them", r.tags.join(", "), Typing::Words), field("sourceName", "Where it is from", r.source_name.clone().unwrap_or_default(), Typing::Title), field("sourceUrl", "Its address", r.source_url.clone().unwrap_or_default(), Typing::Address)]));
        if !r.ingredients.is_empty() { s.sections.push(card(Write::Links, "links", "What it is in your pantry", self.linking(d))); }
        s.foot = foot([button(if r.id > 0 { "Save changes" } else { "Save recipe" }, act("saveRecipe")).strong().when(!busy)]); s
    }
    /// One menu for each line; the ones that only resemble something come first.
    fn linking(&self, d: &Draft) -> Vec<Part> {
        let (mut ask, mut sure) = (vec![], vec![]);
        for (n, (g, c)) in d.recipe.ingredients.iter().zip(&d.choices).enumerate() {
            let m = match_items(&g.name, &self.items); let mut o: Vec<Choice> = vec![]; let mut add = |i: &Item, why: &str| if !o.iter().any(|x| x.id == i.id.to_string()) { o.push(Choice { id: i.id.to_string(), label: if why.is_empty() { i.title() } else { format!("{} ({why})", i.title()) }, group: String::new() }) };
            if let Some(i) = m.exact { add(i, "same words"); }
            for (i, k) in &m.candidates { add(i, match k { MatchKind::Broader => "less specific", MatchKind::Narrower => "more specific", MatchKind::Related => "similar" }); }
            if let Link::Item { id, .. } = c { if let Some(i) = self.item(*id) { add(i, ""); } }
            o.push(Choice { id: "new".into(), label: format!("New: {}", links::new_name(g)), group: String::new() }); o.push(Choice { id: "none".into(), label: "Don't link".into(), group: String::new() });
            let on = match c { Link::Item { id, .. } => id.to_string(), Link::New { .. } => "new".into(), Link::None => "none".into() };
            if m.exact.is_none() && !m.candidates.is_empty() { &mut ask } else { &mut sure }.push(pick(&g.raw, o, on, act("choose").of(n)));
        }
        let mut out = vec![quiet("The shopping list and “I cooked this” use this. The recipe keeps its own wording.")];
        if !ask.is_empty() { out.push(text(Tone::Title, if ask.len() == 1 { "Please check this one" } else { "Please check these" })); out.extend(ask); if !sure.is_empty() { out.push(text(Tone::Title, "The others")); } }
        out.extend(sure); out
    }

    // ---------- sheets ----------
    fn sheet_of(&self, s: &Sheet) -> Option<turbo_screens::Sheet> {
        let wrong = || (!self.wrong.is_empty()).then(|| text(Tone::Bad, &self.wrong));
        let (title, parts, foot): (String, Vec<Part>, Vec<Button>) = match s {
            Sheet::For { recipe, lines } => {
                let r = self.recipe(*recipe)?; let n = lines.iter().filter(|l| l.need).count();
                let side = |need: bool| -> Vec<Part> { let v: Vec<Part> = lines.iter().enumerate().filter(|(_, l)| l.need == need).map(|(n, l)| Line { id: format!("for {n}"), title: l.name.clone(), note: l.why.clone(), value: l.qty.map(|q| pretty_stock(q, l.unit.as_deref())).unwrap_or_default(), keys: vec![key(if need { Icon::ArrowDown } else { Icon::ArrowUp }, if need { format!("Have {}", l.name) } else { format!("Need {}", l.name) }, act("flip").of(n))], act: Some(act("flip").of(n)), ..Line::default() }.into()).collect(); if v.is_empty() { vec![quiet("Nothing")] } else { v } };
                let sure = lines.iter().filter(|l| !l.need).all(|l| l.sure || l.moved); let mut p = vec![text(Tone::Title, "Need")]; p.extend(side(true)); p.push(text(Tone::Title, if sure { "You have" } else { "You probably have" })); p.extend(side(false));
                (r.title.clone(), p, vec![button(if n > 0 { format!("Add {n} to {}", if self.stay().is_some() { "your away list" } else { "the list" }) } else { "You have everything".into() }, act("addFor")).strong().when(n > 0 || lines.iter().any(|l| l.moved))])
            }
            Sheet::OnList(id) => { let e = self.list.iter().find(|e| e.id == *id)?; let mut p: Vec<Part> = wrong().into_iter().collect(); p.push(field("much", "How much, if it matters", Core::much(e), Typing::Words)); p.push(Line { id: "already".into(), icon: Some(Icon::Check), title: "Already have it".into(), act: Some(act("already").of(e.id)), ..Line::default() }.into()); p.push(Line { id: "remove".into(), icon: Some(Icon::X), title: "Take off the list".into(), act: Some(act("removeLine").of(e.id)), ..Line::default() }.into()); (title_case(&e.name), p, vec![button("Done", act("saveLine").of(e.id)).strong()]) }
            Sheet::Thing(id) => {
                let i = self.item(*id)?; let st = self.status(i); let mut p: Vec<Part> = wrong().into_iter().collect();
                let say = if i.counted { String::new() } else if st.guess && st.state != State::Unsure { format!("Probably {}{}", match st.state { State::Have => "still there", State::Low => "running low", _ => "out" }, if st.why.is_empty() { String::new() } else { format!(": {}", st.why) }) } else { st.why.clone() }; if !say.is_empty() { p.push(quiet(say)); }
                p.push(Part::Choices { options: options([("have", "Got it"), ("low", "Running low"), ("out", "Out")]), on: match st.state { State::Have => vec!["have".into()], State::Low => vec!["low".into()], State::Out => vec!["out".into()], _ => vec![] }, many: false, beside: None, act: act("state").of(i.id), set: Spread::Pill });
                p.push(field("much", "How much, if you want to count it", self.held(i), Typing::Words)); let mut places: Vec<String> = vec![]; for b in &self.layout.blocks { if let Some(n) = b.place() { if !places.iter().any(|p| p == n) { places.push(n.into()); } } }
                if !places.is_empty() { let now = i.place.clone().unwrap_or_default(); if !now.is_empty() && !places.contains(&now) { places.push(now.clone()); } p.push(pick("Kept in", options(std::iter::once(("", "Not set")).chain(places.iter().map(|x| (x.as_str(), x.as_str())))), now, act("keepIn").of(i.id))); }
                p.push(button("Everything about it", act("itemAll").of(i.id)).icon(Icon::SlidersHorizontal).part());
                (i.title(), p, vec![button(if self.listed(i.id) { "On the list" } else { "Add to list" }, act("add").of(i.id)).when(!self.listed(i.id)), button("Done", act("saveThing").of(i.id)).strong()])
            }
            Sheet::Finished { trip, bought, learned } => { let mut p = vec![text(Tone::Plain, format!("{} in your kitchen now.", if *bought == 1 { "1 thing is".into() } else { format!("{bought} things are") }))]; if self.unsent.iter().any(|w| w.id == *trip) && !self.sending(trip) { p.push(quiet("There is no connection, so this phone keeps it and tells the server later.")); } if let Some(l) = learned { p.push(quiet(format!("Next time{}: {l}.", self.shop().map(|s| format!(" at {}", s.name)).unwrap_or_default()))); } ("Shopping done".into(), p, vec![button("Undo", act("unfinish").of(trip.as_str())), button("Close", act("close")).strong()]) }
            Sheet::Leaving { empty, days } => ("Away from home".into(), vec![quiet("You get a list of your own. What you buy and cook while you are away stays out of your kitchen and your list at home, and nothing is learned from it."),
                text(Tone::Title, "Is anyone still at home?"), Part::Choices { options: options([("yes", "Yes"), ("no", "Nobody")]), on: vec![if *empty { "no" } else { "yes" }.into()], many: false, beside: None, act: act("leaveWho"), set: Spread::Pill }, quiet(if *empty { "The guesses about your kitchen stand still on this phone until you are back." } else { "Home goes on as usual." }),
                text(Tone::Title, "How long?"), Part::Choices { options: options([("0", "I'll say when"), ("3", "A few days"), ("7", "A week"), ("14", "Two weeks")]), on: vec![days.to_string()], many: false, beside: None, act: act("leaveDays"), set: Spread::Chips }], vec![button("Not now", act("close")), button("Start", act("leave")).strong()]),
            Sheet::Home => { let got: Vec<&Thing> = self.stay()?.things.iter().filter(|t| t.got.is_some()).collect(); let n = got.iter().filter(|t| t.home).count(); let mut p: Vec<Part> = wrong().into_iter().collect(); p.push(quiet("Did anything come home with you? Tick what goes in your kitchen."));
                p.extend(got.iter().map(|t| Line { id: format!("along {}", t.id), title: title_case(&t.name), ticked: Some(t.home), act: Some(act("along").of(t.id)), ..Line::default() }.into())); ("Welcome home".into(), p, vec![button("Still away", act("close")), button(match n { 0 => "Nothing came home".into(), n => format!("Put {n} in the kitchen") }, act("home")).strong()]) }
            Sheet::Bring(things) => {
                let line = |(n, t): (usize, &Value)| -> Part { let amount = t["qty"].as_f64().map(|q| format_stock(q, t["unit"].as_str())).unwrap_or_default(); Line { id: format!("thing {n}"), title: t["name"].as_str().unwrap_or("").into(), note: [t["heading"].as_str(), t["note"].as_str()].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "), value: if t["listed"] == true && t["crossed"] != true { "on the list".into() } else { amount }, ..Line::default() }.into() };
                let (off, on): (Vec<(usize, &Value)>, Vec<(usize, &Value)>) = things.iter().enumerate().partition(|x| x.1["crossed"] == true);
                let mut p: Vec<Part> = wrong().into_iter().collect();
                if !on.is_empty() { p.push(text(Tone::Title, format!("For the list: {}", on.len()))); let more = on.len().saturating_sub(60); p.extend(on.into_iter().take(60).map(line)); if more > 0 { p.push(quiet(format!("and {more} more"))); } }
                if !off.is_empty() { p.push(text(Tone::Title, format!("Crossed off: {}", off.len()))); p.push(quiet("These stay off the list. Typing finds them, with their notes.")); let more = off.len().saturating_sub(30); p.extend(off.into_iter().take(30).map(line)); if more > 0 { p.push(quiet(format!("and {more} more"))); } }
                ("Add this list?".into(), p, vec![button("Cancel", act("close")), button("Add them", act("bring")).strong()])
            }
            Sheet::Paste => ("Paste a list".into(), vec![area("lines", "One thing on each line", "", 7)], vec![button("Add them", act("savePaste")).strong()]),
            Sheet::Item(f) => { let i = self.item(f.id)?; let mut p: Vec<Part> = wrong().into_iter().collect(); p.extend(self.item_form_parts(f, i)); (i.title(), p, vec![button("Delete", delete_item(i)).bad(), button("Save", act("saveItem")).strong()]) }
            Sheet::Groups(id) => {
                let r = self.recipes.iter().find(|r| r.id == *id)?; let mut p: Vec<Part> = self.groups.iter().map(|g| { let on = r.group_ids.contains(&g.id); Line { id: format!("group {}", g.id), title: g.name.clone(), note: count(g.count as usize, "recipe"), ticked: Some(on), act: Some(act("inGroup").of(json!([id, g.id]))), keys: vec![key(Icon::Trash2, format!("Delete the group {}", g.name), act("deleteGroup").of(g.id).sure(format!("Delete the group “{}”?", g.name), "Its recipes stay.", "Delete"))], ..Line::default() }.into() }).collect();
                p.push(field("group", "New group", "", Typing::Title)); p.push(button("Make it", act("newGroup")).part()); ("Groups".into(), p, vec![])
            }
            Sheet::Connect(s) => ("Connect this phone?".into(), vec![text(Tone::Plain, format!("It will connect to {}. Only say yes if you made this code yourself.", s.url))].into_iter().chain((self.server.is_some()).then(|| quiet("It replaces the connection this phone has now."))).collect(), vec![button("Connect", act("connect")).strong()]),
            Sheet::Pairing(None) => {
                let s = self.server.as_ref()?; let mut p: Vec<Part> = wrong().into_iter().collect(); if !self.busy.is_empty() { p.push(Part::Busy { text: self.busy.clone() }); }
                p.extend([field("address", "Address the other device should use", &s.url, Typing::Address), quiet("Use the one that works from where that device will be."), field("device", "What to call it", "", Typing::Title)]); ("Pair another device".into(), p, vec![button("Make a code", act("makeCode")).strong()])
            }
            Sheet::Pairing(Some(c)) => ("Pair another device".into(), vec![Part::Code { text: c.clone(), label: "Pairing code".into() }, quiet("Scan it on the other device, or paste the code there."), text(Tone::Warn, "The code is a password: whoever has it can read and change your pantry. It is shown once.")], vec![button("Copy the code", act("copy").of(c.as_str())).icon(Icon::Copy)]),
            Sheet::Shop(id) if *id == 0 => ("Another shop".into(), { let mut p = vec![field("shop", "What is it called?", "", Typing::Title)]; if self.shops.is_empty() { p.push(button("New World", act("newShop").of("New World")).icon(Icon::Store).part()); } p.push(quiet("It starts in the usual order and learns yours as you tick things off.")); p }, vec![button("Add it", act("newShop")).strong()]),
            Sheet::Shop(id) => { let s = self.shops.iter().find(|s| s.id == *id)?; let plan = self.plan_of(Some(s)); let o = walk::areas(&plan.order); let last = o.len() - 1;
                (s.name.clone(), std::iter::once(quiet(match plan.source { walk::Source::Usual => "The order most shops have, until you have shopped here.".into(), walk::Source::ByHand => "In the order you made. It still learns when you shop.".into(), walk::Source::Learned(n) => format!("Learned from {}.", count(n, "trip")) })).chain(o.iter().enumerate().map(|(n, g)| Line { id: (*g).into(), title: (*g).into(), keys: vec![key(Icon::ArrowUp, format!("{g} earlier"), act("area").of(json!([id, g, o[n.max(1) - 1]]))).when(n > 0), key(Icon::ArrowDown, format!("{g} later"), act("area").of(json!([id, g, o[(n + 1).min(last)]]))).when(n < last)], ..Line::default() }.into())).collect(), vec![button("Delete", act("deleteShop").of(*id).sure(format!("Delete “{}”?", s.name), "What it learned goes with it.", "Delete")).bad(), button("Done", act("close")).strong()]) }
        };
        Some(turbo_screens::Sheet { key: format!("sheet {}", self.sheets), title, button: None, parts, foot: self::foot(foot), close: act("close") })
    }
    fn item_form_parts(&self, f: &ItemForm, i: &Item) -> Vec<Part> {
        const EACH: &[(&str, &str)] = &[("", "each"), ("bag", "bags"), ("bottle", "bottles"), ("box", "boxes"), ("can", "cans"), ("jar", "jars"), ("packet", "packets"), ("bunch", "bunches"), ("clove", "cloves"), ("slice", "slices"), ("piece", "pieces")];
        const WEIGHT: &[(&str, &str)] = &[("g", "grams"), ("kg", "kilograms"), ("ml", "millilitres"), ("l", "litres")];
        let u = f.unit.as_deref(); let big = matches!(u, Some("kg" | "l")); let form = |w: &str| act("form").of(json!([w])); let units = if f.mode == CountMode::Amount { EACH } else { WEIGHT };
        let mut o = options(units.iter().copied()); if !units.iter().any(|x| x.0 == u.unwrap_or("")) { o.push(Choice { id: u.unwrap_or("").into(), label: u.unwrap_or("").into(), group: String::new() }); }
        let mut p = vec![field("name", "Name", i.title(), Typing::Title), text(Tone::Title, "How is it counted?"), Part::Choices { options: options(CountMode::ALL.iter().map(|m| (m.1, m.2))), on: vec![f.mode.id().into()], many: false, beside: None, act: form("mode"), set: Spread::Pill }, pick("Measured in", o, u.unwrap_or(""), form("unit"))];
        let step = |label: &str| number(label, "", amount(f.step, u, if big { 0.25 } else if u == Some("g") || u == Some("ml") { if f.mode == CountMode::Chunks { 50.0 } else { 25.0 } } else { 1.0 }, label, "form", "step", 0.001));
        if f.mode == CountMode::Chunks { p.push(step("One chunk is")); }
        p.push(number("Usual amount to buy", "", amount(f.usual, u, f.step, "usual amount", "form", "usual", 0.0)));
        p.push(Part::Switch { label: "Can't run out".into(), note: "It goes on the shopping list by itself when it is out or running low.".into(), on: f.essential, act: form("essential") });
        if !f.more { p.push(button("All settings", form("more")).icon(Icon::SlidersHorizontal).part()); return p; }
        if f.mode != CountMode::Chunks { p.push(step("Each tap changes it by")); }
        p.push(number("Keep at least", "0: don't watch it", amount(f.min, u, f.step, "keep at least", "form", "min", 0.0)));
        p.push(pick("Shop group", GROUP_SECTIONS.iter().flat_map(|(s, g)| g.iter().map(move |g| Choice { id: (*g).into(), label: (*g).into(), group: (*s).into() })).collect(), &f.category, form("category")));
        let place = f.place.clone().unwrap_or_default(); let mut places = options(std::iter::once(("", "Not set")).chain(PLACES.iter().map(|p| (*p, *p)))); if !places.iter().any(|x| x.id == place) { places.push(Choice { id: place.clone(), label: place.clone(), group: String::new() }); }
        p.push(pick("Kept in", places, place, form("place")));
        p.extend([text(Tone::Title, "Also written as"), quiet("Recipes that use these words are linked to it.")]);
        p.extend(f.aliases.iter().map(|a| Part::from(Line { id: format!("alias {a}"), title: a.clone(), long: true, keys: vec![key(Icon::X, format!("Remove {a}"), act("form").of(json!(["noAlias", a])))], ..Line::default() })));
        p.extend([field("alias", "Another wording", "", Typing::Words), field("cup", "Grams in a cup", i.grams_per_cup.map(|g| g.to_string()).unwrap_or_default(), Typing::Number)]); p
    }

    // ---------- settings ----------
    fn settings_page(&self) -> Screen {
        let at = if self.page.is_empty() { "look" } else { &self.page };
        let mut s = Screen { title: "Settings".into(), places: Some(Places { all: options(PAGES.iter().copied()), at: at.into(), go: act("page") }), ..Screen::default() };
        s.sections = match at {
            "items" => { s.find = self.find_box("Search items"); let bring = bare(Settings::Bring, "bring", vec![button("Bring a list from a PDF", act("bringFile")).icon(Icon::ClipboardList).part()]); let q = self.typed(); let mut some: Vec<&Item> = if q.is_empty() { self.items.iter().collect() } else { search_items(&self.items, q, 60) }; if q.is_empty() { some.sort_by(|a, b| sort_names(&a.name, &b.name)); }
                if some.is_empty() { vec![bring, bare(Settings::Empty, "none", vec![blank(Icon::Package, if self.items.is_empty() { "No items yet. Add some in the pantry or the shopping list." } else { "Nothing matches that." })])] } else { vec![bring, section(Settings::Items, "items", "", Set::Lines, some.into_iter().map(|i| Line { id: format!("item {}", i.id), title: i.title(), note: i.category.clone(), value: self.held(i), act: Some(act("itemAll").of(i.id)), ..Line::default() }.into()).collect())] } }
            "duplicates" => self.duplicates(),
            "stores" => { let mut v = vec![]; if !self.shops.is_empty() { v.push(section(Settings::Stores, "stores", "", Set::Lines, self.shops.iter().map(|s| Line { id: format!("shop {}", s.id), icon: Some(Icon::Store), title: s.name.clone(), act: Some(act("shop").of(s.id)), ..Line::default() }.into()).collect())); }
                v.push(card(Settings::NewStore, &format!("new store {}", self.drafts), "Add a store", vec![quiet("The list learns the order of each store from the order you tick things off."), field("shop", "Name", "", Typing::Title), button("Add it", act("newShop")).part()])); v }
            "server" => self.server_page(),
            _ => vec![card(Settings::Look, "look", "Appearance", vec![Part::Appearance { act: "look".into(), search: "Find or add".into(), add: "Add".into(), title: "Shop".into(), lines: [("Chicken Thighs", "600 g"), ("Bananas", ""), ("Milk", "2 l")].map(|(a, b)| (a.into(), b.into())).to_vec(), menu: ["Got it", "Running low", "Out"].map(Into::into).to_vec() }]),
                card(Settings::Timers, "lists", "Cooking", vec![switch("Sound when a timer is done", "", self.settings.timer_sound, "sound")])],
        }; s
    }
    fn duplicates(&self) -> Vec<Section> {
        if self.pairs.is_empty() { return vec![bare(Settings::Empty, "none", vec![if self.known.contains(&Topic::Pairs) { blank(Icon::Check, "No likely duplicates. New ones show up here as items are added.") } else { Part::Busy { text: "Looking…".into() } }])]; }
        std::iter::once(bare(Settings::Duplicates, "about", vec![quiet("Items that could be the same thing. Nothing is merged unless you say so.")])).chain(self.pairs.iter().map(|p| {
            let keep = |a: &Item, b: &Item| button(format!("Keep {}", a.title()), act("merge").of(json!([b.id, a.id])).sure(format!("Merge {} into {}?", b.title(), a.title()), "The stock is added together, and the list and recipes follow. The other name stays as another way to write it.", "Merge"));
            card(Settings::Duplicates, &format!("pair {} {}", p.a.id, p.b.id), if p.reason == "spelling" { "Almost the same spelling" } else { "One name is part of the other" }, vec![Line { id: "a".into(), title: p.a.title(), value: held(&p.a), ..Line::default() }.into(), Line { id: "b".into(), title: p.b.title(), value: held(&p.b), ..Line::default() }.into(), Part::Buttons { buttons: vec![keep(&p.a, &p.b), keep(&p.b, &p.a), button("Different things", act("different").of(json!([p.a.id, p.b.id])))] }])
        })).collect()
    }
    fn server_page(&self) -> Vec<Section> {
        let Some(s) = &self.server else { return vec![] }; let mut v = vec![];
        if let Some(w) = &self.trouble { v.push(bare(Settings::Trouble, "trouble", vec![text(Tone::Warn, w)])); }
        v.push(card(Settings::Server, "server", "Connected", vec![Line { id: "server".into(), icon: Some(Icon::Link2), title: s.url.clone(), long: true, note: if s.access.is_some() { "with a Cloudflare Access service token".into() } else { String::new() }, ..Line::default() }.into(), field("me", "Your name here", &self.user, Typing::Title), Part::Buttons { buttons: vec![button("Save the name", act("rename")), button("Disconnect", act("disconnect").sure("Disconnect this phone?", "What is on the server stays there. To connect again you need a pairing code.", "Disconnect")).bad()] }]));
        v.push(card(Settings::Notifications, "alerts", "Notifications", vec![switch("When someone else changes the list", "Works while Android keeps the app running in the background.", self.settings.notify, "notify")]));
        let mut d: Vec<Part> = self.devices.iter().map(|d| Line { id: format!("device {}", d.id), icon: Some(Icon::Smartphone), title: if d.label.is_empty() { "Paired device".into() } else { d.label.clone() }, note: d.last_used.as_deref().and_then(|t| self.day(t)).map_or("Not used yet".into(), |t| format!("Last used {t}")), keys: vec![key(Icon::Trash2, format!("Remove {}", d.label), act("removeDevice").of(d.id).sure(format!("Remove {}?", d.label), "It can no longer use this pantry. If it is this phone, you have to pair again.", "Remove"))], ..Line::default() }.into()).collect();
        d.push(button("Pair another device", act("pairing")).icon(Icon::Smartphone).part()); v.push(card(Settings::Devices, "devices", "Paired devices", d)); v
    }
    fn connecting(&self) -> Screen {
        let mut other: Vec<Part> = vec![quiet("For whoever set TurboPantry up. It is all in the code, so with a code none of this is needed.")]; if !self.wrong.is_empty() { other.push(text(Tone::Bad, &self.wrong)); }
        other.extend([field("address", "Server address", "", Typing::Address), field("token", "Access token", "", Typing::Secret), field("accessId", "Cloudflare Access client ID, if it has one", "", Typing::Code), field("accessSecret", "Cloudflare Access client secret", "", Typing::Secret), button("Sign in", act("signIn")).part()]);
        let step = if self.entering { Step::Done } else if self.shut.is_some() { Step::Failed } else if self.joining.is_some() { Step::Working } else { Step::Welcome }; let kitchen = || "Your kitchen".to_string(); let shut = self.shut.as_ref();
        Screen { title: "TurboPantry".into(), join: Some(Join { step, app: "TurboPantry".into(), icons: vec![Icon::ChefHat, Icon::ShoppingCart, Icon::Refrigerator, Icon::BookOpen, Icon::Timer, Icon::Store, Icon::Package, Icon::ClipboardList], line: "Open TurboPantry on your computer and choose Pair a device.".into(), how: crate::app::HOW.map(Into::into).into(),
            found: if self.entering || self.met { kitchen() } else { String::new() }, why: shut.map(|s| s.why.clone()).unwrap_or_default(), fix: shut.map(|s| s.fix.into()).unwrap_or_default(), help: shut.map(|s| s.help.clone()), detail: shut.map(|s| s.detail.clone()).unwrap_or_default(),
            other, scan: act("scan"), code: act("pair"), copy: act("copy"), back: act("stay"), opened: act("entered"), ..Join::default() }), ..Screen::default() }
    }
    /// "2026-12-25T04:00:00Z" is "25 Dec 2026" where the phone is.
    fn date(&self, t: f64) -> String { let (_, m, d) = civil(crate::away::day(t, self.offset)); format!("{d} {}", ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][m as usize - 1]) }
    fn day(&self, iso: &str) -> Option<String> { let (y, m, d) = civil(((millis(iso)? + self.offset * 60_000.0) / 86_400_000.0).floor() as i64); Some(format!("{d} {} {y}", ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m as usize - 1])) }
}
fn switch(label: &str, note: &str, on: bool, what: &str) -> Part { Part::Switch { label: label.into(), note: note.into(), on, act: act("set").of(what) } }
fn delete_item(i: &Item) -> Act { act("deleteItem").of(i.id).sure(format!("Delete “{}”?", i.title()), "Recipes keep their wording but lose the link.", "Delete") }
fn delete_recipe(id: i64, title: &str) -> Act { act("deleteRecipe").of(id).sure(format!("Delete “{title}”?"), "This cannot be undone.", "Delete") }
fn done(got: usize, all: usize) -> Button { button(format!("Done shopping · {got} of {all}"), act("finish")).strong() }
fn how_to_update() -> Section { card(Outdated::How, "old", "Update your server", vec![text(Tone::Plain, "In TurboPantry in your browser: Settings > Server > Update server."), quiet("If that button is missing or fails, run this on the machine TurboPantry is on:"), text(Tone::Plain, UPDATE), button("Copy the command", act("copy").of(UPDATE)).icon(Icon::Copy).part()]) }
