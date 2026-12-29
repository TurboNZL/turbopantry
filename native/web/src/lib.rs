//! The page: the core says what is to be seen, the painter draws it, and what the person does goes back to the core. What only a host can do (requests) goes to the
//! page's script as deeds, as it goes to Kotlin on the phone.
#![cfg(target_arch = "wasm32")]
mod icons;

use pantry_core::Core;
use serde_json::{Value, json};
use std::cell::RefCell;
use turbo_egui::{Page, kit::{Glass, Palette}};
use turbo_egui_paint::{Kitchen, Painter};
use turbo_screens::{Say, Words};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = pantryDeed)]
    fn deed(json: &str);
    #[wasm_bindgen(js_namespace = Date, js_name = now)]
    fn now() -> f64;
    #[wasm_bindgen(js_name = pantryOffset)]
    fn offset() -> f64;
}

thread_local! {
    static CORE: RefCell<Core> = RefCell::new(Core::default());
    static SAID: RefCell<Vec<(Say, Option<String>)>> = const { RefCell::new(Vec::new()) };
    static SCREEN: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
}

/// One question or event for the core. What it wants said or copied is kept for the next picture; the rest is the script's to do.
#[wasm_bindgen]
pub fn ask(name: &str, args: &str) {
    let mut a: Value = serde_json::from_str(args).unwrap_or_else(|_| json!({}));
    a["now"] = json!(now()); a["offset"] = json!(offset());
    let out = CORE.with_borrow_mut(|c| c.call(name, &a.to_string()));
    let out: Value = serde_json::from_str(&out).unwrap_or_default();
    for d in out["deeds"].as_array().into_iter().flatten() {
        match d["do"].as_str().unwrap_or("") {
            "say" | "ring" => SAID.with_borrow_mut(|s| s.push((turbo_screens::say(d["text"].as_str().unwrap_or(""), d["undo"]["act"].as_str().map(|a| turbo_screens::act(a).of(d["undo"]["of"].clone()))), None))),
            "copy" => SAID.with_borrow_mut(|s| s.push((turbo_screens::say(d["said"].as_str().unwrap_or(""), None), d["text"].as_str().map(str::to_owned)))),
            _ => deed(&d.to_string()),
        }
    }
    SCREEN.with_borrow(|c| if let Some(c) = c { c.request_repaint() });
}

/// A message from the script: something only a phone can do was asked for.
#[wasm_bindgen]
pub fn tell(text: &str) {
    SAID.with_borrow_mut(|s| s.push((turbo_screens::say(text, None), None)));
    SCREEN.with_borrow(|c| if let Some(c) = c { c.request_repaint() });
}

struct Pantry { painter: Painter }
impl Page for Pantry {
    fn palette(&self) -> &Palette { &self.painter.k.p }
    fn draw(&mut self, ui: &mut egui::Ui) -> Glass {
        for (say, copy) in SAID.with_borrow_mut(std::mem::take) { if let Some(t) = copy { ui.ctx().copy_text(t); } self.painter.say(say); }
        let window = CORE.with_borrow(|c| c.window());
        // a timer runs: the core is told when it wants to be
        if let Some(t) = window.again { if now() >= t { ask("tick", "{}"); } ui.ctx().request_repaint_after(std::time::Duration::from_millis((t - now()).clamp(100.0, 60_000.0) as u64)); }
        let (glass, sent) = self.painter.draw(ui, &window);
        for s in sent { ask("act", &json!({ "act": s.act, "of": s.of, "value": s.value, "fields": s.fields }).to_string()); }
        glass
    }
}

/// `kept`: what a phone would have written down.
#[wasm_bindgen]
pub fn start(kept: &str) {
    ask("start", &json!({ "kept": serde_json::from_str::<Value>(kept).unwrap_or_default() }).to_string());
    turbo_egui::window::run("TurboPantry", |ctx| {
        SCREEN.set(Some(ctx.clone()));
        let words = Words { how: Vec::new(), ..Words::of("TurboPantry") };
        Pantry { painter: Painter::new(ctx, "purple", Kitchen { icon: icons::of, ..Kitchen::new(words) }) }
    });
}
