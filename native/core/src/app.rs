//! The app's state and what using it does. It never touches the network, the disk or the clock: the host says what happened and what time it is, and does the deeds it
//! is given. What is on the screen is in screens.rs.
//!
//! A change shows at once and is sent. While one is on its way, older answers about the same thing are not listened to; when the last one is through, the truth is
//! fetched. When one fails, exactly that change is taken back.
use crate::amounts::{self, format_stock, parse_ingredient_block, parse_quantity, Ingredient, UnitMode};
use crate::items::{self, default_amount, parse_quick_add, search_items, suggest_item_unit, title_case, unit_for_mode, CountMode, Item};
use crate::links::{self, Choice};
use crate::model::*;
use crate::stock::{self, Used};
use crate::text::{round_to, trim};
use crate::words::{self, decode_pair_code, encode_pair_code, spoken, Access, Server};
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use strum::VariantNames;
use turbo_screens::{act, Act};

/// What only the host can do. Written into Kotlin by a test, so that none is forgotten.
#[derive(Clone, Copy, Debug, serde::Serialize, VariantNames)]
#[serde(rename_all = "camelCase")]
#[strum(serialize_all = "camelCase")]
pub enum Deed {
    /// Send it (`id, method, url, headers, body`) and give the answer to `answer`. `turn`: after the ones before it; the others may overtake each other.
    Request,
    /// Hold the live stream of this address open (`url, headers`), and only this one.
    Listen,
    Hush,
    /// Write `value` down under `key`, or forget it when it is null.
    Keep,
    /// A short message; `undo` is an action.
    Say,
    Open,
    Copy,
    /// Read a square code with the camera and give its text to `link`.
    Scan,
    /// Let the person choose a picture, send it to `url` and give the answer to `answer`.
    Photo,
    /// A timer is running that rings `at` this time, also when the app is not open; none when `at` is missing.
    Alarm,
    Ring,
    /// Ask Android whether notifications are allowed.
    AskNotify,
    Notify,
    /// Nothing is left to go back to.
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Topic { Status, Items, List, Recipes, Groups, Shops, Recipe(i64), Devices, Pairs }
impl Topic {
    fn path(self) -> String { match self { Topic::Status => "/api/status".into(), Topic::Items => "/api/items".into(), Topic::List => "/api/list".into(), Topic::Recipes => "/api/recipes".into(), Topic::Groups => "/api/recipe-groups".into(), Topic::Shops => "/api/stores".into(), Topic::Recipe(id) => format!("/api/recipes/{id}"), Topic::Devices => "/api/devices".into(), Topic::Pairs => "/api/items/duplicates".into() } }
}
/// How to take a change back that did not get through.
enum Back { Nothing, Stock(Vec<(i64, f64)>), Line(Entry, usize), Qty(i64, Option<f64>) }
/// What a good answer leads to.
enum Then { Nothing, Say(String), Undoable(String, Act), Load, Bought(Entry), FromRecipe, Cooked, Created, Saved, Photo, Import, Linked(usize), Learned, Code(String), Knock(Server), Connect(Server), Close, Found(String) }
struct Job { topics: Vec<Topic>, load: bool, back: Back, then: Then }

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Place { Recipe(i64), Cook(i64), Import, Edit(Option<i64>) }
#[derive(Clone, Debug)]
pub(crate) struct ItemForm { pub id: i64, pub mode: CountMode, pub unit: Option<String>, pub step: f64, pub usual: f64, pub min: f64, pub category: String, pub place: Option<String>, pub essential: bool, pub aliases: Vec<String>, pub more: bool }
#[derive(Clone, Debug)]
pub(crate) enum Sheet { Plenty { item: i64, qty: Option<f64>, unit: Option<String> }, Item(ItemForm), Cooked(Vec<Used>), After { used: Vec<(i64, f64)>, low: Vec<i64> }, Groups(i64), Connect(Server), Pairing(Option<String>), Shop(i64) }
#[derive(Clone, Debug)]
pub(crate) struct Timer { pub id: u64, pub label: String, pub ends: Option<f64>, pub left: f64, pub rang: bool }
/// A recipe being written, changed or imported. `choices` go with `recipe.ingredients`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Draft { pub recipe: Recipe, pub choices: Vec<Choice>, pub warnings: Vec<String>, pub alternative: Option<Alternative>, pub picture: Option<String> }
#[derive(Default)]
pub(crate) struct Cook { pub at: usize, pub done: BTreeSet<usize> }

#[derive(Default)]
pub struct Core {
    pub(crate) now: f64, pub(crate) offset: f64,
    pub(crate) server: Option<Server>, pub(crate) user: String, pub(crate) settings: Settings, pub(crate) look: Map<String, Value>,
    pub(crate) items: Vec<Item>, pub(crate) list: Vec<Entry>, pub(crate) recipes: Vec<Summary>, pub(crate) groups: Vec<Group>, pub(crate) shops: Vec<Shop>, pub(crate) opened: Vec<Recipe>, pub(crate) devices: Vec<Device>, pub(crate) pairs: Vec<Pair>,
    pub(crate) known: BTreeSet<Topic>, pub(crate) trouble: Option<String>,
    jobs: BTreeMap<u64, Job>, next: u64, again: BTreeSet<Topic>, deeds: Vec<Value>, alert: Option<String>,
    // ---- what is open
    pub(crate) stack: Vec<Place>, pub(crate) sheet: Option<Sheet>, pub(crate) sheets: u64, pub(crate) find: BTreeMap<String, (String, u32)>, pub(crate) browse: bool, pub(crate) group: Option<i64>, pub(crate) page: String,
    /// What the server found for the words typed: it also looks at ingredients of recipes this phone never opened.
    pub(crate) found: (String, Vec<i64>), pub(crate) outed: Vec<(i64, f64, f64)>, pub(crate) servings: BTreeMap<i64, f64>, pub(crate) ticked: BTreeSet<(i64, usize)>, pub(crate) cook: Cook, pub(crate) timers: Vec<Timer>, pub(crate) draft: Option<Draft>, pub(crate) drafts: u64, pub(crate) busy: String, pub(crate) wrong: String, /// The server is older than this app can use.
    pub(crate) old: bool,
    /// A recipe on its way out: items still to make, then the recipe itself.
    saving: Option<(Recipe, Vec<Choice>)>,
}
const RECENT: usize = 40;
const UNDO_MS: f64 = 10_000.0;

impl Core {
    /// One question or event. Everything but `screen` answers with deeds.
    pub fn call(&mut self, name: &str, args: &str) -> String {
        let a: Value = serde_json::from_str(args).unwrap_or_default();
        if let Some(n) = a["now"].as_f64() { self.now = n; }
        if let Some(o) = a["offset"].as_f64() { self.offset = o; }
        match name {
            "screen" => return serde_json::to_string(&self.window()).unwrap_or_default(),
            "start" => self.start(&a["kept"]),
            "act" => self.act(a["act"].as_str().unwrap_or(""), &a["of"], &a["value"], &a["fields"]),
            "answer" => self.answer(a["id"].as_u64().unwrap_or(0), a["status"].as_u64().unwrap_or(0), a["body"].as_str().unwrap_or("")),
            "event" => self.event(a["topic"].as_str().unwrap_or(""), a["by"].as_str(), a["seen"] == true),
            "wake" => if self.server.is_some() { self.load_all(); },
            "tick" => self.tick(),
            "link" => self.link(a["text"].as_str().unwrap_or("")),
            "back" => self.back(),
            _ => return json!({ "error": format!("no question {name}") }).to_string(),
        }
        json!({ "deeds": std::mem::take(&mut self.deeds) }).to_string()
    }

    // ---------- the server ----------
    fn start(&mut self, kept: &Value) {
        fn read<T: DeserializeOwned>(v: &Value) -> Option<T> { serde_json::from_value(v.clone()).ok() }
        self.server = read(&kept["server"]); self.settings = read(&kept["settings"]).unwrap_or_default(); self.look = read(&kept["look"]).unwrap_or_default(); self.user = read(&kept["user"]).unwrap_or_default();
        if let Some(v) = read(&kept["items"]) { self.items = v; self.known.insert(Topic::Items); }
        if let Some(v) = read(&kept["list"]) { self.list = v; self.known.insert(Topic::List); }
        if let Some(v) = read(&kept["recipes"]) { self.recipes = v; self.known.insert(Topic::Recipes); }
        self.groups = read(&kept["groups"]).unwrap_or_default(); self.shops = read(&kept["shops"]).unwrap_or_default(); self.opened = read(&kept["opened"]).unwrap_or_default();
        if self.server.is_some() { self.listen(); self.load_all(); }
    }
    fn deed(&mut self, d: Deed, mut more: Value) { more["do"] = json!(d); self.deeds.push(more); }
    fn keep(&mut self, key: &str, value: Value) { self.deed(Deed::Keep, json!({ "key": key, "value": value })); }
    fn keep_settings(&mut self) { let v = json!(self.settings); self.keep("settings", v); }
    fn say(&mut self, text: impl Into<String>) { let t: String = text.into(); self.deed(Deed::Say, json!({ "text": t })); }
    /// Where a request goes and what it carries to be let in, also past Cloudflare Access.
    fn way(s: &Server, path: &str) -> (String, Value) {
        let mut h = json!({ "Authorization": format!("Bearer {}", s.token), "Accept": "application/json" });
        if let Some(a) = &s.access { h["CF-Access-Client-Id"] = json!(a.id); h["CF-Access-Client-Secret"] = json!(a.secret); }
        (format!("{}{path}", s.url), h)
    }
    fn listen(&mut self) { if let Some(s) = &self.server { let (url, headers) = Self::way(s, "/api/events"); self.deed(Deed::Listen, json!({ "url": url, "headers": headers })); } }
    fn request(&mut self, to: &Server, method: &str, path: &str, body: Value, turn: bool, job: Job) {
        self.next += 1; let (url, headers) = Self::way(to, path);
        self.deed(Deed::Request, json!({ "id": self.next, "method": method, "url": url, "headers": headers, "body": if body.is_null() { Value::Null } else { json!(body.to_string()) }, "turn": turn }));
        self.jobs.insert(self.next, job);
    }
    fn send(&mut self, method: &str, path: &str, body: Value, topics: &[Topic], back: Back, then: Then) {
        let Some(s) = self.server.clone() else { return }; self.request(&s, method, path, body, true, Job { topics: topics.to_vec(), load: false, back, then });
    }
    fn load_all(&mut self) { for t in [Topic::List, Topic::Items, Topic::Recipes, Topic::Groups, Topic::Shops, Topic::Status] { self.load(t); } if let Some(Place::Recipe(id) | Place::Cook(id)) = self.stack.last() { self.load(Topic::Recipe(*id)); } }
    pub(crate) fn changing(&self, t: Topic) -> bool { self.jobs.values().any(|j| !j.load && j.topics.contains(&t)) }
    fn load(&mut self, t: Topic) {
        if self.changing(t) { return; } // it is fetched when that is through
        if self.jobs.values().any(|j| j.load && j.topics.contains(&t)) { self.again.insert(t); return; }
        let Some(s) = self.server.clone() else { return }; self.request(&s, "GET", &t.path(), Value::Null, false, Job { topics: vec![t], load: true, back: Back::Nothing, then: Then::Load });
    }

    fn answer(&mut self, id: u64, status: u64, body: &str) {
        let Some(job) = self.jobs.remove(&id) else { return };
        let v: Option<Value> = serde_json::from_str(body).ok(); let good = (200..300).contains(&status) && v.is_some(); let v = v.unwrap_or_default();
        if job.load {
            let t = job.topics[0]; let once_more = self.again.remove(&t);
            if good { self.trouble = None; if !self.changing(t) && !once_more { self.take(t, v); } } else if status == 404 && matches!(t, Topic::Recipe(_)) { self.gone(t); } else if t != Topic::Devices && t != Topic::Pairs { self.trouble = Some(if status == 0 { AWAY.into() } else { problem(status, &v) }); }
            if once_more { self.load(t); }
            return;
        }
        if !good { if let Then::Knock(s) | Then::Connect(s) = &job.then { let s = s.clone(); return self.shut(&s, status, &v); } }
        if good { self.follow(job.then, v); } else { self.undo(job.back); self.failed(job.then, problem(status, &v)); }
        for t in job.topics { self.load(t); }
    }
    fn failed(&mut self, then: Then, why: String) {
        self.busy.clear();
        match then {
            Then::Knock(_) | Then::Connect(_) | Then::Import | Then::Saved | Then::Linked(_) | Then::Close | Then::Code(_) => { self.wrong = why; self.saving = None; }
            Then::Found(_) => {} // what the phone knows is there already
            Then::Learned => self.save_on(), // a wording that could not be remembered is no reason to lose the recipe
            _ => self.say(why),
        }
    }
    fn undo(&mut self, b: Back) {
        match b {
            Back::Nothing => {}
            Back::Stock(c) => { for (id, by) in c { self.shift(id, -by); } }
            Back::Line(e, at) => if !self.list.iter().any(|x| x.id == e.id) { let at = at.min(self.list.len()); self.list.insert(at, e); },
            Back::Qty(id, q) => if let Some(e) = self.list.iter_mut().find(|e| e.id == id) { e.qty = q; },
        }
    }
    /// What the server says now.
    fn take(&mut self, t: Topic, v: Value) {
        fn read<T: DeserializeOwned>(v: &Value, into: &mut T) -> bool { match serde_json::from_value(v.clone()) { Ok(x) => { *into = x; true } Err(_) => false } }
        let before = if t == Topic::List { std::mem::take(&mut self.list) } else { vec![] };
        let (key, ok) = match t {
            Topic::Items => ("items", read(&v, &mut self.items)), Topic::List => ("list", read(&v, &mut self.list)), Topic::Recipes => ("recipes", read(&v, &mut self.recipes)), Topic::Groups => ("groups", read(&v, &mut self.groups)), Topic::Shops => ("shops", read(&v, &mut self.shops)),
            Topic::Devices => ("", read(&v, &mut self.devices)), Topic::Pairs => ("", read(&v, &mut self.pairs)),
            Topic::Status => { self.user = v["user"].as_str().unwrap_or("").into(); let u = json!(self.user); self.keep("user", u); ("", true) }
            Topic::Recipe(_) => { let mut r = Recipe::default(); if read(&v, &mut r) { self.remember(r); } ("", true) }
        };
        if !ok { if t == Topic::List { self.list = before; } self.trouble = Some(NOT_OURS.into()); return; }
        self.known.insert(t); if !key.is_empty() { self.keep(key, v); }
        if t == Topic::List { self.tell(&before); }
    }
    fn remember(&mut self, r: Recipe) { self.opened.retain(|x| x.id != r.id); self.opened.push(r); if self.opened.len() > RECENT { self.opened.remove(0); } let v = json!(self.opened); self.keep("opened", v); }
    /// The recipe was deleted by somebody else.
    fn gone(&mut self, t: Topic) { if let Topic::Recipe(id) = t { self.opened.retain(|r| r.id != id); let n = self.stack.len(); self.stack.retain(|p| !matches!(p, Place::Recipe(x) | Place::Cook(x) | Place::Edit(Some(x)) if *x == id)); if self.stack.len() < n { self.sheet = None; self.say("That recipe is not there any more"); } let v = json!(self.opened); self.keep("opened", v); } }

    /// Something changed on another device (or this one). `seen`: somebody is looking at the app.
    fn event(&mut self, topic: &str, by: Option<&str>, seen: bool) {
        match topic {
            "open" => self.load_all(),
            "items" => { self.load(Topic::Items); if self.page == "duplicates" { self.load(Topic::Pairs); } }
            "list" => { self.alert = by.filter(|b| self.settings.notify && !seen && *b != self.user && !self.user.is_empty()).map(Into::into); self.load(Topic::List); }
            "recipes" => { self.load(Topic::Recipes); self.load(Topic::Groups); if let Some(Place::Recipe(id) | Place::Cook(id)) = self.stack.last() { self.load(Topic::Recipe(*id)); } }
            "stores" => self.load(Topic::Shops),
            _ => {}
        }
    }
    /// "Sam added Milk and Eggs", when the list changed while nobody was looking.
    fn tell(&mut self, before: &[Entry]) {
        let Some(by) = self.alert.take() else { return };
        let names = |a: &[Entry], b: &[Entry]| a.iter().filter(|e| !b.iter().any(|x| x.id == e.id)).map(|e| title_case(&e.name)).collect::<Vec<_>>();
        let say = |verb: &str, n: Vec<String>| (!n.is_empty()).then(|| format!("{verb} {}{}", n.iter().take(2).cloned().collect::<Vec<_>>().join(" and "), if n.len() > 2 { format!(" and {} more", n.len() - 2) } else { String::new() }));
        let what: Vec<String> = [say("added", names(&self.list, before)), say("took off", names(before, &self.list))].into_iter().flatten().collect();
        if !what.is_empty() { self.deed(Deed::Notify, json!({ "title": "Shopping list", "text": format!("{by} {}", what.join(", ")) })); }
    }

    // ---------- helpers ----------
    pub(crate) fn item(&self, id: i64) -> Option<&Item> { self.items.iter().find(|i| i.id == id) }
    pub(crate) fn recipe(&self, id: i64) -> Option<&Recipe> { self.opened.iter().find(|r| r.id == id) }
    /// How many times the recipe is made: by its servings, or in batches when it does not say.
    pub(crate) fn factor(&self, r: &Recipe) -> f64 { let base = r.servings.filter(|s| *s > 0.0).unwrap_or(1.0); self.servings.get(&r.id).map(|s| s / base).unwrap_or(1.0) }
    pub(crate) fn tab(&self) -> &str { if self.settings.tab.is_empty() { "recipes" } else { &self.settings.tab } }
    pub(crate) fn typed(&self) -> &str { let k = self.find_key(); self.find.get(&k).map(|f| trim(&f.0)).unwrap_or("") }
    pub(crate) fn find_key(&self) -> String { if self.tab() == "settings" { format!("settings {}", self.page) } else { self.tab().into() } }
    fn set_find(&mut self, t: &str) { let k = self.find_key(); let f = self.find.entry(k).or_default(); f.0 = t.into(); f.1 += 1; }
    fn open_sheet(&mut self, s: Sheet) { self.sheets += 1; self.sheet = Some(s); }
    fn shift(&mut self, id: i64, by: f64) { if let Some(i) = self.items.iter_mut().find(|i| i.id == id) { i.qty = round_to((i.qty + by).max(0.0), 1e6); } }
    fn adjust(&mut self, changes: Vec<(i64, f64)>, reason: &str, recipe: Option<i64>, then: Then) {
        // never more than there is, so that taking it back is exact
        let changes: Vec<(i64, f64)> = changes.into_iter().filter_map(|(id, by)| self.item(id).map(|i| (id, by.max(-i.qty)))).filter(|c| c.1 != 0.0).collect(); if changes.is_empty() { return; }
        for (id, by) in &changes { self.shift(*id, *by); }
        let body = json!({ "changes": changes.iter().map(|(i, d)| json!({ "itemId": i, "delta": d })).collect::<Vec<_>>(), "reason": reason, "recipeId": recipe });
        self.send("POST", "/api/stock/adjust", body, &[Topic::Items, Topic::List], Back::Stock(changes), then); // the list too: what cannot run out goes on it by itself
    }
    fn put_on_list(&mut self, item: i64, qty: Option<f64>, unit: Option<String>, stock: Option<&str>) {
        let Some(i) = self.item(item) else { return }; let title = i.title();
        let mut b = json!({ "itemId": item }); if let Some(q) = qty { b["qty"] = json!(q); if let Some(u) = unit { b["unit"] = json!(u); } } if let Some(s) = stock { b["stock"] = json!(s); }
        let more = match stock { Some("out") => " · pantry set to none", Some("keep") => " · pantry count stays", _ => "" };
        self.send("POST", "/api/list", b, &[Topic::List, Topic::Items], Back::Nothing, Then::Say(format!("{title} is on the list{more}")));
    }
    /// Asks first when there is plenty of it.
    fn add(&mut self, item: i64, qty: Option<f64>, unit: Option<String>) { let Some(i) = self.item(item) else { return }; if stock::plenty(i) { self.open_sheet(Sheet::Plenty { item, qty, unit }); } else { self.put_on_list(item, qty, unit, None); } }

    // ---------- time ----------
    fn tick(&mut self) {
        let now = self.now; self.outed.retain(|o| o.2 > now);
        let rung: Vec<String> = self.timers.iter_mut().filter(|t| !t.rang && t.ends.is_some_and(|e| e <= now)).map(|t| { t.rang = true; t.label.clone() }).collect();
        if !rung.is_empty() { for l in rung { let sound = self.settings.timer_sound; self.deed(Deed::Ring, json!({ "text": format!("Timer done: {l}"), "sound": sound })); } self.alarm(); }
    }
    fn alarm(&mut self) { let first = self.timers.iter().filter(|t| !t.rang).filter_map(|t| t.ends.map(|e| (e, t.label.clone()))).min_by(|a, b| a.0.total_cmp(&b.0)); let sound = self.settings.timer_sound; self.deed(Deed::Alarm, match first { Some((at, l)) => json!({ "at": at, "text": format!("Timer done: {l}"), "sound": sound }), None => json!({}) }); }
    /// When the screen has to be asked for again by itself.
    pub(crate) fn wait(&self) -> Option<f64> { self.outed.iter().map(|o| o.2).chain(self.timers.iter().filter(|t| !t.rang).filter_map(|t| t.ends.map(|e| self.now + (e - self.now).max(1.0) % 1000.0 + 1.0))).min_by(f64::total_cmp) }

    // ---------- going about ----------
    fn back(&mut self) {
        if self.sheet.is_some() { self.close(); }
        else if self.stack.pop().is_some() { self.left(); }
        else if self.server.is_some() && !self.typed().is_empty() { self.set_find(""); }
        else if self.browse && self.tab() == "shopping" { self.browse = false; }
        else { self.deed(Deed::Leave, json!({})); }
    }
    /// What belongs to a page goes with it.
    fn left(&mut self) { self.wrong.clear(); self.busy.clear(); if !self.stack.iter().any(|p| matches!(p, Place::Import | Place::Edit(_))) { self.draft = None; self.saving = None; } }
    fn close(&mut self) { self.sheet = None; self.wrong.clear(); }
    /// A link from another app, or what the camera read: a pairing code, or a recipe to import.
    fn link(&mut self, text: &str) {
        let code = text.split(['?', '&']).find_map(|p| p.strip_prefix("pair=")).map(percent).unwrap_or_else(|| text.into());
        if let Some(s) = decode_pair_code(&code) { if s.url.is_empty() { self.say("That code has no address in it. Make one with the address filled in."); } else { self.open_sheet(Sheet::Connect(s)); } return; }
        let url = text.split(char::is_whitespace).find(|w| w.starts_with("http://") || w.starts_with("https://"));
        if self.server.is_none() || (url.is_none() && trim(text).starts_with("TP1-")) || trim(text).is_empty() { self.say(if self.server.is_none() { "Connect to your server first" } else { "That is not a TurboPantry pairing code. It starts with TP1-" }); return; }
        self.sheet = None; self.stack = vec![Place::Import]; self.draft = None; self.drafts += 1; self.wrong.clear();
        if let Some(u) = url { self.import(json!({ "url": u })); } else { self.import(json!({ "text": text })); }
    }
    fn import(&mut self, body: Value) {
        self.busy = "Reading…".into(); self.wrong.clear(); self.draft = None;
        if let Some(s) = self.server.clone() { self.request(&s, "POST", "/api/import", body, false, Job { topics: vec![], load: false, back: Back::Nothing, then: Then::Import }); }
    }
    fn connect(&mut self, s: Server) {
        self.busy = "Connecting…".into(); self.wrong.clear(); self.old = false;
        self.request(&s, "GET", "/api/health", Value::Null, false, Job { topics: vec![], load: false, back: Back::Nothing, then: Then::Knock(s.clone()) });
    }
    /// What stands in the way of connecting, and what to do about it.
    fn shut(&mut self, s: &Server, status: u64, v: &Value) {
        self.busy.clear();
        self.wrong = match status {
            0 => format!("Nothing answered at {}. Check the address, and that this phone can reach it: an address at home does not work on mobile data.", s.url),
            300..=399 | 403 if v.is_null() => if s.access.is_some() { "Cloudflare Access refused the service token. Check in Cloudflare that it still exists and that its policy is Service Auth.".into() } else { "This address is behind Cloudflare Access, and the code has no service token in it. In TurboPantry in your browser, open Settings > Server, fill in the two Cloudflare Access fields, save, and make a new code.".into() },
            401 => "The server answered, but does not know this sign-in. Make a new code and use that.".into(),
            200..=299 => format!("Something answered at {}, but it is not TurboPantry.", s.url),
            _ => problem(status, v),
        };
    }
    /// Everything of the other server goes. The look stays.
    fn forget(&mut self) {
        let (settings, look, now, offset, next) = (std::mem::take(&mut self.settings), std::mem::take(&mut self.look), self.now, self.offset, self.next); let deeds = std::mem::take(&mut self.deeds);
        *self = Core { settings: Settings { store: None, ..settings }, look, now, offset, next, deeds, ..Core::default() };
        for k in ["server", "user", "items", "list", "recipes", "groups", "shops", "opened"] { self.keep(k, Value::Null); }
        self.keep_settings(); self.deed(Deed::Hush, json!({})); self.alarm();
    }

    fn follow(&mut self, then: Then, v: Value) {
        match then {
            Then::Nothing | Then::Load => {}
            Then::Say(t) => self.say(t),
            Then::Undoable(t, a) => self.deed(Deed::Say, json!({ "text": t, "undo": a })),
            Then::Bought(e) => { let added = v["stock"]["delta"].as_f64().map(|d| format!(" · {} added to the pantry", format_stock(d, e.item_id.and_then(|i| self.item(i)).and_then(|i| i.unit.as_deref())))).unwrap_or_default(); self.deed(Deed::Say, json!({ "text": format!("{} bought{added}", title_case(&e.name)), "undo": act("unbuy").of(e.id) })); }
            Then::FromRecipe => {
                let (n, skipped) = (v["added"].as_array().map_or(0, Vec::len), v["skipped"].as_array().map_or(0, Vec::len)); let check: Vec<String> = v["checkStock"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(title_case).collect();
                self.say(if n == 0 { "You have everything".into() } else { format!("Added {n} to the list{}{}", if skipped > 0 { format!(", left off {skipped} you have") } else { String::new() }, if check.is_empty() { String::new() } else { format!(". Check amounts: {}", check.join(", ")) }) });
            }
            Then::Cooked => {
                let used: Vec<(i64, f64)> = v["applied"].as_array().into_iter().flatten().filter_map(|a| Some((a["itemId"].as_i64()?, a["delta"].as_f64()?))).filter(|a| a.1 != 0.0).collect();
                let low = used.iter().map(|u| u.0).filter(|id| self.item(*id).is_some_and(Item::low)).collect(); self.open_sheet(Sheet::After { used, low });
            }
            Then::Created => { let t = title_case(v["name"].as_str().unwrap_or("")); self.say(if v["existed"] == true { format!("{t} is already here") } else { format!("Added {t}") }); }
            Then::Saved => { self.busy.clear(); let mut r: Recipe = serde_json::from_value(v).unwrap_or_default(); if r.group_ids.is_empty() { if let Some(o) = self.recipe(r.id) { r.group_ids = o.group_ids.clone(); } } let id = r.id; self.remember(r); self.stack.retain(|p| !matches!(p, Place::Import | Place::Edit(_))); self.left(); if !self.stack.contains(&Place::Recipe(id)) { self.stack.push(Place::Recipe(id)); } }
            Then::Photo => { self.busy.clear(); if let (Some(d), Some(p)) = (&mut self.draft, v["path"].as_str()) { d.picture = Some(p.into()); } }
            Then::Import => { self.busy.clear(); let i: Import = serde_json::from_value(v).unwrap_or_default(); let choices = i.recipe.ingredients.iter().map(|x| links::guess(x, &self.items)).collect(); self.drafts += 1; self.draft = Some(Draft { picture: i.recipe.image_url.clone(), recipe: i.recipe, choices, warnings: i.warnings, alternative: i.alternative }); }
            Then::Linked(i) => { if let (Some((r, c)), Some(id)) = (&mut self.saving, v["id"].as_i64()) { r.ingredients[i].item_id = Some(id); c[i] = Choice::Item { id, alias: false }; } self.save_on(); }
            Then::Learned => self.save_on(),
            Then::Code(address) => { self.busy.clear(); if let (Some(t), Some(s)) = (v["token"].as_str(), self.server.clone()) { self.open_sheet(Sheet::Pairing(Some(encode_pair_code(&Server { url: address, token: t.into(), access: s.access })))); } }
            Then::Knock(s) => {
                if v["name"] != "TurboPantry" { return self.shut(&s, 200, &v); }
                // a server that cannot say its version (no git tags) gets the benefit of the doubt
                let is = v["version"].as_str().unwrap_or(""); if version(is).is_some_and(|x| x < OLDEST) { self.busy.clear(); self.old = true; self.wrong = format!("Your server runs TurboPantry {}, which is older than this app can use. It needs {}.{}.{} or newer.", is.trim_start_matches('v'), OLDEST.0, OLDEST.1, OLDEST.2); return; }
                self.request(&s, "GET", "/api/status", Value::Null, false, Job { topics: vec![], load: false, back: Back::Nothing, then: Then::Connect(s.clone()) });
            }
            Then::Connect(s) => {
                if !v["user"].is_string() { self.busy.clear(); self.wrong = NOT_OURS.into(); return; }
                self.forget(); let k = json!(s); self.server = Some(s); self.keep("server", k); self.take(Topic::Status, v); self.settings.tab = "shopping".into(); self.keep_settings(); self.listen(); self.load_all(); self.say("Connected");
            }
            Then::Close => self.close(),
            Then::Found(q) => self.found = (q, v.as_array().into_iter().flatten().filter_map(|r| r["id"].as_i64()).collect()),
        }
    }

    // ---------- saving a recipe ----------
    /// The recipe as the form's fields have it. Lines that were not touched keep their link and everything else they had.
    fn written(&self, d: &Draft, f: &Value) -> (Recipe, Vec<Choice>) {
        let get = |k: &str| f[k].as_str().map(trim); let some = |k: &str, was: &Option<String>| get(k).map_or(was.clone(), |s| (!s.is_empty()).then(|| s.to_string())); let num = |k: &str, was: Option<f64>| get(k).map_or(was, |s| parse_quantity(s).filter(|n| *n > 0.0));
        let was = &d.recipe; let mut r = was.clone();
        if let Some(t) = get("title") { r.title = t.into(); } if let Some(t) = get("description") { r.description = t.into(); } if let Some(t) = get("notes") { r.notes = t.into(); }
        r.source_url = some("sourceUrl", &was.source_url); r.source_name = some("sourceName", &was.source_name); r.image_url = d.picture.clone(); r.servings = num("servings", was.servings);
        r.prep_minutes = num("prep", was.prep_minutes); r.cook_minutes = num("cook", was.cook_minutes);
        if (r.prep_minutes, r.cook_minutes) != (was.prep_minutes, was.cook_minutes) || r.total_minutes.is_none() { let t = r.prep_minutes.unwrap_or(0.0) + r.cook_minutes.unwrap_or(0.0); r.total_minutes = (t > 0.0).then_some(t); }
        if let Some(t) = get("tags") { r.tags = t.split(',').map(trim).filter(|t| !t.is_empty()).map(str::to_lowercase).collect(); }
        if let Some(t) = get("steps") { let lines: Vec<String> = t.split('\n').map(|l| l.replace('\r', "")).collect(); r.steps = crate::method::clean_steps(&lines); }
        if let Some(t) = get("ingredients") {
            let mut left: Vec<Option<(&Ingredient, &Choice)>> = was.ingredients.iter().zip(&d.choices).map(Some).collect(); let (mut ings, mut choices) = (vec![], vec![]);
            for i in parse_ingredient_block(t) {
                match left.iter_mut().find(|x| x.is_some_and(|(o, _)| o.raw == i.raw)).and_then(Option::take) { Some((o, c)) => { ings.push(Ingredient { section: i.section, ..o.clone() }); choices.push(c.clone()); } None => { choices.push(links::guess(&i, &self.items)); ings.push(i); } }
            }
            r.ingredients = ings; return (r, choices);
        }
        (r, d.choices.clone())
    }
    fn save_recipe(&mut self, f: &Value) {
        if !self.busy.is_empty() { return; } let Some(d) = self.draft.clone() else { return }; let (r, choices) = self.written(&d, f);
        if r.title.is_empty() { self.wrong = "A recipe needs a title.".into(); return; }
        // what was typed stays in the form if saving fails
        self.draft = Some(Draft { recipe: r.clone(), choices: choices.clone(), ..d }); self.busy = "Saving…".into(); self.wrong.clear(); self.saving = Some((r, choices)); self.save_on();
    }
    /// The next thing that has to be there before the recipe can be saved, and at last the recipe.
    fn save_on(&mut self) {
        let Some((mut r, mut choices)) = self.saving.take() else { return };
        for i in 0..choices.len() {
            match choices[i].clone() {
                Choice::None => r.ingredients[i].item_id = None,
                Choice::New { name } => {
                    let made = json!({ "name": if trim(&name).is_empty() { links::new_name(&r.ingredients[i]) } else { name }, "unit": suggest_item_unit(&r.ingredients[i]), "fromRecipe": true });
                    self.saving = Some((r, choices)); self.send("POST", "/api/items", made, &[Topic::Items], Back::Nothing, Then::Linked(i)); return;
                }
                Choice::Item { id, alias } => {
                    r.ingredients[i].item_id = Some(id);
                    if alias && self.item(id).is_some_and(|it| links::teaches(&r.ingredients[i], it)) {
                        let name = r.ingredients[i].name.clone(); let key = items::item_key(&name); for (c, g) in choices.iter_mut().zip(&r.ingredients) { if let Choice::Item { id: x, alias } = c { if *x == id && items::item_key(&g.name) == key { *alias = false; } } }
                        self.saving = Some((r, choices)); self.send("PUT", &format!("/api/items/{id}"), json!({ "addAlias": name }), &[Topic::Items], Back::Nothing, Then::Learned); return;
                    }
                }
            }
        }
        let (m, p) = if r.id > 0 { ("PUT", format!("/api/recipes/{}", r.id)) } else { ("POST", "/api/recipes".into()) }; self.send(m, &p, json!(r), &[Topic::Recipes, Topic::Items], Back::Nothing, Then::Saved);
    }

    // ---------- what the person did ----------
    fn act(&mut self, name: &str, of: &Value, value: &Value, fields: &Value) {
        let id = of.as_i64().unwrap_or(0); let word = value.as_str().unwrap_or(""); let field = |k: &str| trim(fields[k].as_str().unwrap_or("")).to_string();
        match name {
            // ---- the window
            "tab" => { let same = self.tab() == word; self.close(); if same || !self.stack.is_empty() { self.stack.clear(); self.left(); if same { self.browse = false; self.set_find(""); } } if !same { self.settings.tab = word.into(); self.keep_settings(); } if word == "settings" && !same { self.page_opened(); } }
            "back" => self.back(),
            "close" => self.close(),
            "find" => { let k = self.find_key(); self.find.entry(k).or_default().0 = word.into(); if self.tab() == "recipes" { self.search(); } }
            "page" => { self.page = word.into(); self.page_opened(); }
            "link" => self.link(word),
            // ---- the shopping list
            "enter" => self.enter(),
            "suggest" => { let p = parse_quick_add(self.typed()); self.set_find(""); self.add(id, p.qty, p.unit); }
            "new" => self.new_line(),
            "browse" => { self.browse = !self.browse; self.set_find(""); }
            "store" => { self.settings.store = of.as_i64(); self.keep_settings(); }
            "list" => self.add(id, None, None),
            "plenty" => if let Some(Sheet::Plenty { item, qty, unit }) = self.sheet.take() { self.put_on_list(item, qty, unit, of.as_str()); },
            "buy" => if let Some(at) = self.list.iter().position(|e| e.id == id) { let e = self.list.remove(at); self.send("PUT", &format!("/api/list/{id}"), json!({ "checked": true }), &[Topic::List, Topic::Items], Back::Line(e.clone(), at), Then::Bought(e)); },
            "unbuy" => self.send("PUT", &format!("/api/list/{id}"), json!({ "checked": false }), &[Topic::List, Topic::Items], Back::Nothing, Then::Nothing),
            "entry" => { let (id, by) = pair(of); if let Some(q) = self.list.iter().find(|e| e.id == id).map(|e| e.qty.unwrap_or(0.0)) { if let Some(n) = amount(q, by, value) { if n <= 0.0 { self.take_off(id); } else if n != q { let was = Some(q); if let Some(e) = self.list.iter_mut().find(|e| e.id == id) { e.qty = Some(n); } self.send("PUT", &format!("/api/list/{id}"), json!({ "qty": n }), &[Topic::List], Back::Qty(id, was), Then::Nothing); } } } }
            "takeOff" => self.take_off(id),
            "putBack" => { let b = of.clone(); self.send("POST", "/api/list", b, &[Topic::List], Back::Nothing, Then::Nothing); }
            "inPantry" => { self.stack.clear(); self.settings.tab = "pantry".into(); self.keep_settings(); self.set_find(""); self.item_form(id, false); }
            // ---- the pantry
            "qty" => { let (id, by) = pair(of); if let Some(q) = self.item(id).map(|i| i.qty) { if let Some(n) = amount(q, by, value) { self.outed.retain(|o| o.0 != id); self.adjust(vec![(id, n.max(0.0) - q)], "manual", None, Then::Nothing); } } }
            "out" => if let Some(q) = self.item(id).map(|i| i.qty).filter(|q| *q > 0.0) { let until = self.now + UNDO_MS; self.outed.retain(|o| o.0 != id); self.outed.push((id, q, until)); self.adjust(vec![(id, -q)], "out", None, Then::Nothing); },
            "outSaid" => if let Some((q, t)) = self.item(id).map(|i| (i.qty, i.title())).filter(|i| i.0 > 0.0) { self.adjust(vec![(id, -q)], "out", None, Then::Undoable(format!("{t} is out in the pantry"), act("restock").of(json!([[id, q]])))); },
            "unout" => if let Some(at) = self.outed.iter().position(|o| o.0 == id) { let (_, had, _) = self.outed.remove(at); self.adjust(vec![(id, had)], "undo out", None, Then::Nothing); },
            "restock" => { let c: Vec<(i64, f64)> = serde_json::from_value(of.clone()).unwrap_or_default(); self.close(); self.adjust(c, "undo", None, Then::Say("Put back".into())); }
            "show" => { match word { "have" => self.settings.have = !self.settings.have, _ => self.settings.out = !self.settings.out } if !self.settings.have && !self.settings.out { if word == "have" { self.settings.out = true; } else { self.settings.have = true; } } self.keep_settings(); }
            // ---- one item
            "item" => self.item_form(id, false),
            "itemAll" => self.item_form(id, true),
            "form" => self.form(of, value, &field("alias")),
            "saveItem" => self.save_item(fields),
            "deleteItem" => { let t = self.item(id).map(Item::title).unwrap_or_default(); self.close(); self.send("DELETE", &format!("/api/items/{id}"), Value::Null, &[Topic::Items, Topic::List], Back::Nothing, Then::Say(format!("Deleted {t}"))); }
            "merge" => { let (from, into) = (of[0].as_i64().unwrap_or(0), of[1].as_i64().unwrap_or(0)); let t = self.item(into).map(Item::title).unwrap_or_default(); self.pairs.retain(|p| ![p.a.id, p.b.id].contains(&from)); self.send("POST", &format!("/api/items/{from}/merge"), json!({ "into": into }), &[Topic::Pairs, Topic::Items, Topic::List], Back::Nothing, Then::Say(format!("Merged into {t}"))); }
            "different" => { let (a, b) = (of[0].as_i64().unwrap_or(0), of[1].as_i64().unwrap_or(0)); self.pairs.retain(|p| (p.a.id, p.b.id) != (a, b)); self.send("POST", "/api/items/duplicates/dismiss", json!({ "a": a, "b": b }), &[Topic::Pairs], Back::Nothing, Then::Nothing); }
            // ---- recipes
            "group" => { let g = word.parse().ok(); self.group = if self.group == g { None } else { g }; }
            "recipe" => { self.stack.push(Place::Recipe(id)); self.load(Topic::Recipe(id)); }
            "needs" => { let f = self.recipe(id).map(|r| self.factor(r)).unwrap_or(1.0); self.send("POST", "/api/list/from-recipe", json!({ "recipeId": id, "factor": f }), &[Topic::List, Topic::Items], Back::Nothing, Then::FromRecipe); }
            "deleteRecipe" => { self.stack.clear(); self.sheet = None; self.opened.retain(|r| r.id != id); self.recipes.retain(|r| r.id != id); self.send("DELETE", &format!("/api/recipes/{id}"), Value::Null, &[Topic::Recipes, Topic::Groups], Back::Nothing, Then::Say("Recipe deleted".into())); }
            "servings" => { let (id, by) = pair(of); if let Some(r) = self.recipe(id) { let known = r.servings.is_some_and(|s| s > 0.0); let q = r.servings.filter(|s| *s > 0.0).unwrap_or(1.0) * self.factor(r); if let Some(n) = amount(q, by, value) { self.servings.insert(id, n.clamp(if known { 1.0 } else { 0.5 }, 1000.0)); } } }
            "amounts" => { if word == "off" { self.settings.show_quantities = false; } else { self.settings.show_quantities = true; self.settings.unit_mode = UnitMode::ALL.iter().find(|m| m.1 == word).map(|m| m.0).unwrap_or_default(); } self.keep_settings(); }
            "tick" => { let k = (of[0].as_i64().unwrap_or(0), of[1].as_u64().unwrap_or(0) as usize); if !self.ticked.remove(&k) { self.ticked.insert(k); } }
            "cook" => { if self.recipe(id).is_some() { self.cook = Cook::default(); self.stack.push(Place::Cook(id)); } }
            "step" => { let n = id.max(0) as usize; self.cook.at = n; if !self.cook.done.remove(&n) { self.cook.done.insert(n); } }
            "turn" => { let last = match self.stack.last() { Some(Place::Cook(r)) => self.recipe(*r).map_or(0, |r| r.steps.len().saturating_sub(1)), _ => 0 }; let c = &mut self.cook; if id > 0 && c.at < last { c.done.insert(c.at); c.at += 1; } else if id < 0 && c.at > 0 { c.at -= 1; c.done.remove(&c.at); } }
            "cooked" => if let Some(r) = self.recipe(id) { let u = stock::cooking(&r.ingredients, self.factor(r), &self.items); self.open_sheet(Sheet::Cooked(u)); },
            "left" => { let (id, by) = pair(of); if let Some(Sheet::Cooked(u)) = &mut self.sheet { if let Some(x) = u.iter_mut().find(|x| x.item == id) { if let Some(n) = amount(x.left, by, value) { x.left = round_to(n.max(0.0), 1000.0); } } } }
            "saveCooked" => if let Some(Sheet::Cooked(u)) = self.sheet.take() { let r = match self.stack.last() { Some(Place::Recipe(r) | Place::Cook(r)) => Some(*r), _ => None }; let c = u.iter().map(|x| (x.item, round_to(x.left - x.had, 1000.0))).collect(); self.adjust(c, "cooked", r, Then::Cooked); },
            // ---- groups of recipes
            "groups" => self.open_sheet(Sheet::Groups(id)),
            "inGroup" => { let (r, g) = (of[0].as_i64().unwrap_or(0), of[1].as_i64().unwrap_or(0)); self.in_group(r, g); }
            "newGroup" => { let n = field("group"); if !n.is_empty() { self.sheets += 1; self.send("POST", "/api/recipe-groups", json!({ "name": n }), &[Topic::Groups], Back::Nothing, Then::Say(format!("Made the group {n}"))); } }
            "deleteGroup" => { if self.group == Some(id) { self.group = None; } self.send("DELETE", &format!("/api/recipe-groups/{id}"), Value::Null, &[Topic::Groups, Topic::Recipes], Back::Nothing, Then::Nothing); }
            // ---- writing and importing
            "import" => { self.draft = None; self.drafts += 1; self.stack.push(Place::Import); }
            "fetch" => { let u = of.as_str().map(Into::into).unwrap_or_else(|| field("url")); let (c, m) = (field("caption"), field("comment")); if !u.is_empty() && c.is_empty() { self.import(json!({ "url": u })); } else if !c.is_empty() { self.import(json!({ "text": c, "comments": if m.is_empty() { vec![] } else { vec![m] }, "url": (!u.is_empty()).then_some(u) })); } }
            "write" => { self.drafts += 1; let r = (id > 0).then(|| self.recipe(id).cloned()).flatten(); let r2 = r.clone().unwrap_or_default(); self.draft = Some(Draft { choices: r2.ingredients.iter().map(|i| links::guess(i, &self.items)).collect(), picture: r2.image_url.clone(), recipe: r2, ..Draft::default() }); self.stack.push(Place::Edit(r.map(|r| r.id))); }
            "choose" => { let i = id.max(0) as usize; if let Some(d) = &self.draft { if let Some(g) = d.recipe.ingredients.get(i) { let c = match word { "none" => Choice::None, "new" => Choice::New { name: links::new_name(g) }, w => { let id = w.parse().unwrap_or(0); Choice::Item { id, alias: self.item(id).is_some_and(|it| links::teaches(g, it)) } } }; if let Some(d) = &mut self.draft { d.choices[i] = c; } } } }
            "saveRecipe" => self.save_recipe(fields),
            "photo" => if let Some(s) = self.server.clone() { self.next += 1; let (url, headers) = Self::way(&s, "/api/images"); self.jobs.insert(self.next, Job { topics: vec![], load: false, back: Back::Nothing, then: Then::Photo }); let id = self.next; self.deed(Deed::Photo, json!({ "id": id, "url": url, "headers": headers })); },
            "noPhoto" => if let Some(d) = &mut self.draft { d.picture = None; },
            // ---- timers
            "timer" => { let s = value_of(of, "seconds"); self.next += 1; self.timers.push(Timer { id: self.next, label: format!("{} · {}", spoken(s), of["label"].as_str().unwrap_or("")), ends: Some(self.now + s * 1000.0), left: s, rang: false }); self.deed(Deed::AskNotify, json!({})); self.alarm(); }
            "pause" => { let now = self.now; if let Some(t) = self.timers.iter_mut().find(|t| t.id == id as u64) { match t.ends.take() { Some(e) => t.left = ((e - now) / 1000.0).ceil().max(0.0), None => t.ends = Some(now + t.left * 1000.0) } } self.alarm(); }
            "longer" => { let now = self.now; if let Some(t) = self.timers.iter_mut().find(|t| t.id == id as u64) { if let Some(e) = &mut t.ends { *e = e.max(now) + 60_000.0; } else { t.left += 60.0; } t.rang = false; } self.alarm(); }
            "stop" => { self.timers.retain(|t| t.id != id as u64); self.alarm(); }
            // ---- settings
            "look" => { self.look.insert(of.as_str().unwrap_or("").into(), value.clone()); let v = json!(self.look); self.keep("look", v); }
            "set" => { let on = value == true; match of.as_str().unwrap_or("") { "places" => self.settings.show_places = on, "steps" => self.settings.step_quantities = if value.is_boolean() { on } else { !self.settings.step_quantities }, "sound" => { self.settings.timer_sound = on; self.alarm(); } "notify" => { self.settings.notify = on; if on { self.deed(Deed::AskNotify, json!({})); } } _ => {} } self.keep_settings(); }
            "shop" => self.open_sheet(Sheet::Shop(id)),
            "newShop" => { let n = field("shop"); if !n.is_empty() { self.drafts += 1; self.send("POST", "/api/stores", json!({ "name": n, "order": [] }), &[Topic::Shops], Back::Nothing, Then::Say(format!("Added {n}"))); } }
            "walk" => { let (at, by) = (of[1].as_i64().unwrap_or(0), of[2].as_i64().unwrap_or(0)); let id = of[0].as_i64().unwrap_or(0); if let Some(s) = self.shops.iter_mut().find(|s| s.id == id) { let mut o: Vec<String> = items::group_order(&s.order).into_iter().map(Into::into).collect(); let to = at + by; if at >= 0 && to >= 0 && (at.max(to) as usize) < o.len() { o.swap(at as usize, to as usize); s.order = o.clone(); self.send("PUT", &format!("/api/stores/{id}"), json!({ "order": o }), &[Topic::Shops], Back::Nothing, Then::Nothing); } } }
            "deleteShop" => { self.close(); if self.settings.store == Some(id) { self.settings.store = None; self.keep_settings(); } self.shops.retain(|s| s.id != id); self.send("DELETE", &format!("/api/stores/{id}"), Value::Null, &[Topic::Shops], Back::Nothing, Then::Nothing); }
            "scan" => self.deed(Deed::Scan, json!({})),
            "pair" => { let c = field("code"); if c.is_empty() { return; } match decode_pair_code(c.split("pair=").last().map(percent).unwrap_or_default().as_str()) { Some(s) if !s.url.is_empty() => self.open_sheet(Sheet::Connect(s)), Some(_) => self.wrong = "That code has no address in it. Make one with the address filled in.".into(), None => self.wrong = "That is not a TurboPantry pairing code. It starts with TP1-".into() } }
            "signIn" => { let access = Some(Access { id: field("accessId"), secret: field("accessSecret") }).filter(|a| !a.id.is_empty() && !a.secret.is_empty()); match words::tidy_address(&field("address")) { Some(url) if !url.is_empty() && !field("token").is_empty() => self.connect(Server { url, token: field("token"), access }), _ => self.wrong = "It needs the address, starting with http:// or https://, and the token.".into() } }
            "connect" => if let Some(Sheet::Connect(s)) = self.sheet.take() { self.connect(s); },
            "rename" => { let n = field("me"); if !n.is_empty() && n != self.user { self.send("PUT", "/api/me", json!({ "name": n }), &[Topic::Status], Back::Nothing, Then::Say(format!("You are {n} now"))); } }
            "pairing" => self.open_sheet(Sheet::Pairing(None)),
            "makeCode" => { let (l, a) = (field("device"), field("address")); match words::tidy_address(&a) { Some(a) if !a.is_empty() => { self.busy = "Making a code…".into(); self.send("POST", "/api/devices", json!({ "label": if l.is_empty() { "Paired device".into() } else { l } }), &[Topic::Devices], Back::Nothing, Then::Code(a)); } _ => self.wrong = "The address starts with http:// or https://".into() } }
            "copy" => self.deed(Deed::Copy, json!({ "text": of, "said": "Copied" })),
            "removeDevice" => { self.devices.retain(|d| d.id != id); self.send("DELETE", &format!("/api/devices/{id}"), Value::Null, &[Topic::Devices], Back::Nothing, Then::Nothing); }
            "disconnect" => self.forget(),
            "open" => self.deed(Deed::Open, json!({ "url": of })),
            _ => self.say(format!("Nothing does {name} yet")),
        }
    }
    fn search(&mut self) {
        let q = self.typed().to_string(); if q.chars().count() < 2 { return; } let Some(s) = self.server.clone() else { return };
        self.request(&s, "GET", &format!("/api/recipes?q={}", q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>()), Value::Null, false, Job { topics: vec![], load: false, back: Back::Nothing, then: Then::Found(q) });
    }
    fn page_opened(&mut self) { match self.page.as_str() { "duplicates" => self.load(Topic::Pairs), "server" => { self.load(Topic::Devices); self.load(Topic::Status); } _ => {} } }

    // ---- the shopping list
    /// What typing offers: things counted in weight first when a weight was typed ("750 ch").
    pub(crate) fn suggestions(&self) -> Vec<&Item> {
        let p = parse_quick_add(self.typed()); if p.words.is_empty() { return vec![]; }
        let found = search_items(&self.items, &p.words, 12); let weight = p.qty.is_some_and(|q| match p.unit.as_deref() { Some(u) => amounts::dimension_of(Some(u)) != amounts::Dimension::Count, None => q >= 50.0 });
        let fits = |i: &&Item| !weight || match p.unit.as_deref() { Some(u) => amounts::dimension_of(i.unit()) == amounts::dimension_of(Some(u)), None => i.mode != CountMode::Amount };
        let (mut a, b): (Vec<&Item>, Vec<&Item>) = found.into_iter().partition(fits); a.extend(b); a.truncate(6); a
    }
    pub(crate) fn exact(&self) -> Option<&Item> { let w = parse_quick_add(self.typed()).words.to_lowercase(); if w.is_empty() { None } else { self.items.iter().find(|i| i.name.to_lowercase() == w) } }
    fn enter(&mut self) {
        if self.typed().is_empty() || (self.browse && self.tab() == "shopping") { return; }
        match self.tab() {
            "shopping" => { let best = self.exact().or(self.suggestions().first().copied()).map(|i| i.id); match best { Some(id) => { let p = parse_quick_add(self.typed()); self.set_find(""); self.add(id, p.qty, p.unit); } None => self.new_line() } }
            "pantry" if self.exact().is_none() => { let p = parse_quick_add(self.typed()); self.set_find(""); let mut b = json!({ "name": p.words, "qty": p.qty.unwrap_or(1.0) }); if p.qty.is_some() { b["unit"] = json!(p.unit); } self.send("POST", "/api/items", b, &[Topic::Items], Back::Nothing, Then::Created); }
            _ => {}
        }
    }
    fn new_line(&mut self) {
        let p = parse_quick_add(self.typed()); if p.words.is_empty() { return; } self.set_find("");
        let mut b = json!({ "name": p.words }); if let Some(q) = p.qty { b["qty"] = json!(q); b["unit"] = json!(p.unit); }
        self.send("POST", "/api/list", b, &[Topic::List, Topic::Items], Back::Nothing, Then::Say(format!("{} is on the list and in the pantry", title_case(&p.words))));
    }
    /// Off the list without being bought.
    fn take_off(&mut self, id: i64) {
        let Some(at) = self.list.iter().position(|e| e.id == id) else { return }; let e = self.list.remove(at);
        let again = json!({ "itemId": e.item_id, "name": e.name, "qty": e.qty, "unit": e.unit, "note": e.note });
        self.send("DELETE", &format!("/api/list/{id}"), Value::Null, &[Topic::List], Back::Line(e.clone(), at), Then::Undoable(format!("{} taken off the list", title_case(&e.name)), act("putBack").of(again)));
    }

    // ---- one item
    fn item_form(&mut self, id: i64, more: bool) { if let Some(i) = self.item(id).cloned() { self.open_sheet(Sheet::Item(ItemForm { id, mode: i.mode, unit: i.unit, step: i.step, usual: i.default_qty, min: i.min_qty, category: i.category, place: i.place, essential: i.essential, aliases: i.aliases, more })); } }
    fn form(&mut self, of: &Value, value: &Value, typed: &str) {
        let Some(Sheet::Item(f)) = &mut self.sheet else { return }; let word = value.as_str().unwrap_or(""); let (what, by) = (of[0].as_str().unwrap_or(""), of[1].as_f64());
        match what {
            "mode" => { f.mode = CountMode::from_id(word); f.unit = unit_for_mode(f.unit.as_deref(), f.mode); f.step = default_amount(f.unit.as_deref(), f.mode); f.usual = f.step; }
            "unit" => f.unit = (!word.is_empty()).then(|| word.into()),
            "step" => if let Some(n) = amount(f.step, by, value) { let n = n.max(0.001); if f.mode == CountMode::Chunks && f.usual == f.step { f.usual = n; } f.step = n; },
            "usual" => if let Some(n) = amount(f.usual, by, value) { let n = n.max(0.0); if f.step == f.usual && n > 0.0 { f.step = n; } f.usual = n; },
            "min" => if let Some(n) = amount(f.min, by, value) { f.min = n.max(0.0); },
            "essential" => f.essential = value == true, "category" => f.category = word.into(), "place" => f.place = (!word.is_empty()).then(|| word.into()),
            "more" => f.more = true,
            "alias" => if !typed.is_empty() && !f.aliases.iter().any(|a| a == typed) { f.aliases.push(typed.into()); },
            "noAlias" => { let a = of[1].as_str().unwrap_or(""); f.aliases.retain(|x| x != a); }
            _ => {}
        }
    }
    fn save_item(&mut self, fields: &Value) {
        let Some(Sheet::Item(f)) = self.sheet.clone() else { return }; let Some(it) = self.item(f.id) else { return self.close() }; let typed = |k: &str| fields[k].as_str().map(trim);
        let mut b = json!({ "mode": f.mode, "unit": f.unit, "step": f.step, "defaultQty": f.usual, "essential": f.essential });
        if let Some(n) = typed("name") { if n.is_empty() { self.wrong = "An item needs a name.".into(); return; } if n != it.title() && n != it.name { b["name"] = json!(n); } } // a name nobody touched keeps the capitals it was typed with
        if f.more {
            let mut a = f.aliases.clone(); if let Some(x) = typed("alias").filter(|x| !x.is_empty()) { a.push(x.into()); }
            b["aliases"] = json!(a); b["minQty"] = json!(f.min); b["category"] = json!(f.category); b["place"] = json!(f.place);
            if let Some(c) = typed("cup") { b["gramsPerCup"] = json!(parse_quantity(c).filter(|n| *n > 0.0)); }
        }
        self.wrong.clear(); self.send("PUT", &format!("/api/items/{}", f.id), b, &[Topic::Items, Topic::List], Back::Nothing, Then::Close);
    }
    fn in_group(&mut self, r: i64, g: i64) {
        let Some(s) = self.recipes.iter_mut().find(|x| x.id == r) else { return }; if !s.group_ids.contains(&g) { s.group_ids.push(g); } else { s.group_ids.retain(|x| *x != g); } let ids = s.group_ids.clone();
        if let Some(o) = self.opened.iter_mut().find(|x| x.id == r) { o.group_ids = ids.clone(); }
        self.send("PUT", &format!("/api/recipes/{r}/groups"), json!({ "groupIds": ids }), &[Topic::Recipes, Topic::Groups], Back::Nothing, Then::Nothing);
    }
}

/// The first server that answers everything this app asks (its last route, duplicates, came with it).
const OLDEST: (u32, u32, u32) = (2026, 10, 17);
/// "v2026.10.8-3-gabc" is 2026, 10, 8.
fn version(s: &str) -> Option<(u32, u32, u32)> { let mut n = s.trim_start_matches('v').split(['.', '-']).map(|x| x.parse().ok()); Some((n.next()??, n.next()??, n.next()??)) }
/// Finds the program and the account it belongs to by itself, whatever folder and account the installer used, and needs no rights of that account.
pub(crate) const UPDATE: &str = "APP=$(dirname \"$(dirname \"$(systemctl show -p WorkingDirectory --value turbopantry)\")\"); sudo -u \"$(stat -c %U \"$APP\")\" -H bash \"$APP/scripts/update.sh\" --live && sudo systemctl restart turbopantry";
const AWAY: &str = "The server could not be reached.";
const NOT_OURS: &str = "That address did not answer like a TurboPantry server. If it sits behind Cloudflare Access, it needs the service token too.";
/// What went wrong, in words.
fn problem(status: u64, v: &Value) -> String {
    match status {
        0 => format!("{AWAY} Nothing was changed."),
        401 => "The server does not know this device any more. Pair it again in Settings > Server.".into(),
        // Cloudflare Access sends whoever it does not know to its own sign-in page
        300..=399 | 403 if v.is_null() => "Cloudflare Access did not let this device in. Pair it again with a code that holds the service token.".into(),
        200..=299 => NOT_OURS.into(),
        _ => v["error"].as_str().map(Into::into).unwrap_or_else(|| format!("The server said {status}")),
    }
}
/// `[id, by]`, or `[id]` when the number was typed.
fn pair(of: &Value) -> (i64, Option<f64>) { (of[0].as_i64().unwrap_or(0), of[1].as_f64()) }
fn value_of(v: &Value, k: &str) -> f64 { v[k].as_f64().unwrap_or(0.0) }
/// One more, one less, or what was typed. None when that was no number.
fn amount(now: f64, by: Option<f64>, value: &Value) -> Option<f64> { match by { Some(b) => Some(round_to(now + b, 1000.0)), None => value.as_f64().or_else(|| parse_quantity(value.as_str()?)).filter(|n| *n <= 1e7).map(|n| round_to(n, 1000.0)) } }
/// "%2B" is "+".
fn percent(s: &str) -> String {
    let b = s.as_bytes(); let (mut out, mut i) = (vec![], 0);
    while i < b.len() { match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'%', Some(x)) => { out.push(x); i += 3; } (c, _) => { out.push(c); i += 1; } } }
    String::from_utf8_lossy(&out).into_owned()
}
