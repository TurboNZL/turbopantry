//! What is on each screen, in which order and in which words. Reads the state in app.rs and changes nothing.
use crate::amounts::{display_amount, format_quantity, format_stock, ingredients_to_block, pretty_stock, unit_label, unscalable_lines, UnitMode};
use crate::app::{UPDATE, Core, Draft, ItemForm, Place, Sheet, Timer, Topic};
use crate::items::{fine_step, group_order, groups, match_items, search_items, sort_names, title_case, CountMode, Item, MatchKind, GROUP_SECTIONS, PLACES};
use crate::links::{self, Choice as Link};
use crate::method::{find_times, highlight_step};
use crate::model::{Entry, Recipe, Summary};
use crate::stock;
use crate::text::round;
use crate::words::{clock, minutes, spoken};
use serde_json::{json, Value};
use turbo_screens::*;

const TABS: &[(&str, &str, Icon)] = &[("recipes", "Recipes", Icon::BookOpen), ("pantry", "Pantry", Icon::Package), ("shopping", "Shopping", Icon::ShoppingCart), ("settings", "Settings", Icon::Settings)];
const PAGES: &[(&str, &str)] = &[("look", "Appearance"), ("items", "Items"), ("duplicates", "Duplicates"), ("stores", "Stores"), ("server", "Server")];
/// "5 things", "1 thing"
fn count(n: usize, one: &str) -> String { format!("{n} {one}{}", if n == 1 { "" } else { "s" }) }
/// An amount that changes by `step`: `name` gets `[what, ±step]`, or `[what]` and the text that was typed.
fn amount(q: f64, unit: Option<&str>, step: f64, of: &str, name: &str, what: impl Into<Value>, least: f64) -> Amount {
    let w = what.into(); let text = format_quantity(q); let to = |by: f64| act(name).of(json!([w, by]));
    Amount { text: if text.is_empty() { "0".into() } else { text }, unit: unit_label(unit, Some(q)), of: of.into(), less: (q > least).then(|| to(-step)), more: Some(to(step)), set: Some(act(name).of(json!([w]))) }
}
fn number(label: &str, note: &str, amount: Amount) -> Part { Part::Number { label: label.into(), note: note.into(), amount } }
fn blank(icon: Icon, text: &str) -> Part { Part::Blank { icon, text: text.into() } }
fn bare(id: &str, parts: Vec<Part>) -> Section { section(id, "", Set::Bare, parts) }
fn card(id: &str, title: &str, parts: Vec<Part>) -> Section { section(id, title, Set::Card, parts) }
fn mark(i: &Item) -> Mark { if i.out() { Mark::Bad } else if i.low() { Mark::Warn } else { Mark::Good } }
fn held(i: &Item) -> String { if i.out() { "out".into() } else { format_stock(i.qty, i.unit()) } }

impl Core {
    pub fn window(&self) -> Window {
        let open = self.list.len(); let place = self.stack.last(); let tab = self.tab();
        let (key, mut screen) = match place {
            _ if self.server.is_none() => ("connect".into(), self.connecting()),
            Some(Place::Recipe(id)) => (format!("recipe {id}"), self.recipe_page(*id)),
            Some(Place::Cook(id)) => (format!("cook {id}"), self.cooking(*id)),
            Some(Place::Import) => (format!("import {}", self.drafts * u64::from(self.draft.is_some())), self.form_page("Import a recipe")),
            Some(Place::Edit(r)) => (format!("edit {}", self.drafts), self.form_page(if r.is_some() { "Edit recipe" } else { "New recipe" })),
            None => (tab.into(), match tab { "shopping" => self.shopping(), "pantry" => self.pantry(), "settings" => self.settings_page(), _ => self.recipes_page() }),
        };
        if place.is_some() && self.server.is_some() { screen.back = Some(act("back")); }
        screen.sheet = self.sheet.as_ref().and_then(|s| self.sheet_of(s));
        Window {
            key, depth: self.stack.len(), tab: if self.server.is_some() { tab.into() } else { String::new() },
            tabs: if self.server.is_some() { TABS.iter().map(|(id, l, i)| Tab { id: (*id).into(), label: (*l).into(), icon: *i, count: if *id == "shopping" && open > 0 { open.to_string() } else { String::new() } }).collect() } else { vec![] },
            screen, running: self.timers.iter().map(|t| self.timer(t)).collect(), again: self.wait(),
        }
    }
    fn find_box(&self, hint: &str) -> Option<Find> { let f = self.find.get(&self.find_key()); Some(Find { hint: hint.into(), clear: "Clear".into(), text: f.map(|f| f.0.clone()).unwrap_or_default(), turn: f.map_or(0, |f| f.1), live: act("find"), enter: act("enter") }) }
    /// Why a page may be out of date or empty.
    fn state(&self, t: Topic) -> Vec<Section> {
        let known = self.known.contains(&t);
        match &self.trouble { Some(w) => vec![bare("trouble", vec![text(Tone::Warn, if known { format!("{w} This is what was here last.") } else { w.clone() })])], None if !known => vec![bare("busy", vec![Part::Busy { text: "Loading…".into() }])], None => vec![] }
    }
    fn timer(&self, t: &Timer) -> Line {
        let left = t.ends.map_or(t.left, |e| ((e - self.now) / 1000.0).max(0.0));
        Line { id: format!("timer {}", t.id), icon: Some(Icon::Timer), title: t.label.clone(), value: if t.rang { "Done".into() } else { clock(left) }, mark: if t.rang { Mark::Good } else { Mark::Accent }, keys: [
            (!t.rang).then(|| if t.ends.is_some() { key(Icon::Pause, "Pause the timer", act("pause").of(t.id)) } else { key(Icon::Play, "Go on", act("pause").of(t.id)) }), Some(key(Icon::Plus, "One minute more", act("longer").of(t.id))), Some(key(Icon::X, "Stop the timer", act("stop").of(t.id)))].into_iter().flatten().collect(), ..Line::default() }
    }

    // ---------- shopping ----------
    fn shopping(&self) -> Screen {
        let browse = key(Icon::Package, if self.browse { "Back to the list" } else { "Add from the pantry" }, act("browse")).lit(self.browse); let typed = self.typed();
        let mut s = Screen { title: if self.browse { "Add from the pantry".into() } else { "Shopping".into() }, find: self.find_box(if self.browse { "Search the pantry" } else { "Add: milk, 750 ch, 2kg flour…" }), tools: vec![browse], ..Screen::default() };
        if self.browse { s.sections = self.browsing(typed); return s; }
        if !self.shops.is_empty() {
            let mut m = vec![choice("Standard order", self.settings.store.is_none(), act("store"))]; m.extend(self.shops.iter().map(|x| choice(&x.name, self.settings.store == Some(x.id), act("store").of(x.id)))); s.tools.insert(0, menu_key(Icon::Store, "Store", m));
        }
        if !typed.is_empty() { s.sections = vec![section("offers", "", Set::Lines, self.offers())]; return s; }
        s.sections = self.state(Topic::List);
        let low: Vec<&Item> = self.items.iter().filter(|i| i.tracked && i.low() && !self.listed(i.id)).collect();
        if !low.is_empty() { s.sections.push(section("low", "Running low", Set::Bare, vec![Part::Buttons { buttons: low.iter().map(|i| button(i.title(), act("list").of(i.id)).icon(Icon::Plus)).collect() }])); }
        let shop = self.shops.iter().find(|x| Some(x.id) == self.settings.store); let order = group_order(shop.map_or(&[], |x| &x.order));
        let mut left: Vec<&Entry> = self.list.iter().collect();
        for g in order { let (mine, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|e| e.category == g); left = rest; if !mine.is_empty() { s.sections.push(section(g, g, Set::Lines, mine.into_iter().map(|e| self.entry(e).into()).collect())); } }
        if !left.is_empty() { s.sections.push(section("rest", "Other", Set::Lines, left.into_iter().map(|e| self.entry(e).into()).collect())); }
        if self.list.is_empty() && self.known.contains(&Topic::List) { s.sections.push(bare("none", vec![blank(Icon::ShoppingCart, "The list is empty. Type above to add something, or open a recipe to add only what it is missing.")])); }
        s
    }
    fn listed(&self, item: i64) -> bool { self.list.iter().any(|e| e.item_id == Some(item)) }
    fn entry(&self, e: &Entry) -> Line {
        let title = title_case(&e.name); let it = e.item_id.and_then(|i| self.item(i));
        let mut menu = vec![item(Icon::Check, "Cross off (bought)", act("buy").of(e.id))];
        if let Some(i) = it { menu.push(item(Icon::Package, "View in the pantry", act("inPantry").of(i.id))); if !i.out() { menu.push(item(Icon::PackageX, "I'm out of it", act("outSaid").of(i.id))); } }
        menu.push(item(Icon::Trash2, "Remove, not bought", act("takeOff").of(e.id)).bad());
        Line { id: format!("entry {}", e.id), amount: e.qty.map(|q| amount(q, e.unit.as_deref(), if e.step > 0.0 { e.step } else { 1.0 }, &title, "entry", e.id, 0.0)), keys: vec![key(Icon::Trash2, format!("Remove {title}, not bought"), act("takeOff").of(e.id))], note: e.note.clone(), act: Some(act("buy").of(e.id)), leaves: true, menu, title, ..Line::default() }
    }
    /// What the words typed could mean, best first.
    fn offers(&self) -> Vec<Part> {
        let p = crate::items::parse_quick_add(self.typed());
        let mut out: Vec<Part> = self.suggestions().into_iter().map(|i| {
            let unit = if p.qty.is_some() && p.unit.is_some() { p.unit.as_deref() } else { i.unit() };
            Line { id: format!("item {}", i.id), title: i.title(), note: if self.listed(i.id) { "already on the list".into() } else if i.out() { "out".into() } else { format!("{} {}", held(i), if i.low() { "(low)" } else { "in stock" }) }, mark: mark(i), value: format_stock(p.qty.unwrap_or(i.default_qty), unit), act: Some(act("suggest").of(i.id)), ..Line::default() }.into()
        }).collect();
        if self.exact().is_none() && !p.words.is_empty() { out.push(Line { id: "new".into(), icon: Some(Icon::Plus), title: format!("Add “{}” as a new item", title_case(&p.words)), value: p.qty.map(|q| format_stock(q, p.unit.as_deref())).unwrap_or_default(), mark: Mark::Accent, act: Some(act("new")), ..Line::default() }.into()); }
        out
    }
    /// Everything that is kept, coloured by how much there is.
    fn browsing(&self, typed: &str) -> Vec<Section> {
        let some: Vec<&Item> = if typed.is_empty() { self.items.iter().filter(|i| i.tracked).collect() } else { search_items(&self.items, typed, 200).into_iter().filter(|i| i.tracked).collect() };
        if some.is_empty() { return vec![bare("none", vec![blank(Icon::Package, if self.items.is_empty() { "The pantry is empty. Things you add to the list are kept here." } else { "Nothing in the pantry matches that." })])]; }
        by_group(some, |_| false, |i| {
            let on = self.listed(i.id); let usual = format_stock(i.default_qty, i.unit());
            Line { id: format!("item {}", i.id), title: i.title(), note: held(i), mark: mark(i), value: if on { "on the list".into() } else { String::new() }, keys: if on { vec![] } else { vec![key(Icon::Plus, format!("Add {usual} {} to the list", i.title()), act("list").of(i.id))] }, act: (!on).then(|| act("list").of(i.id)), ..Line::default() }
        })
    }

    // ---------- the pantry ----------
    fn pantry(&self) -> Screen {
        let typed = self.typed(); let mut s = Screen { title: "Pantry".into(), find: self.find_box("Find or add: milk, 2kg flour…"), ..Screen::default() };
        let row = |i: &Item| self.stocked(i); let outed = |i: &Item| self.outed.iter().any(|o| o.0 == i.id);
        if !typed.is_empty() {
            let hits = search_items(&self.items, typed, 200); let p = crate::items::parse_quick_add(typed); let words = search_items(&self.items, &p.words, 200);
            if self.exact().is_none() && !p.words.is_empty() { s.sections.push(section("new", "", Set::Lines, vec![Line { id: "new".into(), icon: Some(Icon::Plus), title: format!("Add “{}”", title_case(&p.words)), value: format_stock(p.qty.unwrap_or(1.0), p.unit.as_deref()), mark: Mark::Accent, act: Some(act("enter")), ..Line::default() }.into()])); }
            s.sections.extend(by_group(if hits.is_empty() { words } else { hits }, |i| i.out() && !outed(i), row)); return s;
        }
        s.sections = self.state(Topic::Items);
        if self.items.is_empty() { if self.known.contains(&Topic::Items) { s.sections.push(bare("none", vec![blank(Icon::Package, "Nothing in the pantry yet. Type above to add what you have: “2kg flour” sets the amount too. What you cross off the shopping list comes here by itself.")])); } return s; }
        let have = self.items.iter().filter(|i| !i.out()).count(); let n = [("have", format!("Have {have}")), ("out", format!("Out of {}", self.items.len() - have))];
        s.sections.push(bare("show", vec![Part::Choices { options: options(n.iter().map(|(i, l)| (*i, l.as_str()))), on: [("have", self.settings.have), ("out", self.settings.out)].iter().filter(|x| x.1).map(|x| x.0.into()).collect(), act: act("show"), set: Spread::Chips }]));
        let low: Vec<&Item> = self.items.iter().filter(|i| i.low() && !self.listed(i.id)).collect();
        if !low.is_empty() { s.sections.push(section("low", "Running low", Set::Bare, vec![Part::Buttons { buttons: low.iter().map(|i| button(i.title(), act("list").of(i.id)).icon(Icon::ShoppingCart)).collect() }])); }
        // what was just marked as out stays where it is while its Undo is on offer
        s.sections.extend(by_group(self.items.iter().filter(|i| outed(i) || if i.out() { self.settings.out } else { self.settings.have }).collect(), |i| i.out() && !outed(i), row)); s
    }
    fn stocked(&self, i: &Item) -> Line {
        let undo = self.outed.iter().any(|o| o.0 == i.id); let t = i.title(); let out = i.out() && !undo;
        let mut menu = vec![item(Icon::ShoppingCart, "Add to the shopping list", act("list").of(i.id))]; if !i.out() { menu.push(item(Icon::PackageX, "Mark as out", act("out").of(i.id))); }
        menu.extend([item(Icon::Pencil, "Edit", act("item").of(i.id)), item(Icon::SlidersHorizontal, "All settings", act("itemAll").of(i.id)), item(Icon::Trash2, "Delete", delete_item(i)).bad()]);
        let note: Vec<&str> = [(i.low() && !out).then_some("running low"), i.place.as_deref().filter(|_| self.settings.show_places)].into_iter().flatten().collect();
        Line { id: format!("item {}", i.id), note: note.join(" · "), icon: i.essential.then_some(Icon::Pin), dim: out, act: Some(act("item").of(i.id)), amount: Some(amount(i.qty, i.unit(), if i.step > 0.0 { i.step } else { 1.0 }, &t, "qty", i.id, 0.0)), menu,
            keys: vec![if undo { key(Icon::Undo2, format!("Undo: {t} is not out"), act("unout").of(i.id)).lit(true) } else { key(Icon::PackageX, format!("Mark {t} as out"), act("out").of(i.id)).when(!out) }, key(Icon::ShoppingCart, format!("Add {t} to the list"), act("list").of(i.id)).lit(self.listed(i.id))], title: t, ..Line::default() }
    }

    // ---------- recipes ----------
    fn recipes_page(&self) -> Screen {
        let typed = self.typed().to_lowercase(); let words: Vec<&str> = typed.split_whitespace().collect();
        let mut s = Screen { title: "Recipes".into(), find: self.find_box("Search recipes"), tools: vec![menu_key(Icon::Plus, "Add a recipe", vec![item(Icon::Link2, "Import from a link or text", act("import")), item(Icon::Pencil, "Write one", act("write"))])], sections: self.state(Topic::Recipes), ..Screen::default() };
        if !self.groups.is_empty() { s.sections.push(bare("groups", vec![Part::Choices { options: self.groups.iter().map(|g| Choice { id: g.id.to_string(), label: format!("{} {}", g.name, g.count), group: String::new() }).collect(), on: self.group.iter().map(i64::to_string).collect(), act: act("group"), set: Spread::Chips }])); }
        // what the phone knows is shown at once: titles and tags of all, ingredients of those opened here; the server knows the rest
        let hit = |r: &Summary| (!typed.is_empty() && self.found.0 == self.typed() && self.found.1.contains(&r.id)) || words.iter().all(|w| r.title.to_lowercase().contains(w) || r.tags.iter().any(|t| t.contains(w)) || self.recipe(r.id).is_some_and(|o| o.description.to_lowercase().contains(w) || o.ingredients.iter().any(|i| i.name.to_lowercase().contains(w))));
        let some: Vec<Part> = self.recipes.iter().filter(|r| self.group.is_none_or(|g| r.group_ids.contains(&g)) && hit(r)).map(|r| self.tile(r)).collect();
        if !some.is_empty() { s.sections.push(section("recipes", "", Set::Grid, some)); }
        else if self.known.contains(&Topic::Recipes) { s.sections.push(bare("none", vec![blank(Icon::BookOpen, if self.recipes.is_empty() { "No recipes yet. Import one from a website, or write it yourself." } else { "Nothing matches that." })])); }
        s
    }
    fn picture(&self, u: &Option<String>) -> String { match u.as_deref() { Some(u) if u.starts_with("/images/") => format!("{}{u}", self.server.as_ref().map_or("", |s| &s.url)), u => u.unwrap_or("").into() } }
    fn tile(&self, r: &Summary) -> Part {
        let note: Vec<String> = [r.total_minutes.filter(|m| *m > 0.0).map(minutes), r.servings.filter(|n| *n > 0.0).map(|n| format!("serves {n}"))].into_iter().flatten().collect();
        Part::Tile { id: format!("recipe {}", r.id), title: r.title.clone(), note: note.join(" · "), picture: self.picture(&r.image_url), act: act("recipe").of(r.id), menu: vec![item(Icon::ShoppingCart, "Add what it needs to the list", act("needs").of(r.id)), item(Icon::FolderPlus, "Groups", act("groups").of(r.id)), item(Icon::Trash2, "Delete", delete_recipe(r.id, &r.title)).bad()] }
    }
    /// "4 servings", or "1½× batch" for a recipe that does not say how many it serves.
    fn servings_of(&self, r: &Recipe) -> Amount {
        let known = r.servings.is_some_and(|s| s > 0.0); let n = r.servings.filter(|s| *s > 0.0).unwrap_or(1.0) * self.factor(r); let step = if known { 1.0 } else { 0.5 };
        Amount { unit: if !known { "× batch".into() } else if n == 1.0 { "serving".into() } else { "servings".into() }, ..amount(n, None, step, "servings", "servings", r.id, step) }
    }
    fn ingredients(&self, r: &Recipe) -> Vec<Part> {
        let (f, mut out, mut head) = (self.factor(r), vec![], &None);
        for (n, i) in r.ingredients.iter().enumerate() {
            if i.section != *head { head = &i.section; if let Some(h) = head { out.push(text(Tone::Title, h)); } }
            let it = i.item_id.and_then(|id| self.item(id)); let on = self.ticked.contains(&(r.id, n)); let plain = i.quantity.is_none();
            out.push(Line { id: format!("line {n}"), lead: if self.settings.show_quantities { display_amount(i, f, self.settings.unit_mode, it.and_then(|x| x.grams_per_cup)).0 } else { String::new() }, title: if plain { i.raw.clone() } else { i.name.clone() }, note: if plain { String::new() } else { i.note.clone().unwrap_or_default() }, value: if it.is_some_and(Item::out) { "out".into() } else { String::new() }, mark: if it.is_some_and(Item::out) { Mark::Bad } else { Mark::None }, ticked: Some(on), dim: on, long: true, act: Some(act("tick").of(json!([r.id, n]))), ..Line::default() }.into());
        }
        out
    }
    /// A step: its ingredients stand out, and each time in it starts a timer.
    fn spans(&self, r: &Recipe, step: &str) -> Vec<Span> {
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
        let Some(r) = self.recipe(id) else { let t = self.recipes.iter().find(|r| r.id == id); return Screen { title: t.map(|t| t.title.clone()).unwrap_or_default(), sections: match &self.trouble { Some(w) => vec![bare("trouble", vec![text(Tone::Warn, w)])], None => vec![bare("busy", vec![Part::Busy { text: "Loading…".into() }])] }, ..Screen::default() } };
        let f = self.factor(r); let s = &self.settings; let mut menu = vec![item(Icon::Pencil, "Edit", act("write").of(id)), item(Icon::FolderPlus, "Groups", act("groups").of(id))];
        if let Some(u) = &r.source_url { menu.push(item(Icon::ExternalLink, format!("Open {}", r.source_name.as_deref().unwrap_or("the source")), act("open").of(u.as_str()))); }
        menu.push(choice("Amounts in the steps", s.step_quantities, act("set").of("steps")).apart()); menu.push(item(Icon::Trash2, "Delete", delete_recipe(id, &r.title)).bad().apart());
        let mut top = vec![]; if r.image_url.is_some() { top.push(Part::Picture { url: self.picture(&r.image_url) }); }
        top.push(text(Tone::Big, &r.title));
        let time = |m: Option<f64>| m.filter(|m| *m > 0.0); let (p, c) = (time(r.prep_minutes), time(r.cook_minutes));
        let total = time(r.total_minutes).or((p.is_some() || c.is_some()).then(|| p.unwrap_or(0.0) + c.unwrap_or(0.0))).map(|t| format!("{}{}", minutes(t), p.zip(c).map(|(p, c)| format!(" (prep {}, cook {})", minutes(p), minutes(c))).unwrap_or_default()));
        let facts: Vec<String> = total.into_iter().chain(r.source_name.clone()).chain((!r.tags.is_empty()).then(|| r.tags.join(", "))).collect(); if !facts.is_empty() { top.push(quiet(facts.join(" · "))); }
        if !r.description.is_empty() { top.push(text(Tone::Plain, &r.description)); }
        let have = r.ingredients.iter().filter(|i| i.item_id.and_then(|x| self.item(x)).is_some_and(|x| !x.out())).count(); let mut ings = vec![];
        if !r.ingredients.is_empty() {
            if s.show_quantities { ings.push(number(&format!("Have {have} of {}", r.ingredients.len()), "", self.servings_of(r))); }
            let modes = UnitMode::ALL.iter().map(|m| (m.1, m.2)).chain([("off", "Hide amounts")]); ings.push(pick("Amounts", options(modes), if s.show_quantities { UnitMode::ALL.iter().find(|m| m.0 == s.unit_mode).unwrap().1 } else { "off" }, act("amounts")));
            let stuck = unscalable_lines(&r.ingredients); if f != 1.0 && s.show_quantities && !stuck.is_empty() { ings.push(text(Tone::Warn, format!("{} could not be read, so {} as written: {}", if stuck.len() == 1 { "The amount in this line" } else { "The amounts in these lines" }, if stuck.len() == 1 { "it stays" } else { "they stay" }, stuck.join("; ")))); }
            ings.extend(self.ingredients(r));
        } else { ings.push(quiet("No ingredients.")); }
        let steps: Vec<Part> = if r.steps.is_empty() { vec![quiet("No method written down.")] } else { r.steps.iter().enumerate().map(|(n, x)| Part::Step { number: n + 1, spans: self.spans(r, x), done: false, now: false, act: None }).collect() };
        let mut sections = vec![bare("top", top), card("ingredients", "Ingredients", ings), card("method", "Method", steps)]; if !r.notes.is_empty() { sections.push(card("notes", "Notes", vec![text(Tone::Plain, &r.notes)])); }
        let needed = r.ingredients.iter().filter(|i| stock::status(i, f, i.item_id.and_then(|x| self.item(x))).state != stock::State::Enough).count();
        // its title stands large on the page itself
        Screen { sections, tools: vec![key(Icon::ChefHat, "Cook it", act("cook").of(id)).when(!r.steps.is_empty() || !r.ingredients.is_empty()), menu_key(Icon::Ellipsis, "More", menu)],
            foot: vec![button(if needed > 0 { format!("Add {needed} to the list") } else { "You have everything".into() }, act("needs").of(id)).strong().icon(Icon::ShoppingCart).when(needed > 0), button("I cooked this", act("cooked").of(id)).icon(Icon::ChefHat)], ..Screen::default() }
    }
    /// The recipe for somebody at the stove: large, one step at a time, and the screen stays on.
    fn cooking(&self, id: i64) -> Screen {
        let Some(r) = self.recipe(id) else { return Screen::default() }; let c = &self.cook; let last = r.steps.len().saturating_sub(1); let mut sections = vec![];
        if !r.ingredients.is_empty() { let mut p = vec![]; if self.settings.show_quantities { p.push(number("Making", "", self.servings_of(r))); } p.extend(self.ingredients(r)); sections.push(card("ingredients", "Ingredients", p)); }
        sections.extend(r.steps.iter().enumerate().map(|(n, x)| section(format!("step {n}"), "", Set::Bare, vec![Part::Step { number: n + 1, spans: self.spans(r, x), done: c.done.contains(&n), now: n == c.at, act: Some(act("step").of(n)) }])));
        Screen { title: r.title.clone(), full: true, sections, look: if c.at > 0 { format!("step {}", c.at) } else { String::new() },
            foot: if last > 0 { vec![button("Back", act("turn").of(-1)).when(c.at > 0), Button { act: None, tone: Tone::Quiet, ..button(format!("Step {} of {}", c.at + 1, last + 1), act("")) }, button("Next", act("turn").of(1)).strong().when(c.at < last)] } else { vec![] }, ..Screen::default() }
    }

    // ---------- writing and importing ----------
    fn form_page(&self, title: &str) -> Screen {
        let mut s = Screen { title: title.into(), ..Screen::default() }; let busy = !self.busy.is_empty();
        if !self.wrong.is_empty() { s.sections.push(bare("wrong", vec![text(Tone::Bad, &self.wrong)])); }
        if busy { s.sections.push(bare("busy", vec![Part::Busy { text: self.busy.clone() }])); }
        let Some(d) = &self.draft else {
            s.sections.push(card("from", "", vec![field("url", "Link to a recipe", "", Typing::Address), quiet("Most recipe websites, Osta share links and Instagram posts. You can check and change everything before it is saved.")]));
            s.sections.push(card("paste", "Or paste the text", vec![area("caption", "Caption or recipe", "", 5), area("comment", "Comment with the recipe, if there is one", "", 2)])); s.foot = vec![button("Read it", act("fetch")).strong().when(!busy)]; return s;
        };
        let r = &d.recipe; let num = |n: Option<f64>| n.map(|n| n.to_string()).unwrap_or_default();
        for w in &d.warnings { s.sections.push(bare("warning", vec![text(Tone::Warn, w)])); }
        if let Some(a) = &d.alternative { s.sections.push(bare("instead", vec![button(format!("Import from {} instead", a.label), act("fetch").of(a.url.as_str())).when(!busy).part()])); }
        let mut top = vec![]; if d.picture.is_some() { top.push(Part::Picture { url: self.picture(&d.picture) }); }
        top.push(Part::Buttons { buttons: [Some(button(if d.picture.is_some() { "Another photo" } else { "Add a photo" }, act("photo")).icon(Icon::Camera).when(!busy)), d.picture.is_some().then(|| button("No photo", act("noPhoto")))].into_iter().flatten().collect() });
        top.extend([field("title", "Title", &r.title, Typing::Title), area("description", "Description", &r.description, 2), field("servings", "Servings", num(r.servings), Typing::Number), field("prep", "Preparation, in minutes", num(r.prep_minutes), Typing::Number), field("cook", "Cooking, in minutes", num(r.cook_minutes), Typing::Number)]);
        s.sections.push(card("top", "", top));
        s.sections.push(card("ingredients", "Ingredients", vec![area("ingredients", "One on each line", ingredients_to_block(&r.ingredients), 8), quiet("A line that starts with # is a heading.")]));
        s.sections.push(card("steps", "Method", vec![area("steps", "One step on each line", r.steps.join("\n"), 8)]));
        s.sections.push(card("rest", "", vec![area("notes", "Notes", &r.notes, 2), field("tags", "Tags, with commas between them", r.tags.join(", "), Typing::Words), field("sourceName", "Where it is from", r.source_name.clone().unwrap_or_default(), Typing::Title), field("sourceUrl", "Its address", r.source_url.clone().unwrap_or_default(), Typing::Address)]));
        if !r.ingredients.is_empty() { s.sections.push(card("links", "What it is in your pantry", self.linking(d))); }
        s.foot = vec![button(if r.id > 0 { "Save changes" } else { "Save recipe" }, act("saveRecipe")).strong().when(!busy)]; s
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
        let wrong = || (!self.wrong.is_empty()).then(|| text(Tone::Bad, &self.wrong)); let link = |icon, title: &str, note: String, a| Part::Link { title: title.into(), note, icon, act: a };
        let (title, parts, foot): (String, Vec<Part>, Vec<Button>) = match s {
            Sheet::Plenty { item, .. } => { let i = self.item(*item)?; let have = format_stock(i.qty, i.unit()); (format!("Add {}?", i.title()), vec![text(Tone::Plain, format!("You have {have} in the pantry.")), link(Icon::PackagePlus, "I'm getting more", format!("What you buy is added to the {have}."), act("plenty").of("more")), link(Icon::PackageMinus, "I'm out of it", "The pantry goes to none now, then what you buy is added.".into(), act("plenty").of("out")), link(Icon::Equal, "Don't change the count", "Buying it leaves the pantry as it is.".into(), act("plenty").of("keep"))], vec![]) }
            Sheet::Item(f) => { let i = self.item(f.id)?; let mut p: Vec<Part> = wrong().into_iter().collect(); p.extend(self.item_form_parts(f, i)); (i.title(), p, vec![button("Delete", delete_item(i)).bad(), button("Save", act("saveItem")).strong()]) }
            Sheet::Cooked(u) => {
                let mut p = vec![text(Tone::Plain, "How much is there now? It starts at what you had, minus what the recipe uses.")]; let n = u.iter().filter(|x| x.left != x.had).count();
                p.extend(u.iter().filter_map(|x| { let i = self.item(x.item)?; let t = i.title(); Some(number(&t, &format!("had {} · uses {}", pretty_stock(x.had, i.unit()), pretty_stock(x.need, i.unit())), amount(x.left, i.unit(), fine_step(i.unit()), &format!("{t} left"), "left", x.item, 0.0))) }));
                if u.is_empty() { p = vec![quiet("None of its ingredients are counted in your pantry, so there is nothing to take off.")]; }
                ("I cooked this".into(), p, if u.is_empty() { vec![] } else { vec![button(if n > 0 { format!("Update {n} in the pantry") } else { "Nothing to change".into() }, act("saveCooked")).strong().when(n > 0)] })
            }
            Sheet::After { used, low } => {
                let mut p = vec![text(Tone::Plain, format!("Updated {} in the pantry.", count(used.len(), "thing")))]; let low: Vec<&Item> = low.iter().filter(|i| !self.listed(**i)).filter_map(|i| self.item(*i)).collect();
                if !low.is_empty() { p.push(text(Tone::Title, "Running low now")); p.push(Part::Buttons { buttons: low.iter().map(|i| button(i.title(), act("list").of(i.id)).icon(Icon::ShoppingCart)).collect() }); }
                ("Done".into(), p, vec![button("Undo", act("restock").of(json!(used.iter().map(|u| (u.0, -u.1)).collect::<Vec<_>>()))), button("Close", act("close")).strong()])
            }
            Sheet::Groups(id) => {
                let r = self.recipes.iter().find(|r| r.id == *id)?; let mut p: Vec<Part> = self.groups.iter().map(|g| { let on = r.group_ids.contains(&g.id); Line { id: format!("group {}", g.id), title: g.name.clone(), note: count(g.count as usize, "recipe"), ticked: Some(on), act: Some(act("inGroup").of(json!([id, g.id]))), keys: vec![key(Icon::Trash2, format!("Delete the group {}", g.name), act("deleteGroup").of(g.id).after(format!("Delete the group “{}”?", g.name), "Its recipes stay.", "Delete"))], ..Line::default() }.into() }).collect();
                p.push(field("group", "New group", "", Typing::Title)); p.push(button("Make it", act("newGroup")).part()); ("Groups".into(), p, vec![])
            }
            Sheet::Connect(s) => ("Connect this phone?".into(), vec![text(Tone::Plain, format!("It will connect to {}{}. Only say yes if you made this code yourself.", s.url, if s.access.is_some() { ", with a Cloudflare Access service token" } else { "" }))].into_iter().chain((self.server.is_some()).then(|| quiet("It replaces the connection this phone has now."))).collect(), vec![button("Connect", act("connect")).strong()]),
            Sheet::Pairing(None) => {
                let s = self.server.as_ref()?; let mut p: Vec<Part> = wrong().into_iter().collect(); if !self.busy.is_empty() { p.push(Part::Busy { text: self.busy.clone() }); }
                p.extend([field("address", "Address the other device should use", &s.url, Typing::Address), quiet("Use the one that works from where that device will be."), field("device", "What to call it", "", Typing::Title)]); ("Pair another device".into(), p, vec![button("Make a code", act("makeCode")).strong()])
            }
            Sheet::Pairing(Some(c)) => ("Pair another device".into(), vec![Part::Code { text: c.clone(), label: "Pairing code".into() }, quiet("Scan it on the other device, or paste the code there."), text(Tone::Warn, "The code is a password: whoever has it can read and change your pantry. It is shown once.")], vec![button("Copy the code", act("copy").of(c.as_str())).icon(Icon::Copy)]),
            Sheet::Shop(id) => { let s = self.shops.iter().find(|s| s.id == *id)?; let o = group_order(&s.order); let last = o.len() - 1;
                (s.name.clone(), std::iter::once(quiet("The order you walk past things. The shopping list follows it when this store is chosen.")).chain(o.iter().enumerate().map(|(n, g)| Line { id: (*g).into(), title: (*g).into(), keys: vec![key(Icon::ArrowUp, format!("{g} earlier"), act("walk").of(json!([id, n, -1]))).when(n > 0), key(Icon::ArrowDown, format!("{g} later"), act("walk").of(json!([id, n, 1]))).when(n < last)], ..Line::default() }.into())).collect(), vec![button("Delete", act("deleteShop").of(*id).after(format!("Delete “{}”?", s.name), "", "Delete")).bad(), button("Done", act("close")).strong()]) }
        };
        Some(turbo_screens::Sheet { key: format!("sheet {}", self.sheets), title, parts, foot, close: act("close") })
    }
    fn item_form_parts(&self, f: &ItemForm, i: &Item) -> Vec<Part> {
        const EACH: &[(&str, &str)] = &[("", "each"), ("bag", "bags"), ("bottle", "bottles"), ("box", "boxes"), ("can", "cans"), ("jar", "jars"), ("packet", "packets"), ("bunch", "bunches"), ("clove", "cloves"), ("slice", "slices"), ("piece", "pieces")];
        const WEIGHT: &[(&str, &str)] = &[("g", "grams"), ("kg", "kilograms"), ("ml", "millilitres"), ("l", "litres")];
        let u = f.unit.as_deref(); let big = matches!(u, Some("kg" | "l")); let form = |w: &str| act("form").of(json!([w])); let units = if f.mode == CountMode::Amount { EACH } else { WEIGHT };
        let mut o = options(units.iter().copied()); if !units.iter().any(|x| x.0 == u.unwrap_or("")) { o.push(Choice { id: u.unwrap_or("").into(), label: u.unwrap_or("").into(), group: String::new() }); }
        let mut p = vec![field("name", "Name", i.title(), Typing::Title), text(Tone::Title, "How is it counted?"), Part::Choices { options: options(CountMode::ALL.iter().map(|m| (m.1, m.2))), on: vec![f.mode.id().into()], act: form("mode"), set: Spread::Pill }, pick("Measured in", o, u.unwrap_or(""), form("unit"))];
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
        let mut s = Screen { title: "Settings".into(), parts_of: options(PAGES.iter().copied()), at: at.into(), go: Some(act("page")), ..Screen::default() };
        s.sections = match at {
            "items" => { s.find = self.find_box("Search items"); let q = self.typed(); let mut some: Vec<&Item> = if q.is_empty() { self.items.iter().collect() } else { search_items(&self.items, q, 60) }; if q.is_empty() { some.sort_by(|a, b| sort_names(&a.name, &b.name)); }
                if some.is_empty() { vec![bare("none", vec![blank(Icon::Package, if self.items.is_empty() { "No items yet. Add some in the pantry or the shopping list." } else { "Nothing matches that." })])] } else { vec![section("items", "", Set::Lines, some.into_iter().map(|i| Line { id: format!("item {}", i.id), title: i.title(), note: i.category.clone(), value: held(i), act: Some(act("itemAll").of(i.id)), ..Line::default() }.into()).collect())] } }
            "duplicates" => self.duplicates(),
            "stores" => { let mut v = vec![]; if !self.shops.is_empty() { v.push(section("stores", "", Set::Lines, self.shops.iter().map(|s| Line { id: format!("shop {}", s.id), icon: Some(Icon::Store), title: s.name.clone(), act: Some(act("shop").of(s.id)), ..Line::default() }.into()).collect())); }
                v.push(card(&format!("new store {}", self.drafts), "Add a store", vec![quiet("Each store has its own order, so that the list follows the way you walk."), field("shop", "Name", "", Typing::Title), button("Add it", act("newShop")).part()])); v }
            "server" => self.server_page(),
            _ => vec![card("look", "Appearance", vec![Part::Appearance { act: "look".into(), search: "Find or add".into(), add: "Add".into(), title: "Pantry".into(), lines: [("Plain Flour", "2 kg"), ("Eggs", "6"), ("Milk", "out")].map(|(a, b)| (a.into(), b.into())).to_vec(), menu: ["Edit", "Mark as out", "Delete"].map(Into::into).to_vec() }]),
                card("lists", "Pantry and cooking", vec![switch("Show where things are kept", "", self.settings.show_places, "places"), switch("Sound when a timer is done", "", self.settings.timer_sound, "sound")])],
        }; s
    }
    fn duplicates(&self) -> Vec<Section> {
        if self.pairs.is_empty() { return vec![bare("none", vec![if self.known.contains(&Topic::Pairs) { blank(Icon::Check, "No likely duplicates. New ones show up here as items are added.") } else { Part::Busy { text: "Looking…".into() } }])]; }
        std::iter::once(bare("about", vec![quiet("Items that could be the same thing. Nothing is merged unless you say so.")])).chain(self.pairs.iter().map(|p| {
            let keep = |a: &Item, b: &Item| button(format!("Keep {}", a.title()), act("merge").of(json!([b.id, a.id])).after(format!("Merge {} into {}?", b.title(), a.title()), "The stock is added together, and the list and recipes follow. The other name stays as another way to write it.", "Merge"));
            card(&format!("pair {} {}", p.a.id, p.b.id), if p.reason == "spelling" { "Almost the same spelling" } else { "One name is part of the other" }, vec![Line { id: "a".into(), title: p.a.title(), value: held(&p.a), ..Line::default() }.into(), Line { id: "b".into(), title: p.b.title(), value: held(&p.b), ..Line::default() }.into(), Part::Buttons { buttons: vec![keep(&p.a, &p.b), keep(&p.b, &p.a), button("Different things", act("different").of(json!([p.a.id, p.b.id])))] }])
        })).collect()
    }
    fn server_page(&self) -> Vec<Section> {
        let Some(s) = &self.server else { return vec![] }; let mut v = vec![];
        if let Some(w) = &self.trouble { v.push(bare("trouble", vec![text(Tone::Warn, w)])); }
        v.push(card("server", "Connected", vec![Line { id: "server".into(), icon: Some(Icon::Link2), title: s.url.clone(), long: true, note: if s.access.is_some() { "with a Cloudflare Access service token".into() } else { String::new() }, ..Line::default() }.into(), field("me", "Your name here", &self.user, Typing::Title), Part::Buttons { buttons: vec![button("Save the name", act("rename")), button("Disconnect", act("disconnect").after("Disconnect this phone?".into(), "What is on the server stays there. To connect again you need a pairing code.", "Disconnect")).bad()] }]));
        v.push(card("alerts", "Notifications", vec![switch("When someone else changes the list", "Works while Android keeps the app running in the background.", self.settings.notify, "notify")]));
        let mut d: Vec<Part> = self.devices.iter().map(|d| Line { id: format!("device {}", d.id), icon: Some(Icon::Smartphone), title: if d.label.is_empty() { "Paired device".into() } else { d.label.clone() }, note: d.last_used.as_deref().and_then(|t| self.day(t)).map_or("Not used yet".into(), |t| format!("Last used {t}")), keys: vec![key(Icon::Trash2, format!("Remove {}", d.label), act("removeDevice").of(d.id).after(format!("Remove {}?", d.label), "It can no longer use this pantry. If it is this phone, you have to pair again.", "Remove"))], ..Line::default() }.into()).collect();
        d.push(button("Pair another device", act("pairing")).icon(Icon::Smartphone).part()); v.push(card("devices", "Paired devices", d)); v
    }
    fn connecting(&self) -> Screen {
        let mut v = vec![]; if !self.wrong.is_empty() { v.push(bare("wrong", vec![text(Tone::Bad, &self.wrong)])); } if !self.busy.is_empty() { v.push(bare("busy", vec![Part::Busy { text: self.busy.clone() }])); }
        let ok = self.busy.is_empty();
        if self.old { v.push(card("old", "Update your server", vec![text(Tone::Plain, "In TurboPantry in your browser: Settings > Server > Update server. Then make a new code."), quiet("If that button is missing or fails, run this on the machine TurboPantry is on:"), text(Tone::Plain, UPDATE), button("Copy the command", act("copy").of(UPDATE)).icon(Icon::Copy).part()])); }
        v.push(card("code", "Pair with a code", vec![quiet("In TurboPantry in your browser, open Settings > Server > Pair a device and make a code."), Part::Buttons { buttons: vec![button("Scan it", act("scan")).strong().icon(Icon::ScanLine).when(ok)] }, field("code", "Or paste the code", "", Typing::Code), button("Pair", act("pair")).when(ok).part()]));
        v.push(card("token", "Or sign in with a token", vec![field("address", "Server address", "", Typing::Address), field("token", "Access token", "", Typing::Secret), field("accessId", "Cloudflare Access client ID, if it has one", "", Typing::Code), field("accessSecret", "Cloudflare Access client secret", "", Typing::Secret), button("Sign in", act("signIn")).when(ok).part()]));
        Screen { title: "TurboPantry".into(), sections: v, ..Screen::default() }
    }
    /// "2026-12-25T04:00:00Z" is "25 Dec 2026" where the phone is.
    fn day(&self, iso: &str) -> Option<String> {
        let n = |a: usize, b: usize| iso.get(a..b)?.parse::<i64>().ok(); let (y, m, d, h, min) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13).unwrap_or(0), n(14, 16).unwrap_or(0));
        // days since 1970 and back (Howard Hinnant's civil calendar)
        let yy = if m <= 2 { y - 1 } else { y }; let era = yy.div_euclid(400); let yoe = yy - era * 400; let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let z = days + (h * 60 + min + round(self.offset) as i64).div_euclid(1440); let era = z.div_euclid(146_097); let doe = z - era * 146_097; let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let m = if mp < 10 { mp + 3 } else { mp - 9 };
        Some(format!("{} {} {}", doy - (153 * mp + 2) / 5 + 1, ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].get(m as usize - 1)?, yoe + era * 400 + i64::from(m <= 2)))
    }
}
fn switch(label: &str, note: &str, on: bool, what: &str) -> Part { Part::Switch { label: label.into(), note: note.into(), on, act: act("set").of(what) } }
fn delete_item(i: &Item) -> Act { act("deleteItem").of(i.id).after(format!("Delete “{}”?", i.title()), "Recipes keep their wording but lose the link.", "Delete") }
fn delete_recipe(id: i64, title: &str) -> Act { act("deleteRecipe").of(id).after(format!("Delete “{title}”?"), "This cannot be undone.", "Delete") }
/// One card for each shop group, by name; what `last` says goes to the end of its group.
fn by_group(items: Vec<&Item>, last: impl Fn(&Item) -> bool, line: impl Fn(&Item) -> Line) -> Vec<Section> {
    let mut out = vec![];
    for g in groups() { let mut mine: Vec<&Item> = items.iter().copied().filter(|i| i.category == g || (g == "Other" && !groups().any(|x| x == i.category))).collect(); if mine.is_empty() { continue; } mine.sort_by(|a, b| last(a).cmp(&last(b)).then_with(|| sort_names(&a.name, &b.name))); out.push(section(g, g, Set::Lines, mine.into_iter().map(|i| line(i).into()).collect())); }
    out
}
