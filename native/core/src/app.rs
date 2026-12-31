//! The app's state and what using it does. It never touches the network, the disk or the clock: the host says what happened and what time it is, and does the deeds it
//! is given. What is on the screen is in screens.rs.
//!
//! A change shows at once and is sent. While one is on its way, older answers about the same thing are not listened to; when the last one is through, the truth is
//! fetched. When one fails, exactly that change is taken back.
use crate::amounts::{parse_ingredient_block, parse_quantity, Ingredient, UnitMode};
use crate::items::{self, default_amount, suggest_item_unit, title_case, unit_for_mode, CountMode, Item};
use crate::away::Away;
use crate::kitchen::Known;
use crate::map::Layout;
use crate::links::{self, Choice};
use crate::model::*;
use crate::text::{round_to, trim};
use crate::words::{self, decode_pair_code, spoken, Access, Server};
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use strum::VariantNames;
pub(crate) use turbo_screens::act;
use turbo_screens::{Act, Words};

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
    /// Let the person choose a PDF (or take the one shared to the app), send it to `url` and give the answer to `answer`.
    File,
    /// A timer is running that rings `at` this time, also when the app is not open; none when `at` is missing.
    Alarm,
    Ring,
    /// Ask Android whether notifications are allowed.
    AskNotify,
    Notify,
    /// The answer (`ok`, `speech`, `final`) to the voice question the host numbered `to`.
    Speak,
    /// Nothing is left to go back to.
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Topic { Status, Items, List, Kitchen, Layout, Recipes, Groups, Shops, Recipe(i64), Devices, Pairs }
impl Topic {
    fn path(self) -> String { match self { Topic::Status => "/api/status".into(), Topic::Items => "/api/items".into(), Topic::List => "/api/list".into(), Topic::Kitchen => "/api/kitchen".into(), Topic::Layout => "/api/layouts/pantry".into(), Topic::Recipes => "/api/recipes".into(), Topic::Groups => "/api/recipe-groups".into(), Topic::Shops => "/api/stores".into(), Topic::Recipe(id) => format!("/api/recipes/{id}"), Topic::Devices => "/api/devices".into(), Topic::Pairs => "/api/items/duplicates".into() } }
}
/// How to take a change back that did not get through.
pub(crate) enum Back { Nothing, Line(Entry, usize), Changed(Entry), Known(Vec<(i64, Option<Known>)>), Trip(String) }
/// What a good answer leads to.
pub(crate) enum Then { Nothing, Say(String), Undoable(String, Act), Load, Added(String), States(String), Trip(String), Health, Shop, Saved, Photo, Listed, Import, Linked(usize), Learned, Brought, Code, Knock(Server), Connect(Server), Close, Found(String) }
/// Why connecting did not work: a plain sentence, the one button that helps, and what somebody who helps wants to know.
#[derive(Clone, Debug)]
pub(crate) struct Shut { pub why: String, pub fix: &'static str, pub help: Act, pub detail: String }
struct Job { topics: Vec<Topic>, load: bool, back: Back, then: Then }

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Place { Recipe(i64), Cook(i64), Import, Edit(Option<i64>), Kitchen }
/// One line of a recipe on its way to the list. `moved`: the person put it on the other side.
#[derive(Clone, Debug)]
pub(crate) struct Line { pub item: Option<i64>, pub name: String, pub why: String, pub need: bool, pub qty: Option<f64>, pub unit: Option<String>, pub sure: bool, pub moved: bool }
#[derive(Clone, Debug)]
pub(crate) struct ItemForm { pub id: i64, pub mode: CountMode, pub unit: Option<String>, pub step: f64, pub usual: f64, pub min: f64, pub category: String, pub place: Option<String>, pub essential: bool, pub aliases: Vec<String>, pub more: bool }
#[derive(Clone, Debug)]
pub(crate) enum Sheet { For { recipe: i64, lines: Vec<Line> }, OnList(i64), Thing(i64), Finished { trip: String, bought: usize, learned: Option<String> }, Paste, Item(ItemForm), Groups(i64), Connect(Server), Pairing(Option<String>), Shop(i64), /** going away: whether nobody is at home, and for how many days */ Leaving { empty: bool, days: i64 }, /** coming home: what comes along */ Home, /** what was read from another app's list, before it is saved */ Bring(Vec<Value>) }
#[derive(Clone, Debug)]
pub(crate) struct Timer { pub id: u64, pub label: String, pub ends: Option<f64>, pub left: f64, pub rang: bool }
/// A recipe being written, changed or imported. `choices` go with `recipe.ingredients`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Draft { pub recipe: Recipe, pub choices: Vec<Choice>, pub warnings: Vec<String>, pub alternative: Option<Alternative>, pub picture: Option<String> }
#[derive(Default)]
pub(crate) struct Cook { pub at: usize, pub done: BTreeSet<usize>, pub all: bool }

#[derive(Default)]
pub struct Core {
    pub(crate) now: f64, pub(crate) offset: f64,
    pub(crate) server: Option<Server>, pub(crate) user: String, pub(crate) settings: Settings, pub(crate) look: Map<String, Value>,
    pub(crate) items: Vec<Item>, pub(crate) list: Vec<Entry>, pub(crate) recipes: Vec<Summary>, pub(crate) groups: Vec<Group>, pub(crate) shops: Vec<Shop>, pub(crate) opened: Vec<Recipe>, pub(crate) known_of: Vec<Known>, pub(crate) trips: Vec<Trip>, /// The shop being walked, and finished ones the server has not got yet.
    pub(crate) layout: Layout, pub(crate) walk: Walk, pub(crate) unsent: Vec<Walk>, pub(crate) away: Away, pub(crate) devices: Vec<Device>, pub(crate) pairs: Vec<Pair>,
    pub(crate) known: BTreeSet<Topic>, pub(crate) trouble: Option<String>,
    jobs: BTreeMap<u64, Job>, next: u64, again: BTreeSet<Topic>, deeds: Vec<Value>, alert: Option<String>,
    // ---- what is open
    pub(crate) tab: String, pub(crate) stack: Vec<Place>, pub(crate) sheet: Option<Sheet>, pub(crate) sheets: u64, pub(crate) find: BTreeMap<String, (String, u32)>, pub(crate) group: Option<i64>, /// The maps: whether they are open, what was tapped, how far round the kitchen is turned, and the part of the shop that is to trade places.
    pub(crate) shop_map: bool, pub(crate) spot: Option<String>, pub(crate) turn: usize, pub(crate) trading: bool, pub(crate) page: String,
    /// What the server found for the words typed: it also looks at ingredients of recipes this phone never opened.
    pub(crate) found: (String, Vec<i64>), pub(crate) servings: BTreeMap<i64, f64>, pub(crate) ticked: BTreeSet<(i64, usize)>, pub(crate) cook: Cook, pub(crate) timers: Vec<Timer>, pub(crate) draft: Option<Draft>, pub(crate) drafts: u64, pub(crate) busy: String, pub(crate) wrong: String, /// The server is older than this app can use.
    pub(crate) old: bool,
    /// Voice questions that wait for the server.
    pub(crate) asks: Vec<crate::voice::Ask>,
    /// On the way in: where to, whether TurboPantry answered there, why it did not work, and the moment of success before the app opens.
    pub(crate) joining: Option<Server>, pub(crate) met: bool, pub(crate) shut: Option<Shut>, pub(crate) entering: bool,
    /// A recipe on its way out: items still to make, then the recipe itself.
    saving: Option<(Recipe, Vec<Choice>)>,
}
const RECENT: usize = 40;
/// The way to the code, under "Where do I find it?".
pub(crate) const HOW: [&str; 3] = ["Open TurboPantry on your computer.", "Go to Settings, then Server, and choose Pair a device.", "Point this phone at the code it shows."];
/// How long to wait before each new try for the live stream, in milliseconds; the last one is for every try after it.
const TRIES: [u32; 6] = [1000, 2000, 4000, 8000, 16_000, 30_000];

impl Core {
    /// One question or event. Everything but `screen` answers with deeds.
    pub fn call(&mut self, name: &str, args: &str) -> String {
        let a: Value = serde_json::from_str(args).unwrap_or_default();
        if let Some(n) = a["now"].as_f64() { self.now = n; }
        if let Some(o) = a["offset"].as_f64() { self.offset = o; }
        match name {
            "hello" => return Self::hello(),
            "screen" => return serde_json::to_string(&self.window()).unwrap_or_default(),
            "start" => self.start(&a["kept"]),
            "act" => self.act(a["act"].as_str().unwrap_or(""), &a["of"], &a["value"], &a["fields"]),
            "answer" => self.answer(a["id"].as_u64().unwrap_or(0), a["status"].as_u64().unwrap_or(0), a["body"].as_str().unwrap_or("")),
            "event" => self.event(a["topic"].as_str().unwrap_or(""), a["by"].as_str(), a["seen"] == true),
            "wake" => if self.server.is_some() { self.load_all(); },
            "tick" => self.tick(),
            "link" => self.link(a["text"].as_str().unwrap_or(""), a["scanned"] == true),
            "code" => return json!({ "wrong": Self::read_code(a["text"].as_str().unwrap_or("")).err() }).to_string(),
            "back" => self.back(),
            "commands" => return Self::commands(),
            "voice" => self.voice(a["to"].as_u64().unwrap_or(0), a["command"].as_str().unwrap_or(""), &a["captures"]),
            "late" => self.late(a["to"].as_u64().unwrap_or(0)),
            _ => return json!({ "error": format!("no question {name}") }).to_string(),
        }
        json!({ "deeds": std::mem::take(&mut self.deeds) }).to_string()
    }

    /// What a painter has to know before the first page, asked for once: every word it says by itself, the look while nobody has chosen one, and how long a voice question may take (`patience`).
    fn hello() -> String {
        json!({ "words": Words { how: HOW.map(Into::into).into(), ..Words::of("TurboPantry") }, "look": { "style": "liquid", "palette": "purple", "follow": true }, "patience": crate::voice::WAIT }).to_string()
    }

    // ---------- the server ----------
    fn start(&mut self, kept: &Value) {
        fn read<T: DeserializeOwned>(v: &Value) -> Option<T> { serde_json::from_value(v.clone()).ok() }
        self.server = read(&kept["server"]); self.settings = read(&kept["settings"]).unwrap_or_default(); self.look = read(&kept["look"]).unwrap_or_default(); self.user = read(&kept["user"]).unwrap_or_default();
        if let Some(v) = read(&kept["items"]) { self.items = v; self.known.insert(Topic::Items); }
        if let Some(v) = read(&kept["list"]) { self.list = v; self.known.insert(Topic::List); }
        if let Some(v) = read(&kept["recipes"]) { self.recipes = v; self.known.insert(Topic::Recipes); }
        self.groups = read(&kept["groups"]).unwrap_or_default(); self.shops = read(&kept["shops"]).unwrap_or_default(); self.opened = read(&kept["opened"]).unwrap_or_default();
        if let Some(v) = read(&kept["kitchen"]) { self.take_facts(v); self.known.insert(Topic::Kitchen); }
        self.layout = read(&kept["layout"]).unwrap_or_default(); self.walk = read(&kept["walk"]).unwrap_or_default(); self.unsent = read(&kept["unsent"]).unwrap_or_default(); self.away = read(&kept["away"]).unwrap_or_default(); self.hide_bought();
        if self.server.is_some() { self.listen(); self.load_all(); }
    }
    pub(crate) fn deed(&mut self, d: Deed, mut more: Value) {
        // what may end in a message says how long that stays; longer when it can be undone
        if matches!(d, Deed::Say | Deed::Ring | Deed::Copy | Deed::Open) { more["seconds"] = json!(turbo_screens::say("", (!more["undo"].is_null()).then(Act::default)).seconds); }
        more["do"] = json!(d); self.deeds.push(more);
    }
    pub(crate) fn keep(&mut self, key: &str, value: Value) { self.deed(Deed::Keep, json!({ "key": key, "value": value })); }
    fn keep_settings(&mut self) { let v = json!(self.settings); self.keep("settings", v); }
    pub(crate) fn say(&mut self, text: impl Into<String>) { let t: String = text.into(); self.deed(Deed::Say, json!({ "text": t })); }
    /// Where a request goes and what it carries to be let in, also past Cloudflare Access.
    fn way(s: &Server, path: &str) -> (String, Value) {
        let mut h = json!({ "Authorization": format!("Bearer {}", s.token), "Accept": "application/json" });
        if let Some(a) = &s.access { h["CF-Access-Client-Id"] = json!(a.id); h["CF-Access-Client-Secret"] = json!(a.secret); }
        (format!("{}{path}", s.url), h)
    }
    fn listen(&mut self) { if let Some(s) = &self.server { let (url, headers) = Self::way(s, "/api/events");
        // pictures are open to whoever Cloudflare lets in: they need its two headers and never the sign-in
        let pictures: Map<String, Value> = headers.as_object().into_iter().flatten().filter(|h| h.0.starts_with("CF-")).map(|(k, v)| (k.clone(), v.clone())).collect();
        self.deed(Deed::Listen, json!({ "url": url, "headers": headers, "pictures": pictures, "tries": TRIES })); } }
    fn request(&mut self, to: &Server, method: &str, path: &str, body: Value, turn: bool, job: Job) {
        self.next += 1; let (url, headers) = Self::way(to, path);
        self.deed(Deed::Request, json!({ "id": self.next, "method": method, "url": url, "headers": headers, "body": if body.is_null() { Value::Null } else { json!(body.to_string()) }, "turn": turn }));
        self.jobs.insert(self.next, job);
    }
    pub(crate) fn send(&mut self, method: &str, path: &str, body: Value, topics: &[Topic], back: Back, then: Then) {
        let Some(s) = self.server.clone() else { return }; self.request(&s, method, path, body, true, Job { topics: topics.to_vec(), load: false, back, then });
    }
    fn load_all(&mut self) { self.knock(); self.send_trips(); for t in [Topic::List, Topic::Items, Topic::Kitchen, Topic::Layout, Topic::Recipes, Topic::Groups, Topic::Shops, Topic::Status] { self.load(t); } if let Some(Place::Recipe(id) | Place::Cook(id)) = self.stack.last() { self.load(Topic::Recipe(*id)); } }
    /// A finished shop on its way to the server.
    pub(crate) fn sending(&self, trip: &str) -> bool { self.jobs.values().any(|j| matches!(&j.back, Back::Trip(t) if t == trip)) }
    pub(crate) fn changing(&self, t: Topic) -> bool { self.jobs.values().any(|j| !j.load && j.topics.contains(&t)) }
    pub(crate) fn fetching(&self, t: Topic) -> bool { self.jobs.values().any(|j| j.load && j.topics.contains(&t)) }
    /// The number of the last request.
    pub(crate) fn next(&self) -> u64 { self.next }
    pub(crate) fn load(&mut self, t: Topic) {
        if self.changing(t) { return; } // it is fetched when that is through
        if self.fetching(t) { self.again.insert(t); return; }
        let Some(s) = self.server.clone() else { return }; self.request(&s, "GET", &t.path(), Value::Null, false, Job { topics: vec![t], load: true, back: Back::Nothing, then: Then::Load });
    }

    fn answer(&mut self, id: u64, status: u64, body: &str) {
        let Some(job) = self.jobs.remove(&id) else { return };
        let v: Option<Value> = serde_json::from_str(body).ok(); let good = (200..300).contains(&status) && v.is_some(); let v = v.unwrap_or_default();
        if job.load {
            let t = job.topics[0]; let once_more = self.again.remove(&t);
            if good { self.trouble = None; if !self.changing(t) && !once_more { self.take(t, v); } } else if status == 404 && matches!(t, Topic::Recipe(_)) { self.gone(t); } else if t != Topic::Devices && t != Topic::Pairs { self.trouble = Some(if status == 0 { AWAY.into() } else { problem(status, &v) }); }
            if once_more { self.load(t); } else if !good || !self.changing(t) { self.fetched(t, good); }
            return;
        }
        if !good { if let Then::Knock(s) | Then::Connect(s) = &job.then { let s = s.clone(); return self.shut(&s, status, &v); } }
        if let (0, Back::Trip(_)) = (status, &job.back) { return; } // no connection: it is kept, and sent when there is one
        let why = (!good).then(|| if status == 404 && matches!(job.then, Then::Listed) { "Update your server first: it cannot read lists yet.".into() } else { problem(status, &v) }); self.came_back(id, why.as_deref(), &v);
        match why { None => self.follow(job.then, v), Some(why) => { self.undo(job.back); self.failed(job.then, why); } }
        for t in job.topics { self.load(t); }
    }
    fn failed(&mut self, then: Then, why: String) {
        self.busy.clear();
        match then {
            Then::Knock(_) | Then::Connect(_) | Then::Import | Then::Saved | Then::Linked(_) | Then::Close | Then::Code => { self.wrong = why; self.saving = None; }
            Then::Found(_) | Then::Health => {} // what the phone knows is there already
            Then::Learned => self.save_on(), // a wording that could not be remembered is no reason to lose the recipe
            _ => self.say(why),
        }
    }
    fn undo(&mut self, b: Back) {
        match b {
            Back::Nothing => {}
            Back::Line(e, at) => if !self.list.iter().any(|x| x.id == e.id) { let at = at.min(self.list.len()); self.list.insert(at, e); },
            Back::Changed(was) => if let Some(e) = self.list.iter_mut().find(|e| e.id == was.id) { *e = was; },
            Back::Known(was) => for (id, k) in was { self.known_of.retain(|x| x.item_id != id); if let Some(k) = k { self.known_of.push(k); } },
            Back::Trip(id) => self.trip_failed(&id),
        }
    }
    /// What the server says now.
    fn take(&mut self, t: Topic, v: Value) {
        fn read<T: DeserializeOwned>(v: &Value, into: &mut T) -> bool { match serde_json::from_value(v.clone()) { Ok(x) => { *into = x; true } Err(_) => false } }
        let before = if t == Topic::List { std::mem::take(&mut self.list) } else { vec![] };
        let (key, ok) = match t {
            Topic::Items => ("items", read(&v, &mut self.items)), Topic::List => ("list", read(&v, &mut self.list)), Topic::Kitchen => ("kitchen", { let mut f = Facts::default(); let ok = read(&v, &mut f); if ok { self.take_facts(f); } ok }), Topic::Layout => ("layout", read(&v, &mut self.layout)), Topic::Recipes => ("recipes", read(&v, &mut self.recipes)), Topic::Groups => ("groups", read(&v, &mut self.groups)), Topic::Shops => ("shops", read(&v, &mut self.shops)),
            Topic::Devices => ("", read(&v, &mut self.devices)), Topic::Pairs => ("", read(&v, &mut self.pairs)),
            Topic::Status => { self.user = v["user"].as_str().unwrap_or("").into(); let u = json!(self.user); self.keep("user", u); ("", true) }
            Topic::Recipe(_) => { let mut r = Recipe::default(); if read(&v, &mut r) { self.remember(r); } ("", true) }
        };
        if !ok { if t == Topic::List { self.list = before; } self.trouble = Some(NOT_OURS.into()); return; }
        if t == Topic::List { self.hide_bought(); }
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
            "kitchen" => self.load(Topic::Kitchen),
            "items" => { self.load(Topic::Items); self.load(Topic::Kitchen); if self.page == "duplicates" { self.load(Topic::Pairs); } }
            "list" => { self.alert = by.filter(|b| self.settings.notify && !seen && *b != self.user && !self.user.is_empty()).map(Into::into); self.load(Topic::List); }
            "recipes" => { self.load(Topic::Recipes); self.load(Topic::Groups); if let Some(Place::Recipe(id) | Place::Cook(id)) = self.stack.last() { self.load(Topic::Recipe(*id)); } }
            "stores" => self.load(Topic::Shops),
            "layouts" => self.load(Topic::Layout),
            _ => {}
        }
    }
    /// "Sam added Milk and Eggs", when the list changed while nobody was looking.
    fn tell(&mut self, before: &[Entry]) {
        let Some(by) = self.alert.take() else { return };
        let names = |a: &[Entry], b: &[Entry]| a.iter().filter(|e| !b.iter().any(|x| x.id == e.id)).map(|e| title_case(&e.name)).collect::<Vec<_>>();
        let say = |verb: &str, n: Vec<String>| (!n.is_empty()).then(|| format!("{verb} {}{}", n.iter().take(2).cloned().collect::<Vec<_>>().join(" and "), if n.len() > 2 { format!(" and {} more", n.len() - 2) } else { String::new() }));
        let what: Vec<String> = [say("added", names(&self.list, before)), say("took off", names(before, &self.list))].into_iter().flatten().collect();
        if !what.is_empty() { self.deed(Deed::Notify, json!({ "kind": "Shopping list", "title": "Shopping list", "text": format!("{by} {}", what.join(", ")) })); }
    }

    // ---------- helpers ----------
    pub(crate) fn item(&self, id: i64) -> Option<&Item> { self.items.iter().find(|i| i.id == id) }
    pub(crate) fn recipe(&self, id: i64) -> Option<&Recipe> { self.opened.iter().find(|r| r.id == id) }
    /// How many times the recipe is made: by its servings, or in batches when it does not say.
    pub(crate) fn factor(&self, r: &Recipe) -> f64 { let base = r.servings.filter(|s| *s > 0.0).unwrap_or(1.0); self.servings.get(&r.id).map(|s| s / base).unwrap_or(1.0) }
    pub(crate) fn tab(&self) -> &str { if self.tab.is_empty() { "shop" } else { &self.tab } }
    pub(crate) fn typed(&self) -> &str { let k = self.find_key(); self.find.get(&k).map(|f| trim(&f.0)).unwrap_or("") }
    pub(crate) fn find_key(&self) -> String { if self.tab() == "settings" { format!("settings {}", self.page) } else { self.tab().into() } }
    pub(crate) fn set_find(&mut self, t: &str) { let k = self.find_key(); let f = self.find.entry(k).or_default(); f.0 = t.into(); f.1 += 1; }
    pub(crate) fn open_sheet(&mut self, s: Sheet) { self.sheets += 1; self.sheet = Some(s); }
    // ---------- time ----------
    fn tick(&mut self) {
        let now = self.now;
        let rung: Vec<String> = self.timers.iter_mut().filter(|t| !t.rang && t.ends.is_some_and(|e| e <= now)).map(|t| { t.rang = true; t.label.clone() }).collect();
        if !rung.is_empty() { for l in rung { let sound = self.settings.timer_sound; self.deed(Deed::Ring, json!({ "text": format!("Timer done: {l}"), "sound": sound })); } self.alarm(); }
    }
    fn alarm(&mut self) { let first = self.timers.iter().filter(|t| !t.rang).filter_map(|t| t.ends.map(|e| (e, t.label.clone()))).min_by(|a, b| a.0.total_cmp(&b.0)); let sound = self.settings.timer_sound; self.deed(Deed::Alarm, match first { Some((at, l)) => json!({ "at": at, "text": format!("Timer done: {l}"), "sound": sound, "kind": if sound { "Timers" } else { "Timers without sound" } }), None => json!({}) }); }
    /// When the screen has to be asked for again by itself.
    pub(crate) fn wait(&self) -> Option<f64> { self.timers.iter().filter(|t| !t.rang).filter_map(|t| t.ends.map(|e| self.now + (e - self.now).max(1.0) % 1000.0 + 1.0)).min_by(f64::total_cmp) }

    // ---------- going about ----------
    fn back(&mut self) {
        if self.entering { return; }
        if self.shut.is_some() || self.joining.is_some() { self.put_away(); return; }
        if self.sheet.is_some() { self.close(); }
        else if self.stack.pop().is_some() { self.left(); }
        else if self.server.is_some() && !self.typed().is_empty() { self.set_find(""); }
        else if self.trading { self.trading = false; }
        else if self.shop_map && self.tab() == "shop" { self.shop_map = false; self.spot = None; }
        else { self.deed(Deed::Leave, json!({})); }
    }
    /// What belongs to a page goes with it.
    fn left(&mut self) { self.wrong.clear(); self.busy.clear(); if !self.stack.iter().any(|p| matches!(p, Place::Import | Place::Edit(_))) { self.draft = None; self.saving = None; } }
    pub(crate) fn close(&mut self) { self.sheet = None; self.wrong.clear(); }
    /// The address and the token in a code, or what is wrong with it.
    fn read_code(text: &str) -> Result<Server, String> {
        let code = text.split(['?', '&']).find_map(|p| p.strip_prefix("pair=")).map(percent).unwrap_or_else(|| trim(text).into());
        match decode_pair_code(&code) { Some(s) if !s.url.is_empty() => Ok(s), Some(_) => Err("Something is missing from that code. Make a new one on your computer.".into()), None if code.starts_with("TP1-") => Err("That code isn't complete, or a letter is wrong. Copying it is easier than typing.".into()), None => Err("That is not a TurboPantry code. They start with TP1.".into()) }
    }
    /// A link from another app, or what the camera read: a pairing code, or a recipe to import.
    fn link(&mut self, text: &str, scanned: bool) {
        match Self::read_code(text) {
            // scanned on the first screen: that is what they came for. Anything else is asked about first, because somebody else may have sent it
            Ok(s) => { if scanned && self.server.is_none() { self.connect(s); } else { self.open_sheet(Sheet::Connect(s)); } return; }
            Err(why) if scanned && self.server.is_none() => { self.shut = Some(Shut { why, fix: "Scan again", help: act("scan"), detail: String::new() }); return; }
            Err(why) if text.contains("pair=") || trim(text).starts_with("TP1-") => { self.say(why); return; }
            Err(_) => {}
        }
        let url = text.split(char::is_whitespace).find(|w| w.starts_with("http://") || w.starts_with("https://"));
        if self.server.is_none() || trim(text).is_empty() { self.say(if self.server.is_none() { "Connect this phone first, then share it again" } else { "There was nothing in that" }); return; }
        self.sheet = None; self.stack = vec![Place::Import]; self.draft = None; self.drafts += 1; self.wrong.clear();
        if let Some(u) = url { self.import(json!({ "url": u })); } else { self.import(json!({ "text": text })); }
    }
    fn import(&mut self, body: Value) {
        self.busy = "Reading…".into(); self.wrong.clear(); self.draft = None;
        if let Some(s) = self.server.clone() { self.request(&s, "POST", "/api/import", body, false, Job { topics: vec![], load: false, back: Back::Nothing, then: Then::Import }); }
    }
    fn connect(&mut self, s: Server) {
        self.close(); self.busy.clear(); self.shut = None; self.met = false; self.joining = Some(s.clone());
        self.request(&s, "GET", "/api/health", Value::Null, false, Job { topics: vec![], load: false, back: Back::Nothing, then: Then::Knock(s.clone()) });
    }
    fn put_away(&mut self) { self.shut = None; self.joining = None; }
    /// Whether the server can do what this app needs. A phone that was paired before learns it here.
    fn knock(&mut self) { if let Some(s) = self.server.clone() { self.request(&s, "GET", "/api/health", Value::Null, false, Job { topics: vec![], load: false, back: Back::Nothing, then: Then::Health }); } }
    /// What stands in the way of connecting, and what to do about it. The sentence and the button are for anybody; the detail is for whoever set the server up.
    fn shut(&mut self, s: &Server, status: u64, v: &Value) {
        if self.joining.as_ref() != Some(s) { return; } // they went back
        let (scan, again) = (("Scan a new code", act("scan")), ("Try again", act("retry")));
        let (why, (fix, help), detail) = match status {
            0 if words::only_at_home(&s.url) => ("Your kitchen didn't answer. Is this phone on the wifi at home?".into(), again, format!("Nothing answered at {}. That address only works at home, not on mobile data.", s.url)),
            0 => ("Your kitchen didn't answer. Is this phone online, and the computer with TurboPantry on?".into(), again, format!("Nothing answered at {}.", s.url)),
            300..=399 | 403 if v.is_null() => if s.access.is_some() { ("This code isn't let in any more. Make a new one on your computer.".into(), scan, "Cloudflare Access refused the service token. Check in Cloudflare that it still exists and that its policy is Service Auth.".into()) } else { ("Something is missing from this code. Make a new one on your computer.".into(), scan, "This address is behind Cloudflare Access, and the code has no service token in it. In TurboPantry in your browser, open Settings > Server > Pair a device: it asks for the token when it is needed.".into()) },
            401 => ("This code doesn't work any more. Make a new one on your computer.".into(), scan, format!("{} answered, but does not know this sign-in.", s.url)),
            200..=299 if v["name"] == "TurboPantry" => ("TurboPantry on your computer needs an update first. Open it there, then choose Settings, Server and Update server.".into(), again, format!("{OLD} If the button is missing or fails, run this on the machine TurboPantry is on:\n{UPDATE}")),
            200..=299 => ("That code leads to something else, not to TurboPantry.".into(), scan, format!("Something answered at {}, but it is not TurboPantry.", s.url)),
            _ => ("Your kitchen answered, but something is wrong there. Try again in a moment.".into(), again, problem(status, v)),
        };
        self.shut = Some(Shut { why, fix, help, detail });
    }
    /// Everything of the other server goes. The look stays.
    fn forget(&mut self) {
        let (settings, look, now, offset, next) = (std::mem::take(&mut self.settings), std::mem::take(&mut self.look), self.now, self.offset, self.next); let deeds = std::mem::take(&mut self.deeds);
        *self = Core { settings: Settings { store: None, ..settings }, look, now, offset, next, deeds, ..Core::default() };
        for k in ["server", "user", "items", "list", "kitchen", "layout", "walk", "unsent", "away", "recipes", "groups", "shops", "opened"] { self.keep(k, Value::Null); }
        self.keep_settings(); self.deed(Deed::Hush, json!({})); self.alarm();
    }

    fn follow(&mut self, then: Then, v: Value) {
        match then {
            Then::Nothing | Then::Load => {}
            Then::Say(t) => self.say(t),
            Then::Undoable(t, a) => self.deed(Deed::Say, json!({ "text": t, "undo": a })),
            Then::Added(t) => { let undo: Vec<Value> = v["added"].as_array().into_iter().flatten().map(|a| json!([a["entry"]["id"], a["isNew"], a["was"]])).collect(); let t = if t.is_empty() { format!("{} on the list", undo.len()) } else { t }; self.deed(Deed::Say, json!({ "text": t, "undo": act("unadd").of(undo) })); }
            Then::States(t) => if !t.is_empty() { self.deed(Deed::Say, json!({ "text": t, "undo": act("unstate").of(v) })); },
            Then::Health => { let old = v["name"] == "TurboPantry" && too_old(&v); if self.old && !old { self.old = false; self.load_all(); } self.old = old; }
            Then::Shop => { self.settings.store = v["id"].as_i64(); self.keep_settings(); let n = v["name"].as_str().unwrap_or("").to_string(); self.say(format!("You are at {n}")); }
            Then::Trip(id) => { self.unsent.retain(|w| w.id != id); self.keep_trips(); }
            Then::Saved => { self.busy.clear(); let mut r: Recipe = serde_json::from_value(v).unwrap_or_default(); if r.group_ids.is_empty() { if let Some(o) = self.recipe(r.id) { r.group_ids = o.group_ids.clone(); } } let id = r.id; self.remember(r); self.stack.retain(|p| !matches!(p, Place::Import | Place::Edit(_))); self.left(); if !self.stack.contains(&Place::Recipe(id)) { self.stack.push(Place::Recipe(id)); } }
            Then::Listed => if let Some(t) = v["things"].as_array() { self.open_sheet(Sheet::Bring(t.clone())); },
            Then::Photo => { self.busy.clear(); if let (Some(d), Some(p)) = (&mut self.draft, v["path"].as_str()) { d.picture = Some(p.into()); } }
            Then::Import => { self.busy.clear(); let i: Import = serde_json::from_value(v).unwrap_or_default(); let choices = i.recipe.ingredients.iter().map(|x| links::guess(x, &self.items)).collect(); self.drafts += 1; self.draft = Some(Draft { picture: i.recipe.image_url.clone(), recipe: i.recipe, choices, warnings: i.warnings, alternative: i.alternative }); }
            Then::Linked(i) => { if let (Some((r, c)), Some(id)) = (&mut self.saving, v["id"].as_i64()) { r.ingredients[i].item_id = Some(id); c[i] = Choice::Item { id, alias: false }; } self.save_on(); }
            Then::Learned => self.save_on(),
            Then::Brought => if let Some(id) = v["id"].as_i64() { self.brought(vec![id]); },
            Then::Code => { self.busy.clear(); if let Some(c) = v["code"].as_str() { self.open_sheet(Sheet::Pairing(Some(c.into()))); } }
            Then::Knock(s) => {
                if v["name"] != "TurboPantry" || too_old(&v) { return self.shut(&s, 200, &v); }
                if self.joining.as_ref() != Some(&s) { return; } self.met = true;
                self.request(&s, "GET", "/api/status", Value::Null, false, Job { topics: vec![], load: false, back: Back::Nothing, then: Then::Connect(s.clone()) });
            }
            Then::Connect(s) => {
                if !v["user"].is_string() { return self.shut(&s, 200, &Value::Null); } if self.joining.as_ref() != Some(&s) { return; }
                self.forget(); let k = json!(s); self.server = Some(s); self.keep("server", k); self.take(Topic::Status, v); self.tab = "shop".into(); self.keep_settings(); self.listen(); self.load_all(); self.entering = true;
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
            "tab" => { let same = self.tab() == word; self.close(); self.stack.clear(); self.left(); self.set_find(""); self.spot = None; self.trading = false; if !same { self.tab = word.into(); self.set_find(""); } if self.tab == "settings" { self.page_opened(); } }
            "settings" => { self.close(); self.stack.clear(); self.left(); self.tab = "settings".into(); self.page_opened(); }
            "back" => self.back(),
            "close" => self.close(),
            "find" => { let k = self.find_key(); self.find.entry(k).or_default().0 = word.into(); if self.tab() == "cook" { self.search(); } }
            "page" => { self.page = word.into(); self.page_opened(); }
            "link" => self.link(word, false),
            "enter" => self.enter(),
            "store" => { self.settings.store = of.as_i64(); self.keep_settings(); }
            "removeLine" => { self.close(); self.take_off(id); }
            // ---- one item
            "itemAll" => self.item_form(id, true),
            "form" => self.form(of, value, &field("alias")),
            "saveItem" => self.save_item(fields),
            "deleteItem" => { let t = self.item(id).map(Item::title).unwrap_or_default(); self.close(); self.items.retain(|i| i.id != id); self.send("DELETE", &format!("/api/items/{id}"), Value::Null, &[Topic::Items, Topic::List], Back::Nothing, Then::Say(format!("Deleted {t}"))); }
            "merge" => { let (from, into) = (of[0].as_i64().unwrap_or(0), of[1].as_i64().unwrap_or(0)); let t = self.item(into).map(Item::title).unwrap_or_default(); self.pairs.retain(|p| ![p.a.id, p.b.id].contains(&from)); self.send("POST", &format!("/api/items/{from}/merge"), json!({ "into": into }), &[Topic::Pairs, Topic::Items, Topic::List], Back::Nothing, Then::Say(format!("Merged into {t}"))); }
            "different" => { let (a, b) = (of[0].as_i64().unwrap_or(0), of[1].as_i64().unwrap_or(0)); self.pairs.retain(|p| (p.a.id, p.b.id) != (a, b)); self.send("POST", "/api/items/duplicates/dismiss", json!({ "a": a, "b": b }), &[Topic::Pairs], Back::Nothing, Then::Nothing); }
            // ---- recipes
            "group" => { let g = word.parse().ok(); self.group = if self.group == g { None } else { g }; }
            "recipe" => { self.stack.push(Place::Recipe(id)); self.load(Topic::Recipe(id)); }
            "deleteRecipe" => { self.stack.clear(); self.sheet = None; self.opened.retain(|r| r.id != id); self.recipes.retain(|r| r.id != id); self.send("DELETE", &format!("/api/recipes/{id}"), Value::Null, &[Topic::Recipes, Topic::Groups], Back::Nothing, Then::Say("Recipe deleted".into())); }
            "servings" => { let (id, by) = pair(of); if let Some(r) = self.recipe(id) { let known = r.servings.is_some_and(|s| s > 0.0); let q = r.servings.filter(|s| *s > 0.0).unwrap_or(1.0) * self.factor(r); if let Some(n) = amount(q, by, value) { self.servings.insert(id, n.clamp(if known { 1.0 } else { 0.5 }, 1000.0)); } } }
            "amounts" => { if word == "off" { self.settings.show_quantities = false; } else { self.settings.show_quantities = true; self.settings.unit_mode = UnitMode::ALL.iter().find(|m| m.1 == word).map(|m| m.0).unwrap_or_default(); } self.keep_settings(); }
            "tick" => { let k = (of[0].as_i64().unwrap_or(0), of[1].as_u64().unwrap_or(0) as usize); if !self.ticked.remove(&k) { self.ticked.insert(k); } }
            "cook" => { if self.recipe(id).is_some() { self.cook = Cook::default(); self.stack.push(Place::Cook(id)); } }
            "allIngredients" => self.cook.all = !self.cook.all,
            "step" => { let n = id.max(0) as usize; self.cook.at = n; if !self.cook.done.remove(&n) { self.cook.done.insert(n); } }
            "turn" => { let last = match self.stack.last() { Some(Place::Cook(r)) => self.recipe(*r).map_or(0, |r| r.steps.len().saturating_sub(1)), _ => 0 }; let c = &mut self.cook; if id > 0 && c.at < last { c.done.insert(c.at); c.at += 1; } else if id < 0 && c.at > 0 { c.at -= 1; c.done.remove(&c.at); } }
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
            "bringFile" => if let Some(s) = self.server.clone() { self.next += 1; let (url, headers) = Self::way(&s, "/api/list/pdf"); self.jobs.insert(self.next, Job { topics: vec![], load: false, back: Back::Nothing, then: Then::Listed }); let id = self.next; self.deed(Deed::File, json!({ "id": id, "url": url, "headers": headers })); },
            "photo" => if let Some(s) = self.server.clone() { self.next += 1; let (url, headers) = Self::way(&s, "/api/images"); self.jobs.insert(self.next, Job { topics: vec![], load: false, back: Back::Nothing, then: Then::Photo }); let id = self.next; self.deed(Deed::Photo, json!({ "id": id, "url": url, "headers": headers })); },
            "noPhoto" => if let Some(d) = &mut self.draft { d.picture = None; },
            // ---- timers
            "timer" => { let s = value_of(of, "seconds"); self.next += 1; self.timers.push(Timer { id: self.next, label: format!("{} · {}", spoken(s), of["label"].as_str().unwrap_or("")), ends: Some(self.now + s * 1000.0), left: s, rang: false }); self.deed(Deed::AskNotify, json!({})); self.alarm(); }
            "pause" => { let now = self.now; if let Some(t) = self.timers.iter_mut().find(|t| t.id == id as u64) { match t.ends.take() { Some(e) => t.left = ((e - now) / 1000.0).ceil().max(0.0), None => t.ends = Some(now + t.left * 1000.0) } } self.alarm(); }
            "longer" => { let now = self.now; if let Some(t) = self.timers.iter_mut().find(|t| t.id == id as u64) { if let Some(e) = &mut t.ends { *e = e.max(now) + 60_000.0; } else { t.left += 60.0; } t.rang = false; } self.alarm(); }
            "stop" => { self.timers.retain(|t| t.id != id as u64); self.alarm(); }
            // ---- settings
            "look" => { self.look.insert(of.as_str().unwrap_or("").into(), value.clone()); let v = json!(self.look); self.keep("look", v); }
            "set" => { let on = value == true; match of.as_str().unwrap_or("") { "steps" => self.settings.step_quantities = if value.is_boolean() { on } else { !self.settings.step_quantities }, "sound" => { self.settings.timer_sound = on; self.alarm(); } "notify" => { self.settings.notify = on; if on { self.deed(Deed::AskNotify, json!({})); } } _ => {} } self.keep_settings(); }
            "shop" => self.open_sheet(Sheet::Shop(id)),
            "newShopSheet" => self.open_sheet(Sheet::Shop(0)),
            "newShop" => { let n = of.as_str().map_or_else(|| field("shop"), Into::into); if !n.is_empty() { self.drafts += 1; self.close(); self.send("POST", "/api/stores", json!({ "name": n, "order": [] }), &[Topic::Shops], Back::Nothing, Then::Shop); } }
            "deleteShop" => { self.close(); if self.settings.store == Some(id) { self.settings.store = None; self.keep_settings(); } self.shops.retain(|s| s.id != id); self.send("DELETE", &format!("/api/stores/{id}"), Value::Null, &[Topic::Shops], Back::Nothing, Then::Nothing); }
            "scan" => self.deed(Deed::Scan, json!({})),
            "pair" => match Self::read_code(&field("code")) { Ok(s) => self.connect(s), Err(w) => self.wrong = w },
            "retry" => if let Some(s) = self.joining.clone() { self.connect(s); },
            "stay" => self.put_away(),
            "entered" => { self.entering = false; if let (Some(l), None) = (value.as_str(), self.look.get("style")) { self.look.insert("style".into(), json!(l)); let v = json!(self.look); self.keep("look", v); } }
            "signIn" => { let access = Some(Access { id: field("accessId"), secret: field("accessSecret") }).filter(|a| !a.id.is_empty() && !a.secret.is_empty()); match words::tidy_address(&field("address")) { Some(url) if !url.is_empty() && !field("token").is_empty() => self.connect(Server { url, token: field("token"), access }), _ => self.wrong = "It needs the address, starting with http:// or https://, and the token.".into() } }
            "connect" => if let Some(Sheet::Connect(s)) = self.sheet.take() { self.connect(s); },
            "rename" => { let n = field("me"); if !n.is_empty() && n != self.user { self.send("PUT", "/api/me", json!({ "name": n }), &[Topic::Status], Back::Nothing, Then::Say(format!("You are {n} now"))); } }
            "pairing" => self.open_sheet(Sheet::Pairing(None)),
            "makeCode" => { let (l, a) = (field("device"), field("address")); match words::tidy_address(&a) { Some(a) if !a.is_empty() => { self.busy = "Making a code…".into(); let mut b = json!({ "address": a, "label": if l.is_empty() { "Paired device".into() } else { l } }); if let Some(x) = self.server.as_ref().and_then(|s| s.access.clone()) { b["accessId"] = json!(x.id); b["accessSecret"] = json!(x.secret); } self.send("POST", "/api/pair", b, &[Topic::Devices], Back::Nothing, Then::Code); } _ => self.wrong = "The address starts with http:// or https://".into() } }
            "copy" => self.deed(Deed::Copy, json!({ "text": value.as_str().map_or(of.clone(), |v| json!(v)), "said": "Copied" })),
            "removeDevice" => { self.devices.retain(|d| d.id != id); self.send("DELETE", &format!("/api/devices/{id}"), Value::Null, &[Topic::Devices], Back::Nothing, Then::Nothing); }
            "disconnect" => self.forget(),
            "open" => self.deed(Deed::Open, json!({ "url": of })),
            _ => if !self.home_act(name, of, value, fields) { self.say(format!("Nothing does {name} yet")); },
        }
    }
    fn search(&mut self) {
        let q = self.typed().to_string(); if q.chars().count() < 2 { return; } self.look_up(&q.clone(), Then::Found(q));
    }
    /// Lets the server look for recipes; the number of the request.
    pub(crate) fn look_up(&mut self, q: &str, then: Then) -> u64 {
        let Some(s) = self.server.clone() else { return 0 };
        self.request(&s, "GET", &format!("/api/recipes?q={}", q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>()), Value::Null, false, Job { topics: vec![], load: false, back: Back::Nothing, then }); self.next
    }
    fn page_opened(&mut self) { match self.page.as_str() { "duplicates" => self.load(Topic::Pairs), "server" => { self.load(Topic::Devices); self.load(Topic::Status); } _ => {} } }

    // ---- one item
    pub(crate) fn item_form(&mut self, id: i64, more: bool) { if let Some(i) = self.item(id).cloned() { self.open_sheet(Sheet::Item(ItemForm { id, mode: i.mode, unit: i.unit, step: i.step, usual: i.default_qty, min: i.min_qty, category: i.category, place: i.place, essential: i.essential, aliases: i.aliases, more })); } }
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

/// The app needs what the server can do since it keeps the facts about the kitchen; the server says so itself.
fn too_old(health: &Value) -> bool { !health["features"].as_array().is_some_and(|f| f.iter().any(|x| x == "kitchen")) }
pub(crate) const OLD: &str = "Your TurboPantry server is older than this app and has to be updated first.";
/// Finds the program and the account it belongs to by itself, whatever folder and account the installer used, and needs no rights of that account.
pub(crate) const UPDATE: &str = "APP=$(dirname \"$(dirname \"$(systemctl show -p WorkingDirectory --value turbopantry)\")\"); sudo -u \"$(stat -c %U \"$APP\")\" -H bash \"$APP/scripts/update.sh\" --live && sudo systemctl restart turbopantry";
pub(crate) const AWAY: &str = "The server could not be reached.";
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
pub(crate) fn pair(of: &Value) -> (i64, Option<f64>) { (of[0].as_i64().unwrap_or(0), of[1].as_f64()) }
fn value_of(v: &Value, k: &str) -> f64 { v[k].as_f64().unwrap_or(0.0) }
/// One more, one less, or what was typed. None when that was no number.
pub(crate) fn amount(now: f64, by: Option<f64>, value: &Value) -> Option<f64> { match by { Some(b) => Some(round_to(now + b, 1000.0)), None => value.as_f64().or_else(|| parse_quantity(value.as_str()?)).filter(|n| *n <= 1e7).map(|n| round_to(n, 1000.0)) } }
/// "%2B" is "+".
fn percent(s: &str) -> String {
    let b = s.as_bytes(); let (mut out, mut i) = (vec![], 0);
    while i < b.len() { match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'%', Some(x)) => { out.push(x); i += 3; } (c, _) => { out.push(c); i += 1; } } }
    String::from_utf8_lossy(&out).into_owned()
}
