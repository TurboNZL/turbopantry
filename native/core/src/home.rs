//! Shop, Cook and Kitchen: what using them does. What is probably in the house is `kitchen`'s to say, and the order of a shop `walk`'s.
use crate::amounts::{format_stock, pretty_stock};
use crate::app::{act, Back, Core, Line, Sheet, Then, Topic};
use crate::items::{item_key, parse_quick_add, search_items, title_case, CountMode, Item};
use crate::away::{Stay, Thing};
use crate::kitchen::{self, Known, State, Status, Word};
use crate::model::*;
use crate::text::{iso, millis, round_to, trim};
use crate::{amounts, stock, walk};
use serde_json::{json, Value};

impl Core {
    // ---------- what is known ----------
    pub(crate) fn take_facts(&mut self, f: Facts) {
        let word = |s: Said| Some(Word { state: s.state, why: s.why, at: millis(&s.at)? });
        self.known_of = f.items.into_iter().map(|x| Known { item_id: x.item_id, bought: x.bought.iter().filter_map(|t| millis(t)).collect(), said: x.said.and_then(word), used: x.used.and_then(word) }).collect(); self.trips = f.trips;
    }
    pub(crate) fn facts(&self, item: i64) -> Option<&Known> { self.known_of.iter().find(|k| k.item_id == item) }
    pub(crate) fn status(&self, i: &Item) -> Status { kitchen::status(i, self.facts(i.id), self.now, self.offset, &self.away.pauses(self.now)) }
    pub(crate) fn stay(&self) -> Option<&Stay> { self.away.stay.as_ref() }
    /// Its name and how much, when somebody counts it.
    pub(crate) fn held(&self, i: &Item) -> String { if i.counted && !i.out() { pretty_stock(i.qty, i.unit()) } else { String::new() } }
    /// What is offered above the box: all that somebody said is out or low, then what is probably due.
    pub(crate) fn to_offer(&self) -> Vec<&Item> { let all = kitchen::soon(self.items.iter().filter(|i| !self.listed(i.id)).map(|i| (i, self.status(i))), usize::MAX); let said = all.iter().filter(|i| !self.status(i).guess).count(); all.into_iter().take(said.max(6)).collect() }
    pub(crate) fn soon(&self) -> Vec<&Item> { kitchen::soon(self.items.iter().filter(|i| !self.listed(i.id)).map(|i| (i, self.status(i))), 6) }
    pub(crate) fn listed(&self, item: i64) -> bool { self.list.iter().any(|e| e.item_id == Some(item)) }

    // ---------- the shop and its order ----------
    pub(crate) fn shop(&self) -> Option<&Shop> { self.shops.iter().find(|s| Some(s.id) == self.settings.store) }
    pub(crate) fn plan_of(&self, shop: Option<&Shop>) -> walk::Plan {
        let since = shop.and_then(|s| s.order_at.as_deref()).and_then(millis).unwrap_or(0.0); let id = shop.map(|s| s.id);
        let mut trips: Vec<Vec<walk::Tick>> = self.trips.iter().filter(|t| t.store_id == id && millis(&t.at).unwrap_or(0.0) > since).map(|t| t.ticks.clone()).collect();
        trips.extend(self.unsent.iter().filter(|w| w.store_id == id && w.at > since).map(ticks)); walk::plan(shop.map_or(&[], |s| &s.order), &trips)
    }
    pub(crate) fn plan(&self) -> walk::Plan { self.plan_of(self.shop()) }
    pub(crate) fn in_trolley(&self, entry: i64) -> bool { self.walk.ticks.iter().any(|t| t.entry_id == entry) }
    fn keep_walk(&mut self) { let v = json!(self.walk); self.keep("walk", v); }
    pub(crate) fn keep_trips(&mut self) { let v = json!(self.unsent); self.keep("unsent", v); }
    /// What a finished shop took is not on the list any more, also while the server does not know yet.
    pub(crate) fn hide_bought(&mut self) { let gone: Vec<i64> = self.unsent.iter().flat_map(|w| w.ticks.iter().map(|t| t.entry_id)).collect(); self.list.retain(|e| !gone.contains(&e.id)); }
    pub(crate) fn send_trips(&mut self) { for w in self.unsent.clone() { if !self.sending(&w.id) { self.send_trip(&w); } } }
    fn send_trip(&mut self, w: &Walk) {
        let ticks: Vec<Value> = w.ticks.iter().map(|t| json!({ "entryId": t.entry_id, "group": t.group, "at": iso(t.at) })).collect();
        self.send("POST", "/api/trips", json!({ "id": w.id, "storeId": w.store_id, "at": iso(w.at), "ticks": ticks }), &[Topic::List, Topic::Items, Topic::Kitchen], Back::Trip(w.id.clone()), Then::Trip(w.id.clone()));
    }
    /// The server refused it: the lines come back rather than being lost.
    pub(crate) fn trip_failed(&mut self, id: &str) { if let Some(i) = self.unsent.iter().position(|w| w.id == id) { let w = self.unsent.remove(i); self.put_lines_back(w.lines); self.keep_trips(); } }
    fn put_lines_back(&mut self, lines: Vec<Entry>) { for e in lines { if !self.list.iter().any(|x| x.id == e.id) { self.list.push(e); } } self.list.sort_by_key(|e| e.id); }
    fn finish(&mut self) {
        let mut w = std::mem::take(&mut self.walk); w.ticks.retain(|t| self.list.iter().any(|e| e.id == t.entry_id)); if w.ticks.is_empty() { self.keep_walk(); return; }
        let was = self.plan().order; w.at = self.now; w.store_id = self.settings.store.filter(|s| self.shops.iter().any(|x| x.id == *s)); w.id = format!("trip-{:x}-{}", self.now as u64, w.ticks[0].entry_id);
        w.lines = self.list.iter().filter(|e| w.ticks.iter().any(|t| t.entry_id == e.id)).cloned().collect(); let (trip, bought) = (w.id.clone(), w.ticks.len());
        self.unsent.push(w.clone()); self.hide_bought(); self.keep_trips(); self.keep_walk(); let learned = walk::learned(&was, &self.plan().order);
        self.open_sheet(Sheet::Finished { trip, bought, learned }); self.send_trip(&w);
    }
    fn unfinish(&mut self, id: &str) {
        self.close();
        if let Some(i) = self.unsent.iter().position(|w| w.id == id).filter(|_| !self.sending(id)) { let w = self.unsent.remove(i); self.walk.ticks = w.ticks; self.put_lines_back(w.lines); self.keep_trips(); self.keep_walk(); return; }
        self.send("DELETE", &format!("/api/trips/{id}"), Value::Null, &[Topic::List, Topic::Items, Topic::Kitchen], Back::Nothing, Then::Say("Back on the list".into()));
    }

    // ---------- adding ----------
    /// What typing offers: things that are weighed first when a weight was typed ("750 ch").
    pub(crate) fn suggestions(&self) -> Vec<&Item> {
        let p = parse_quick_add(self.typed()); if p.words.is_empty() { return vec![]; } let volume = amounts::Dimension::Count;
        let fits = |i: &&Item| match (p.qty, p.unit.as_deref()) { (Some(_), Some(u)) if amounts::dimension_of(Some(u)) != volume => amounts::dimension_of(i.unit()) == amounts::dimension_of(Some(u)), (Some(q), None) if q >= 50.0 => i.mode != CountMode::Amount, _ => true };
        let (mut a, b): (Vec<&Item>, Vec<&Item>) = search_items(&self.items, &p.words, 12).into_iter().partition(fits); a.extend(b); a.truncate(6); a
    }
    pub(crate) fn exact(&self) -> Option<&Item> { let w = item_key(&parse_quick_add(self.typed()).words); if w.is_empty() { None } else { self.items.iter().find(|i| i.names().any(|n| item_key(n) == w)) } }
    pub(crate) fn add_lines(&mut self, lines: Vec<Value>, recipe: Option<i64>, said: String) { if self.stay().is_some() { self.add_away(lines, said); } else if !lines.is_empty() { self.send("POST", "/api/list/many", json!({ "lines": lines, "recipeId": recipe }), &[Topic::List, Topic::Items], Back::Nothing, Then::Added(said)); } }
    fn add(&mut self, item: i64) { let p = parse_quick_add(self.typed()); let Some(i) = self.item(item) else { return }; let (t, u) = (i.title(), p.unit.or_else(|| p.qty.and(i.unit.clone()))); self.set_find(""); self.close(); self.add_lines(vec![json!({ "itemId": item, "qty": p.qty, "unit": u })], None, format!("{t} is on the list")); }
    fn add_new(&mut self) { let p = parse_quick_add(self.typed()); if p.words.is_empty() { return; } self.set_find(""); self.add_lines(vec![json!({ "name": p.words, "qty": p.qty, "unit": p.unit })], None, format!("{} is on the list", title_case(&p.words))); }
    /// The key at the end of the keyboard: the best offer, or a new thing.
    pub(crate) fn enter(&mut self) { if self.tab() != "shop" || self.typed().is_empty() { return; } match self.exact().or(self.suggestions().first().copied()).map(|i| i.id) { Some(id) => self.add(id), None => self.add_new() } }
    /// Off the list without being bought.
    pub(crate) fn take_off(&mut self, id: i64) {
        let Some(at) = self.list.iter().position(|e| e.id == id) else { return }; let e = self.list.remove(at); self.walk.ticks.retain(|t| t.entry_id != id); self.keep_walk();
        let again = json!([{ "itemId": e.item_id, "name": e.name, "qty": e.qty, "unit": e.unit }]);
        self.send("DELETE", &format!("/api/list/{id}"), Value::Null, &[Topic::List], Back::Line(e.clone(), at), Then::Undoable(format!("{} is off the list", title_case(&e.name)), act("putBack").of(again)));
    }

    // ---------- away from home: all of it stays on this phone ----------
    fn keep_away(&mut self) { let v = json!(self.away); self.keep("away", v); }
    fn add_away(&mut self, lines: Vec<Value>, said: String) {
        let mut new = vec![];
        for l in &lines {
            let (it, name) = match l["itemId"].as_i64().and_then(|i| self.item(i)) { Some(i) => (Some(i), i.name.clone()), None => { let n = l["name"].as_str().unwrap_or("").to_string(); (self.items.iter().find(|i| i.names().any(|x| item_key(x) == item_key(&n))), n) } };
            let (item_id, category, qty, unit) = (it.map(|i| i.id), it.map(|i| i.category.clone()).unwrap_or_default(), l["qty"].as_f64(), l["unit"].as_str().map(String::from)); let Some(s) = &mut self.away.stay else { return };
            if name.is_empty() || s.things.iter().any(|t| t.got.is_none() && item_key(&t.name) == item_key(&name) && t.qty == qty && t.unit == unit) { continue; }
            let id = s.things.iter().map(|t| t.id).max().unwrap_or(0) + 1; new.push(id); s.things.push(Thing { id, item_id, name, qty, unit, category, ..Thing::default() });
        }
        self.keep_away(); let text = if !said.is_empty() { said.replace("the list", "your away list") } else { format!("{} on your away list", new.len()) }; self.deed(crate::app::Deed::Say, json!({ "text": text, "undo": act("awayOff").of(new) }));
    }
    /// It came along home. Somebody saying so is not a shop: it is there, and nothing is learned from it.
    pub(crate) fn brought(&mut self, items: Vec<i64>) { let n = items.len(); self.say_states(items.into_iter().map(|i| (i, State::Have, true)).collect(), vec![], "", None, format!("{} in your kitchen", if n == 1 { "It is".into() } else { format!("{n} things are") })); }
    fn come_home(&mut self) {
        let along: Vec<Thing> = self.stay().map(|s| s.things.iter().filter(|t| t.got.is_some() && t.home).cloned().collect()).unwrap_or_default();
        if !along.is_empty() && self.trouble.is_some() { self.wrong = "There is no connection to your server, so nothing can be put in the kitchen yet. Try again when there is, or leave it.".into(); return; }
        self.close(); let Some(was) = self.away.end(self.now) else { return }; self.keep_away();
        if along.is_empty() { self.deed(crate::app::Deed::Say, json!({ "text": "Welcome home", "undo": act("awayAgain").of(json!(was)) })); return; }
        let known: Vec<i64> = along.iter().filter_map(|t| t.item_id.filter(|i| self.item(*i).is_some())).collect(); if !known.is_empty() { self.brought(known.clone()); }
        for t in along.iter().filter(|t| t.item_id.is_none_or(|i| !known.contains(&i))) { self.send("POST", "/api/items", json!({ "name": t.name }), &[Topic::Items], Back::Nothing, Then::Brought); }
    }

    // ---------- what somebody says, and what cooking says ----------
    /// `states`: item, what, and whether a person says so. Shows at once.
    pub(crate) fn say_states(&mut self, states: Vec<(i64, State, bool)>, changes: Vec<(i64, f64)>, why: &str, recipe: Option<i64>, said: String) {
        if states.is_empty() && changes.is_empty() { return; } let mut was = vec![];
        for (id, state, person) in &states { was.push((*id, self.facts(*id).cloned())); let w = Some(Word { state: *state, why: why.into(), at: self.now }); if !self.known_of.iter().any(|k| k.item_id == *id) { self.known_of.push(Known { item_id: *id, ..Known::default() }); } let k = self.known_of.iter_mut().find(|k| k.item_id == *id).unwrap(); if *person { k.said = w; } else { k.used = w; } }
        for (id, state, person) in &states { if let Some(i) = self.items.iter_mut().find(|i| i.id == *id).filter(|_| *person) { if *state == State::Out { i.qty = 0.0; } else if i.out() { i.counted = false; i.qty = i.default_qty.max(1.0); } } }
        for (id, by) in &changes { if let Some(i) = self.items.iter_mut().find(|i| i.id == *id) { i.qty = round_to((i.qty + by).max(0.0), 1e6); } }
        let body = json!({ "states": states.iter().map(|(i, s, p)| json!({ "itemId": i, "state": s, "person": p, "why": why })).collect::<Vec<_>>(), "changes": changes.iter().map(|(i, d)| json!({ "itemId": i, "delta": d })).collect::<Vec<_>>(), "recipeId": recipe });
        self.send("PUT", "/api/kitchen/states", body, &[Topic::Kitchen, Topic::Items, Topic::List], Back::Known(was), Then::States(said));
    }
    /// After cooking: nothing is asked. What is counted goes down by what was used, the rest is a guess.
    fn cooked(&mut self, id: i64) {
        if self.stay().is_some() { self.say("Enjoy. You are away, so your kitchen at home stays as it is."); return; }
        let Some(r) = self.recipe(id) else { return }; let (title, f) = (r.title.clone(), self.factor(r)); let (mut states, mut told) = (vec![], vec![]);
        for i in r.ingredients.iter().filter_map(|g| self.item(g.item_id?)) { if let Some(s) = kitchen::used_up(i).filter(|_| !states.iter().any(|x: &(i64, State, bool)| x.0 == i.id)) { states.push((i.id, s, false)); let now = self.status(i); if now.guess || now.state == State::Never || now.why == "bought today" { told.push(format!("{}: {}", i.title(), if s == State::Out { "probably out" } else { "probably low" })); } } }
        let counted: Vec<Item> = self.items.iter().filter(|i| i.counted).cloned().collect(); let mut changes = vec![];
        for u in stock::cooking(&r.ingredients, f, &counted) { if u.left != u.had { changes.push((u.item, round_to(u.left - u.had, 1000.0))); if let Some(i) = self.item(u.item) { told.push(format!("{}: {}", i.title(), if u.left > 0.0 { format!("{} left", pretty_stock(u.left, i.unit())) } else { "out".into() })); } } }
        if states.is_empty() && changes.is_empty() { self.say("Enjoy"); return; }
        let told = if told.is_empty() { "Enjoy".into() } else { told.join(" · ") }; self.say_states(states, changes, &title, Some(id), told);
    }
    /// The lines of a recipe, each on the side it most likely belongs.
    fn sides(&self, r: &Recipe) -> Vec<Line> {
        let f = self.factor(r);
        if self.stay().is_some() { return r.ingredients.iter().map(|g| { let it = g.item_id.and_then(|i| self.item(i)); let s = kitchen::side(g, f, None, None, None); Line { item: it.map(|i| i.id), name: it.map_or(crate::links::new_name(g), Item::title), need: true, qty: s.qty, unit: s.unit, sure: true, moved: false, why: String::new() } }).collect(); } // what is at home is of no use here
        r.ingredients.iter().map(|g| {
            let it = g.item_id.and_then(|i| self.item(i)); let st = it.map(|i| self.status(i)); let days = it.and_then(|i| self.facts(i.id)?.bought.last().map(|t| kitchen::days_ago(*t, self.now, self.offset)));
            let s = kitchen::side(g, f, it, st.as_ref(), days); let on = it.is_some_and(|i| self.listed(i.id)); let held = it.map(|i| self.held(i)).unwrap_or_default();
            Line { item: it.map(|i| i.id), name: it.map_or(crate::links::new_name(g), Item::title), need: s.need && !on, qty: s.qty, unit: s.unit, sure: st.as_ref().is_some_and(|s| !s.guess), moved: false, why: if on { "on the list".into() } else if !held.is_empty() { format!("you have {held}") } else { st.map(|s| s.why).unwrap_or("not bought yet".into()) } }
        }).collect()
    }

    /// The actions of the three places. False: not one of them.
    pub(crate) fn home_act(&mut self, name: &str, of: &Value, value: &Value, fields: &Value) -> bool {
        let id = of.as_i64().unwrap_or(0); let field = |k: &str| trim(fields[k].as_str().unwrap_or("")).to_string();
        match name {
            // ---- Shop
            "add" => self.add(id),
            "new" => self.add_new(),
            "often" => { let n = of.as_str().unwrap_or("").to_string(); self.add_lines(vec![json!({ "name": n })], None, format!("{n} is on the list")); }
            "unadd" => for a in of.as_array().cloned().unwrap_or_default() { let (e, new) = (a[0].as_i64().unwrap_or(0), a[1] == true); if new { self.list.retain(|x| x.id != e); self.send("DELETE", &format!("/api/list/{e}"), Value::Null, &[Topic::List], Back::Nothing, Then::Nothing); } else { self.send("PUT", &format!("/api/list/{e}"), json!({ "qty": a[2] }), &[Topic::List], Back::Nothing, Then::Nothing); } },
            "putBack" => { let l = of.as_array().cloned().unwrap_or_default(); if !l.is_empty() { self.send("POST", "/api/list/many", json!({ "lines": l }), &[Topic::List], Back::Nothing, Then::Nothing); } }
            "got" => { if self.in_trolley(id) { self.walk.ticks.retain(|t| t.entry_id != id); } else if let Some(e) = self.list.iter().find(|e| e.id == id) { let t = Got { entry_id: id, group: e.category.clone(), at: self.now }; self.walk.ticks.push(t); } self.keep_walk(); }
            "finish" => self.finish(),
            "unfinish" => { let t = of.as_str().unwrap_or("").to_string(); self.unfinish(&t); }
            "line" => self.open_sheet(Sheet::OnList(id)),
            "saveLine" => { let p = parse_quick_add(&format!("{} x", field("much"))); let much = field("much"); if let Some(e) = self.list.iter_mut().find(|e| e.id == id) { let was = e.clone(); if much.is_empty() { e.qty = None; e.unit = None; } else if p.qty.is_some() { e.qty = p.qty; e.unit = p.unit; } else { self.wrong = "Write how much as a number, with g, kg, ml or packets if you like.".into(); return true; } if *e != was { let b = json!({ "qty": e.qty, "unit": e.unit }); self.send("PUT", &format!("/api/list/{id}"), b, &[Topic::List], Back::Changed(was), Then::Nothing); } } self.close(); }
            "already" => if let Some(e) = self.list.iter().find(|e| e.id == id).cloned() { self.close(); self.list.retain(|x| x.id != id); self.walk.ticks.retain(|t| t.entry_id != id); self.keep_walk(); self.send("DELETE", &format!("/api/list/{id}"), Value::Null, &[Topic::List], Back::Nothing, Then::Nothing); if let Some(i) = e.item_id { self.say_states(vec![(i, State::Have, true)], vec![], "", None, String::new()); } self.say(format!("{}: got it", title_case(&e.name))); },
            "paste" => self.open_sheet(Sheet::Paste),
            "bring" => if let Some(Sheet::Bring(things)) = &self.sheet { let things = things.clone(); let got = things.iter().filter(|t| t["crossed"] != true && t["listed"] != true).count(); self.close(); self.send("POST", "/api/list/bring", json!({ "things": things }), &[Topic::Items, Topic::List], Back::Nothing, Then::Say(format!("{got} on the list, the rest found by typing"))); }
            "savePaste" => { let l: Vec<Value> = field("lines").lines().map(|l| l.trim_start_matches(['-', '*', '•', '☐', ' '])).filter(|l| !trim(l).is_empty()).map(|l| { let p = parse_quick_add(l); json!({ "name": p.words, "qty": p.qty, "unit": p.unit }) }).filter(|l| l["name"] != "").collect(); self.close(); self.add_lines(l, None, String::new()); }
            // ---- away from home
            "leaving" => self.open_sheet(Sheet::Leaving { empty: false, days: 0 }),
            "leaveWho" => if let Some(Sheet::Leaving { empty, .. }) = &mut self.sheet { *empty = value.as_str() == Some("no"); },
            "leaveDays" => if let Some(Sheet::Leaving { days, .. }) = &mut self.sheet { *days = value.as_str().and_then(|d| d.parse().ok()).unwrap_or(0); },
            "leave" => { if let Some(Sheet::Leaving { empty, days }) = self.sheet { if self.stay().is_none() { self.away.start(self.now, days, empty); self.keep_away(); self.shop_map = false; self.spot = None; self.trading = false; } } self.close(); }
            "awayGot" => { let now = self.now; if let Some(t) = self.away.stay.as_mut().and_then(|s| s.things.iter_mut().find(|t| t.id == id)) { t.got = if t.got.is_some() { None } else { Some(now) }; t.home = false; } self.keep_away(); }
            "awayOff" => { let gone: Vec<i64> = of.as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or(vec![id]); if let Some(s) = &mut self.away.stay { s.things.retain(|t| !gone.contains(&t.id)); } self.keep_away(); }
            "stillAway" => { let now = self.now; if let Some(s) = &mut self.away.stay { s.until = None; s.asked = Some(now); } self.keep_away(); }
            "imHome" => if self.stay().is_some_and(|s| s.things.iter().any(|t| t.got.is_some())) { if let Some(s) = &mut self.away.stay { for t in &mut s.things { t.home = false; } } self.open_sheet(Sheet::Home); } else { self.come_home(); },
            "along" => if let Some(t) = self.away.stay.as_mut().and_then(|s| s.things.iter_mut().find(|t| t.id == id)) { t.home = !t.home; },
            "home" => self.come_home(),
            "awayAgain" => if let (None, Ok(s)) = (self.stay(), serde_json::from_value::<Stay>(of.clone())) { self.away.again(s); self.keep_away(); },
            // ---- a shop's order
            "area" => { let (s, a, b) = (of[0].as_i64().unwrap_or(0), of[1].as_str().unwrap_or("").to_string(), of[2].as_str().unwrap_or("").to_string()); if let Some(x) = self.shops.iter().find(|x| x.id == s) { let o = walk::swap(&self.plan_of(Some(x)).order, &a, &b); let at = iso(self.now); if let Some(x) = self.shops.iter_mut().find(|x| x.id == s) { x.order = o.clone(); x.order_at = Some(at); } self.send("PUT", &format!("/api/stores/{s}"), json!({ "order": o }), &[Topic::Shops], Back::Nothing, Then::Nothing); } }
            "shopMap" => { self.shop_map = !self.shop_map; self.spot = None; self.trading = false; }
            "part" => { let a = of.as_str().unwrap_or("").to_string(); if !self.trading { self.spot = Some(a); return true; } self.trading = false; let (Some(s), Some(from)) = (self.settings.store, self.spot.clone()) else { return true }; if from == a { return true; } let was = self.shop().map(|x| (x.order.clone(), x.order_at.clone())); self.home_act("area", &json!([s, from, a]), &Value::Null, &Value::Null); if let Some((o, _)) = was { self.deed(crate::app::Deed::Say, json!({ "text": format!("{from} and {a} traded places"), "undo": act("order").of(json!([s, o])) })); } }
            "trade" => if self.shop().is_some() { self.trading = true; } else { self.open_sheet(Sheet::Shop(0)); }, // an order belongs to a shop with a name
            "noTrade" => self.trading = false,
            "order" => { let s = of[0].as_i64().unwrap_or(0); self.send("PUT", &format!("/api/stores/{s}"), json!({ "order": of[1] }), &[Topic::Shops], Back::Nothing, Then::Nothing); }
            // ---- Cook
            "toList" => if let Some(r) = self.recipe(id) { let lines = self.sides(r); self.open_sheet(Sheet::For { recipe: id, lines }); },
            "flip" => if let Some(Sheet::For { lines, .. }) = &mut self.sheet { if let Some(l) = lines.get_mut(id.max(0) as usize) { l.need = !l.need; l.moved = !l.moved; } },
            "addFor" => if let Some(Sheet::For { recipe, lines }) = self.sheet.take() {
                let need: Vec<Value> = lines.iter().filter(|l| l.need).map(|l| match l.item { Some(i) => json!({ "itemId": i, "qty": l.qty, "unit": l.unit }), None => json!({ "name": l.name, "qty": l.qty, "unit": l.unit }) }).collect(); self.add_lines(need, Some(recipe), String::new());
                if self.stay().is_some() { return true; } // "you have that" is somebody saying so, but not about the kitchen at home
                let have: Vec<(i64, State, bool)> = lines.iter().filter(|l| !l.need && l.moved).filter_map(|l| Some((l.item?, State::Have, true))).collect(); self.say_states(have, vec![], "", None, String::new());
            },
            "cooked" => { let done = matches!(self.stack.last(), Some(crate::app::Place::Cook(_))); if done { self.stack.pop(); } self.cooked(id); }
            // ---- Kitchen
            "kitchen" => { self.set_find(""); self.spot = None; self.stack.push(crate::app::Place::Kitchen); }
            "turnKitchen" => self.turn = (self.turn + 1) % 4,
            "place" => self.spot = of.as_str().map(Into::into),
            "keepIn" => { let p = value.as_str().filter(|p| !p.is_empty()); if let Some(i) = self.items.iter_mut().find(|i| i.id == id) { i.place = p.map(Into::into); } self.send("PUT", &format!("/api/items/{id}"), json!({ "place": p }), &[Topic::Items], Back::Nothing, Then::Nothing); }
            "thing" => self.open_sheet(Sheet::Thing(id)),
            "state" => { let i = of.as_i64().unwrap_or(0); let s = match value.as_str() { Some("have") => State::Have, Some("low") => State::Low, _ => State::Out }; self.say_states(vec![(i, s, true)], vec![], "", None, String::new()); }
            "saveThing" => { let (much, held) = (field("much"), self.item(id).map(|i| self.held(i)).unwrap_or_default()); if fields["much"].is_string() && much != held { let p = parse_quick_add(&format!("{much} x")); let b = if much.is_empty() { json!({ "counted": false }) } else if let Some(q) = p.qty { let mut b = json!({ "counted": true, "qty": q }); if p.unit.is_some() { b["unit"] = json!(p.unit); } b } else { self.wrong = "Write how much as a number, with g, kg, ml or packets if you like.".into(); return true; }; self.send("PUT", &format!("/api/items/{id}"), b, &[Topic::Items, Topic::List], Back::Nothing, Then::Nothing); } self.close(); }
            "unstate" => { let mut b = of.clone(); b["undo"] = json!(true); self.send("PUT", "/api/kitchen/states", b, &[Topic::Kitchen, Topic::Items, Topic::List], Back::Nothing, Then::Say("Put back".into())); }
            _ => return false,
        }
        true
    }
    /// "750 g", as it is on the list.
    pub(crate) fn much(e: &Entry) -> String { e.qty.map(|q| format_stock(q, e.unit.as_deref())).unwrap_or_default() }
}
fn ticks(w: &Walk) -> Vec<walk::Tick> { w.ticks.iter().map(|t| (t.group.clone(), t.at)).collect() }
