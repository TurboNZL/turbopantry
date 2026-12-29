//! What somebody asks TurboPantry through TurboSuite's voice, and what is said back. The suite listens and speaks; which commands there are, what they do and every
//! word of the answer is decided here. Three promises: a thing is said to be done only when the server has it, a near match is asked about and never picked, and a
//! guess about the kitchen says "probably", as on the screen.
//!
//! Before it answers it fetches what the answer is about, because the phone may not have looked for days. Without a server it reads what the phone has and says so.
use crate::app::{Core, Deed, Then, Topic, AWAY, OLD};
use crate::items::{guess_category, item_key, name_tokens, parse_quick_add, search_items, title_case, Item};
use crate::kitchen::{State, Status};
use crate::text::{capital, trim};
use crate::amounts;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// How long the host waits before it calls `late`, in milliseconds. The suite gives up after 6 seconds, and starting the app takes some of them.
pub const WAIT: u32 = 4000;
/// How many things are read aloud before "and 4 more".
const ALOUD: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command { Add, /** on the list, and marked as out in the kitchen */ Out, /** the same, as running low */ Low, Remove, Have, List, Soon, Recipe }
/// Id, whether it tells what the household has (never offered to an online assistant), and its sentences: `(a|b)` one of these, `?` may be left out, `.x.` free text.
/// They were tried in TurboSuite against the sentences of the other apps (its native/core/tests/pantry.json): a list or tasks without "shopping" or "grocery" are
/// TurboKeep's, and "we need to leave" is nobody's.
const COMMANDS: [(Command, &str, bool, &[&str]); 8] = [
    (Command::Add, "add_item", false, &["(add|put) .item. (to|on) (my|the|our)? (shopping list|shopping|groceries|grocery list)", "we need (to buy|to get|some|more) .item.", "we need .item. from the (shop|shops|supermarket)", "buy .item."]),
    (Command::Out, "out_item", false, &["(we are|we're|i am|i'm) out of .item.", "(we|we have|we've) (ran|run) out of .item."]),
    (Command::Low, "low_item", false, &["(we are|we're|i am|i'm) (nearly|almost) out of .item."]),
    (Command::Remove, "remove_item", false, &["(take|remove|cross|delete) .item. (off|from) (my|the|our)? (shopping list|shopping|groceries|grocery list)", "we (don't|do not) need .item. (any more|anymore)?"]),
    (Command::Have, "have_item", true, &["(do we|have we|do i) (have|got|still have) (any|some)? .item.", "(is|are) there (any|some)? .item. (left|in the (pantry|kitchen|fridge|freezer|house))", "how much .item. (do we have|is left|have we got)", "how many .item. (do we have|are left|have we got)"]),
    (Command::List, "read_list", true, &["(what's|what is) on (my|the|our)? (shopping list|grocery list)", "read (me)? (my|the|our)? (shopping list|grocery list)", "what do (we|i) need (to buy|to get|from the (shop|shops|supermarket))", "what's on the groceries"]),
    (Command::Soon, "read_soon", true, &["what (are we|am i) (running|getting) (low|short) on", "what (are we|am i) running out of", "what (is|are) (we)? (nearly|almost) (gone|out)", "what will (we|i) need soon"]),
    (Command::Recipe, "find_recipe", true, &["(find|search|look) (me)? (for)? (a|the|my)? recipe (for|with) .dish.", "(do we|do i) have a recipe (for|with) .dish.", "what can (we|i) (make|cook) with .dish."]),
];

/// A question on its way. `wait`: what has to be fetched before it can be answered. `search`: the server is looking, and `found` what it has. `sent`: the changes it made that are not through yet, and what to say when all are.
pub(crate) struct Ask { to: u64, what: Command, of: String, wait: BTreeSet<Topic>, trouble: Option<String>, search: Option<u64>, found: Vec<i64>, sent: Option<(Vec<u64>, String)> }

/// "Milk", "Milk and Eggs", "Milk, Eggs and Bread"; past the most that is read aloud "and 3 more".
fn names(all: &[String]) -> String {
    let n = all.len(); if n > ALOUD { return format!("{} and {} more", all[..ALOUD].join(", "), n - ALOUD); }
    match all { [] => String::new(), [one] => one.clone(), [start @ .., last] => format!("{} and {last}", start.join(", ")) }
}
fn is(all: &[String]) -> &'static str { if all.len() == 1 { "is" } else { "are" } }
fn unit(word: &str) -> Option<&'static str> { Some(match word { "kilo" | "kilos" | "kgs" => "kg", w => amounts::canonical_unit(w)? }) }

/// What was said, as somebody would type it: "two litres of milk please" is "2 l milk", "a cucumber" is "cucumber". `known`: whether that is the name of a thing.
fn typed(said: &str, known: &dyn Fn(&str) -> bool) -> String {
    const NUMBERS: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    let low = trim(said).to_lowercase(); let mut s = trim(low.trim_end_matches(['.', '?', '!'])).to_string(); for end in [" please", " left", " at home", " in the house", " in the kitchen", " in the pantry", " in the fridge", " in the freezer"] { if let Some(x) = s.strip_suffix(end) { s = trim(x).into(); } }
    if known(&s) { return s; } // "five spice" is a name
    while let Some(x) = ["some ", "any ", "the ", "more ", "another ", "my ", "our "].iter().find_map(|f| s.strip_prefix(f)) { s = trim(x).into(); }
    let (number, rest) = [("half a dozen ", "6"), ("a dozen ", "12"), ("a couple of ", "2"), ("half a ", "1/2"), ("half ", "1/2")].iter().find_map(|(w, n)| Some((n.to_string(), s.strip_prefix(w)?.to_string())))
        .or_else(|| { let (w, r) = s.split_once(' ')?; let n = if w == "a" || w == "an" { "1".into() } else if w.starts_with(|c: char| c.is_ascii_digit()) { w.into() } else { (NUMBERS.iter().position(|n| *n == w)? + 1).to_string() }; Some((n, trim(r).into())) }).unwrap_or_default();
    if number.is_empty() { return s; }
    let (first, after) = rest.split_once(' ').unwrap_or((&rest, "")); let spoken = !s.starts_with(|c: char| c.is_ascii_digit());
    if let (Some(u), false) = (unit(first), after.is_empty()) { return format!("{number} {u} {}", trim(after.strip_prefix("of ").unwrap_or(after))); }
    if s.starts_with("a ") || s.starts_with("an ") { return if number == "1" { rest } else { format!("{number} {rest}") }; }
    // a number word starts many a name: it is an amount when several of something are asked for ("two minute noodles" are not)
    let several = rest.ends_with('s') && !rest.ends_with("ss") && first != "minute";
    if !spoken || several || known(&rest) { format!("{number} {rest}") } else { s }
}

impl Core {
    /// The commands and their sentences, for the suite.
    pub(crate) fn commands() -> String {
        json!({ "v": 1, "app": "turbopantry", "name": "TurboPantry", "commands": COMMANDS.iter().map(|(_, id, private, s)| json!({ "id": id, "sentences": s, "private": private })).collect::<Vec<_>>() }).to_string()
    }
    fn speak(&mut self, to: u64, ok: bool, speech: &str) { self.deed(Deed::Speak, json!({ "to": to, "ok": ok, "speech": trim(speech).replace(" > ", ", "), "final": false })); }
    /// It was understood and could not be done: nobody should guess at other words and try again.
    fn cannot(&mut self, to: u64, why: &str) { self.deed(Deed::Speak, json!({ "to": to, "ok": false, "speech": trim(why).replace(" > ", ", "), "final": true })); }
    /// `to` is the host's number for the question; the answer comes as a deed with the same number, now or later.
    pub(crate) fn voice(&mut self, to: u64, id: &str, with: &Value) {
        let Some(what) = COMMANDS.iter().find(|c| c.1 == id).map(|c| c.0) else { return self.speak(to, false, "TurboPantry does not know that command.") };
        if self.server.is_none() { return self.cannot(to, "Open TurboPantry and connect it to your kitchen first."); }
        if self.old { return self.cannot(to, OLD); }
        let of: String = trim(with[if what == Command::Recipe { "dish" } else { "item" }].as_str().unwrap_or("")).chars().take(200).collect();
        if of.is_empty() && !matches!(what, Command::List | Command::Soon) { return self.speak(to, false, match what { Command::Add => "What should I add?", Command::Out | Command::Low => "Out of what?", Command::Remove => "What should I take off?", Command::Recipe => "A recipe for what?", _ => "Do you have what?" }); }
        let away = self.stay().is_some();
        let wait: &[Topic] = match what {
            Command::Add | Command::Out | Command::Low | Command::Remove | Command::List if away => &[], // that list is only on this phone
            Command::Add => &[Topic::Items, Topic::List], Command::Out | Command::Low => &[Topic::Items, Topic::Kitchen, Topic::List], Command::Remove | Command::List => &[Topic::List], Command::Recipe => &[Topic::Recipes],
            Command::Have | Command::Soon => &[Topic::Items, Topic::Kitchen, Topic::List],
        };
        for t in wait { if !self.fetching(*t) { self.load(*t); } }
        let mut ask = Ask { to, what, of, wait: wait.iter().copied().collect(), trouble: None, search: None, found: vec![], sent: None }; if what == Command::Recipe { ask.search = Some(self.look_up(&ask.of.clone(), Then::Nothing)); } if ask.wait.is_empty() { self.reply(ask); } else { self.asks.push(ask); }
    }
    /// Something was fetched, or could not be.
    pub(crate) fn fetched(&mut self, t: Topic, good: bool) {
        let why = if good { None } else { self.trouble.clone() };
        for a in &mut self.asks { if a.wait.remove(&t) && !good { a.trouble = a.trouble.take().or(why.clone()).or(Some(AWAY.into())); } }
        self.ready();
    }
    fn ready(&mut self) {
        while let Some(i) = self.asks.iter().position(|a| a.wait.is_empty() && a.search.is_none() && a.sent.is_none()) { let a = self.asks.remove(i); self.reply(a); }
    }
    /// A request came back with `v`: a search, or a change that went through or did not.
    pub(crate) fn came_back(&mut self, job: u64, problem: Option<&str>, v: &Value) {
        if let Some(a) = self.asks.iter_mut().find(|a| a.search == Some(job)) { a.search = None; a.found = v.as_array().into_iter().flatten().filter_map(|r| r["id"].as_i64()).collect(); if problem.is_some() { a.trouble = a.trouble.take().or(Some(AWAY.into())); } return self.ready(); }
        let Some(i) = self.asks.iter().position(|a| a.sent.as_ref().is_some_and(|s| s.0.contains(&job))) else { return };
        if let Some(p) = problem { let to = self.asks.remove(i).to; return self.cannot(to, p); }
        let Some((left, _)) = &mut self.asks[i].sent else { return }; left.retain(|x| *x != job); if !left.is_empty() { return; }
        let a = self.asks.remove(i); let s = a.sent.map(|s| s.1).unwrap_or_default(); self.speak(a.to, true, &s);
    }
    /// The host has waited long enough. A question that is given up is forgotten, so that nothing happens after it was said not to.
    pub(crate) fn late(&mut self, to: u64) {
        let Some(i) = self.asks.iter().position(|a| a.to == to) else { return self.cannot(to, "Something changed in TurboPantry just now. Please ask again.") }; let mut a = self.asks.remove(i);
        if a.sent.is_some() { return self.cannot(to, "Your server has not answered yet. Look in TurboPantry whether it worked."); }
        a.trouble = a.trouble.or(Some(AWAY.into())); self.reply(a);
    }
    fn reply(&mut self, mut a: Ask) {
        let before = self.next();
        if let (Command::Add | Command::Out | Command::Low | Command::Remove, Some(w)) = (a.what, &a.trouble) { let w = format!("{w} Nothing was changed."); return self.cannot(a.to, &w); }
        let (ok, speech) = match (a.what, &a.trouble) {
            (Command::Add, _) => self.voice_add(&a.of, None), (Command::Out, _) => self.voice_add(&a.of, Some(State::Out)), (Command::Low, _) => self.voice_add(&a.of, Some(State::Low)), (Command::Remove, _) => self.voice_remove(&a.of),
            (what, trouble) => {
                let need: &[Topic] = match what { Command::List if self.stay().is_some() => &[], Command::List => &[Topic::List], Command::Recipe => &[Topic::Recipes], _ => &[Topic::Items, Topic::Kitchen] };
                match trouble {
                    Some(w) if !need.iter().all(|t| self.known.contains(t)) => { let w = w.clone(); return self.cannot(a.to, &w); }
                    t => { let (ok, s) = match what { Command::List => self.voice_list(), Command::Soon => self.voice_soon(), Command::Recipe => self.voice_recipe(&a.of, &a.found), _ => self.voice_have(&a.of) }; (ok, match t { Some(w) => format!("{s} {w} This is what was here last."), None => s }) }
                }
            }
        };
        if self.next() > before { a.sent = Some(((before + 1..=self.next()).collect(), speech)); self.asks.push(a); } else { self.speak(a.to, ok, &speech); }
    }
    fn which_list(&self) -> &'static str { if self.stay().is_some() { "your away list" } else { "the list" } }
    fn known_as(&self, name: &str) -> Option<&Item> { let k = item_key(name); if k.is_empty() { None } else { self.items.iter().find(|i| i.names().any(|n| item_key(n) == k)) } }
    /// The thing itself, or with other words what it could be.
    fn meant(&self, of: &str) -> Vec<&Item> { let w = parse_quick_add(&typed(of, &|n| self.known_as(n).is_some())).words; match self.known_as(&w) { Some(i) => vec![i], None => search_items(&self.items, &w, 4) } }

    /// `ran`: they said it has run out, or nearly. At home that is noted in the kitchen too, as if tapped there.
    fn voice_add(&mut self, of: &str, ran: Option<State>) -> (bool, String) {
        let known = |n: &str| self.known_as(n).is_some(); let mut lines = vec![]; let (mut new, mut there, mut heard) = (vec![], vec![], vec![]); let (mut marked, mut marks) = (vec![], vec![]);
        for piece in of.split(',').map(trim).filter(|p| !p.is_empty()) {
            // "milk and eggs" are two things when both are; "mac and cheese" is one
            let parts: Vec<&str> = piece.split(" and ").map(|p| trim(p.strip_prefix("and ").unwrap_or(p))).filter(|p| !p.is_empty()).collect(); let thing = |p: &&str| { let w = parse_quick_add(&typed(p, &known)).words; known(&w) || guess_category(&w) != "Other" };
            let parts = if parts.len() > 1 && !known(piece) && parts.iter().all(thing) { parts } else { vec![piece.strip_prefix("and ").unwrap_or(piece)] };
            for p in parts {
                let q = parse_quick_add(&typed(p, &known)); if q.words.is_empty() { continue; } let it = self.known_as(&q.words); let title = it.map_or_else(|| title_case(&q.words), Item::title);
                let on = match self.stay() { Some(s) => s.things.iter().any(|t| t.got.is_none() && item_key(&t.name) == item_key(it.map_or(&q.words, |i| &i.name))), None => it.is_some_and(|i| self.listed(i.id)) };
                if let (Some(s), Some(i), None) = (ran, it, self.stay()) { marked.push((i.id, s, true)); marks.push(title.clone()); }
                if on && q.qty.is_none() { there.push(title); continue; }
                let unit = q.unit.clone().or_else(|| q.qty.and(it?.unit.clone())); heard.push(aloud(&title, q.qty, unit.as_deref())); // the amount is said back, to show that it was understood
                new.push(title); lines.push(match it { Some(i) => json!({ "itemId": i.id, "qty": q.qty, "unit": unit }), None => json!({ "name": q.words, "qty": q.qty, "unit": q.unit }) });
            }
        }
        let list = self.which_list(); let already = if there.is_empty() { String::new() } else { format!("{} {} already on {list}.", names(&there), is(&there)) };
        if lines.is_empty() && there.is_empty() { return (false, "What should I add?".into()); }
        let added = if lines.is_empty() { String::new() } else { self.add_lines(lines, None, format!("{} {} on the list", names(&new), is(&new))); format!("Added {} to {list}.", names(&heard)) };
        let noted = if marks.is_empty() { String::new() } else { format!("Noted that you are {} {}.", if ran == Some(State::Out) { "out of" } else { "running low on" }, names(&marks)) };
        self.say_states(marked, vec![], "", None, String::new());
        (true, [added, already, noted].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" "))
    }
    fn voice_remove(&mut self, of: &str) -> (bool, String) {
        let w = parse_quick_add(&typed(of, &|n| self.known_as(n).is_some())).words; let list = self.which_list(); let key = item_key(&w);
        let names_of = |id: Option<i64>, name: &str| { let mut v = vec![name.to_string()]; if let Some(i) = id.and_then(|i| self.item(i)) { v.extend(i.names().map(Into::into)); } v };
        let on: Vec<(i64, String, Vec<String>)> = match self.stay() { Some(s) => s.things.iter().filter(|t| t.got.is_none()).map(|t| (t.id, title_case(&t.name), names_of(t.item_id, &t.name))).collect(), None => self.list.iter().map(|e| (e.id, title_case(&e.name), names_of(e.item_id, &e.name))).collect() };
        let (said, same): (Vec<String>, _) = (name_tokens(&w), |n: &String| item_key(n) == key); let part = |n: &String| { let t = name_tokens(n); !said.is_empty() && said.iter().all(|x| t.contains(x)) };
        let mut hits: Vec<&(i64, String, Vec<String>)> = on.iter().filter(|x| x.2.iter().any(same)).collect(); if hits.is_empty() { hits = on.iter().filter(|x| x.2.iter().any(part)).collect(); }
        match hits[..] {
            [] => (false, format!("{} is not on {list}.", title_case(&w))),
            [(id, title, _)] => { let (id, title) = (*id, title.clone()); if self.stay().is_some() { self.home_act("awayOff", &json!([id]), &Value::Null, &Value::Null); } else { self.take_off(id); } (true, format!("{title} is off {list}.")) }
            // the answer comes as a new sentence, so it is told how to say it; it ends in a question, and the suite listens again
            _ => (false, format!("Say for example: take {} off the shopping list. Which one, {}?", hits[0].1, hits.iter().take(4).map(|x| x.1.clone()).collect::<Vec<_>>().join(" or "))),
        }
    }
    fn voice_list(&self) -> (bool, String) {
        let list = self.which_list();
        let (open, got): (Vec<String>, usize) = match self.stay() {
            Some(s) => { let much = |t: &crate::away::Thing| aloud(&t.name, t.qty, t.unit.as_deref()); (s.things.iter().filter(|t| t.got.is_none()).map(much).collect(), s.things.iter().filter(|t| t.got.is_some()).count()) }
            None => { let (got, open): (Vec<&_>, Vec<&_>) = self.list.iter().partition(|e| self.in_trolley(e.id)); (self.walked(open).into_iter().flat_map(|p| p.1).map(|e| aloud(&e.name, e.qty, e.unit.as_deref())).collect(), got.len()) }
        };
        (true, match (open.len(), got) { (0, 0) => format!("There is nothing on {list}."), (0, _) => "Everything is in the trolley.".into(), (n, 0) => format!("{n} {} on {list}: {}.", if n == 1 { "thing" } else { "things" }, names(&open)), (n, _) => format!("{n} left to get: {}.", names(&open)) })
    }
    fn voice_soon(&self) -> (bool, String) {
        let all: Vec<(String, Status)> = self.soon().into_iter().map(|i| (i.title(), self.status(i))).collect(); let of = |s: State, guess: bool| all.iter().filter(|x| x.1.state == s && x.1.guess == guess).map(|x| x.0.clone()).collect::<Vec<_>>();
        let said: Vec<String> = [("You are out of", of(State::Out, false)), ("Running low:", of(State::Low, false)), ("Probably out:", of(State::Out, true)), ("Probably low:", of(State::Low, true))].iter().filter(|x| !x.1.is_empty()).map(|(w, n)| format!("{w} {}.", names(n))).collect();
        (true, if said.is_empty() { "Nothing seems to be running out that is not on the list already.".into() } else { said.join(" ") })
    }
    fn voice_have(&self, of: &str) -> (bool, String) {
        let all = self.meant(of); let home = if self.stay().is_some() { "At home: " } else { "" };
        match all[..] {
            [] => (true, format!("TurboPantry has never heard of {}.", title_case(&typed(of, &|_| false)))),
            [i] => { let s = self.status(i); let why = if s.why.is_empty() || s.state == State::Never { String::new() } else { format!(" {}.", capital(&s.why)) }; let on = if self.listed(i.id) && s.state != State::Have { " It is on the list." } else { "" }; (true, format!("{home}{}.{why}{on}", self.has(i, &s))) }
            _ => (true, format!("{home}{}.", all.iter().map(|i| self.has(i, &self.status(i))).collect::<Vec<_>>().join(". "))),
        }
    }
    fn has(&self, i: &Item, s: &Status) -> String {
        let (t, held) = (i.title(), self.held(i)); let probably = if s.guess { "probably " } else { "" };
        match s.state {
            State::Have if !held.is_empty() => format!("You have {}", aloud(&i.name, Some(i.qty), i.unit())), State::Have => format!("You {probably}have {t}"),
            State::Low if !held.is_empty() => format!("You are running low on {t}, with {held} left"), State::Low => format!("You are {probably}running low on {t}"),
            State::Out => format!("You are {probably}out of {t}"), State::Unsure => format!("I am not sure about {t}"), State::Never => format!("As far as I know you have not bought {t} yet"),
        }
    }
    fn voice_recipe(&self, dish: &str, found: &[i64]) -> (bool, String) {
        let w = name_tokens(dish); let words: Vec<&str> = w.iter().map(String::as_str).collect(); let mut hits: Vec<_> = self.recipes.iter().filter(|r| found.contains(&r.id) || (!words.is_empty() && self.about(r, &words))).collect(); hits.sort_by_key(|r| self.missing(r));
        let t: Vec<String> = hits.iter().map(|r| r.title.clone()).collect();
        match t.len() { 0 => (false, format!("I found no recipe for {}.", trim(dish))), 1 => (true, format!("You have one: {}.", t[0])), n if n <= 3 => (true, format!("You have {n}: {}.", names(&t))), n => (true, format!("You have {n}. The first three: {}.", names(&t[..3]))) }
    }
}
/// "750 g of Chicken", "6 Eggs", "Milk"
fn aloud(name: &str, qty: Option<f64>, unit: Option<&str>) -> String { let t = title_case(name); match qty { Some(q) => format!("{}{} {t}", amounts::pretty_stock(q, unit), if unit.is_some() { " of" } else { "" }), None => t } }
