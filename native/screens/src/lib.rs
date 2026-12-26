//! A screen as data. The core says what is on it, in which order and in which words; a painter draws each kind of part once and sends back what the person did.
//! Nothing here knows an app or a platform. See README.md.
use serde::Serialize;
use serde_json::Value;
use strum::VariantNames;

fn is_false(b: &bool) -> bool { !*b }

/// Everything there is to see. `key` says which page this is: a new one slides in, the same one is only drawn again. `depth`: how far in it is, which gives the direction.
#[derive(Clone, Debug, Serialize)]
pub struct Window { pub key: String, pub depth: usize, pub tab: String, pub tabs: Vec<Tab>, pub screen: Screen, /** what runs on every page: floats over the dock */ pub running: Vec<Line>, #[serde(skip_serializing_if = "Option::is_none")] pub again: Option<f64> }
/// A place in the dock. `count`: nothing when there is none.
#[derive(Clone, Debug, Serialize)]
pub struct Tab { pub id: String, pub label: String, pub icon: Icon, #[serde(skip_serializing_if = "String::is_empty")] pub count: String }

/// The first screen, drawn by the kit (ConnectPage). `why`: one plain sentence; `fix` and `help`: the one button that helps; `detail`: for whoever is asked to help,
/// folded away. `code`: takes what was typed; `other`: for the few who have an address and a token.
#[derive(Clone, Debug, Serialize)]
pub struct Join { pub step: Step, pub app: String, pub line: String, pub how: Vec<String>, #[serde(skip_serializing_if = "String::is_empty")] pub found: String, #[serde(skip_serializing_if = "String::is_empty")] pub why: String, #[serde(skip_serializing_if = "String::is_empty")] pub fix: String, #[serde(skip_serializing_if = "Option::is_none")] pub help: Option<Act>, #[serde(skip_serializing_if = "String::is_empty")] pub detail: String, pub other: Vec<Part>, pub scan: Act, pub code: Act, pub copy: Act, pub back: Act, pub opened: Act }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, VariantNames)]
#[serde(rename_all = "camelCase")]
#[strum(serialize_all = "camelCase")]
pub enum Step { #[default] Welcome, Working, Done, Failed }

#[derive(Clone, Debug, Default, Serialize)]
pub struct Screen {
    pub title: String,
    /// Instead of everything else.
    #[serde(skip_serializing_if = "Option::is_none")] pub join: Option<Join>,
    /// The way back, on a page that was opened from another.
    #[serde(skip_serializing_if = "Option::is_none")] pub back: Option<Act>,
    /// Over the whole screen, without the dock, and the screen stays on.
    #[serde(skip_serializing_if = "is_false")] pub full: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub find: Option<Find>,
    /// Beside the title, at the end of its line.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub by_title: Vec<Key>,
    /// Keys at the end of the bar.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub tools: Vec<Key>,
    /// Places within the page; using one sends `go` with its id.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub parts_of: Vec<Choice>,
    #[serde(skip_serializing_if = "String::is_empty")] pub at: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub go: Option<Act>,
    pub sections: Vec<Section>,
    /// What to do with this page: always in sight, in reach of a thumb.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub foot: Vec<Button>,
    #[serde(skip_serializing_if = "Option::is_none")] pub sheet: Option<Sheet>,
    /// The section to bring into sight when this changes.
    #[serde(skip_serializing_if = "String::is_empty")] pub look: String,
}
/// The box in the bar. The painter keeps what is being typed; `turn` goes up when the core has put something else in it.
#[derive(Clone, Debug, Serialize)]
pub struct Find { pub hint: String, pub clear: String, pub text: String, pub turn: u32, pub live: Act, pub enter: Act }
/// `bare`: no card round it; each part is a line of the page by itself. `lines`: one card for a list, and each part its own row. `grid`: tiles beside each other.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Section { pub id: String, pub title: String, pub set: Set, pub parts: Vec<Part> }
/// Slides up over the screen; `close` is sent when the person puts it away. A new `key` is a new sheet, with empty fields.
#[derive(Clone, Debug, Serialize)]
pub struct Sheet { pub key: String, pub title: String, pub parts: Vec<Part>, pub foot: Vec<Button>, pub close: Act }

/// What using a part does. The painter sends `{act, of, value, fields}`: `of` as it stands here, `value` what the part gives (a switch: true or false, a choice: the
/// id, a field or an amount: its text), `fields` the text of every field by id.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Act {
    pub act: String,
    #[serde(skip_serializing_if = "Value::is_null")] pub of: Value,
    /// Asked first; the action goes only after a yes.
    #[serde(skip_serializing_if = "Option::is_none")] pub ask: Option<Ask>,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Ask { pub title: String, #[serde(skip_serializing_if = "String::is_empty")] pub text: String, pub yes: String, #[serde(skip_serializing_if = "is_false")] pub bad: bool }

/// `lines`: how many lines high it starts; 1 is a single line. `kind`: which keyboard.
#[derive(Clone, Debug, Serialize)]
pub struct Input { pub id: String, pub label: String, pub text: String, pub lines: u32, pub kind: Typing }
/// `group`: a heading over it and what follows.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Choice { pub id: String, pub label: String, #[serde(skip_serializing_if = "String::is_empty")] pub group: String }
#[derive(Clone, Debug, Serialize)]
pub struct Button { pub label: String, pub tone: Tone, pub enabled: bool, #[serde(skip_serializing_if = "Option::is_none")] pub icon: Option<Icon>, #[serde(skip_serializing_if = "Option::is_none")] pub act: Option<Act> }
/// A button with only an icon. With a `menu` it opens that. `on`: the icon is filled in. `word`: written beside the icon.
#[derive(Clone, Debug, Serialize)]
pub struct Key { pub icon: Icon, pub label: String, #[serde(skip_serializing_if = "String::is_empty")] pub word: String, #[serde(skip_serializing_if = "is_false")] pub on: bool, pub enabled: bool, #[serde(skip_serializing_if = "is_false")] pub bad: bool, #[serde(skip_serializing_if = "Option::is_none")] pub act: Option<Act>, #[serde(skip_serializing_if = "Vec::is_empty")] pub menu: Vec<MenuItem> }
#[derive(Clone, Debug, Serialize)]
pub struct MenuItem { pub label: String, pub act: Act, #[serde(skip_serializing_if = "Option::is_none")] pub icon: Option<Icon>, #[serde(skip_serializing_if = "is_false")] pub on: bool, #[serde(skip_serializing_if = "is_false")] pub bad: bool, /** a line above it */ #[serde(skip_serializing_if = "is_false")] pub group: bool }
/// A number to change: less, more, or typed (`set` with the text). A side with no action is at its end.
#[derive(Clone, Debug, Serialize)]
pub struct Amount { pub text: String, pub unit: String, /** for a screen reader */ pub of: String, #[serde(skip_serializing_if = "Option::is_none")] pub less: Option<Act>, #[serde(skip_serializing_if = "Option::is_none")] pub more: Option<Act>, #[serde(skip_serializing_if = "Option::is_none")] pub set: Option<Act> }

/// The one row of every list.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Line {
    /// The same thing keeps its id, so that it can be seen to move.
    pub id: String,
    /// In front of the title, stronger.
    #[serde(skip_serializing_if = "String::is_empty")] pub lead: String,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")] pub note: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub icon: Option<Icon>,
    /// At the end, in the colour of `mark`.
    #[serde(skip_serializing_if = "String::is_empty")] pub value: String,
    pub mark: Mark,
    #[serde(skip_serializing_if = "is_false")] pub dim: bool,
    /// Can be ticked, and whether it is.
    #[serde(skip_serializing_if = "Option::is_none")] pub ticked: Option<bool>,
    /// The mark is a guess: drawn as a ring instead of a full dot.
    #[serde(skip_serializing_if = "is_false")] pub guess: bool,
    /// May take more than one line.
    #[serde(skip_serializing_if = "is_false")] pub long: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub act: Option<Act>,
    #[serde(skip_serializing_if = "Option::is_none")] pub amount: Option<Amount>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub keys: Vec<Key>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub menu: Vec<MenuItem>,
}
/// A box of a map: its corner, its size, a colour (#rrggbb). `faint`: only there to close the room in.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Solid { pub x: f64, pub y: f64, pub z: f64, pub w: f64, pub d: f64, pub h: f64, pub colour: String, #[serde(skip_serializing_if = "String::is_empty")] pub tag: String, #[serde(skip_serializing_if = "String::is_empty")] pub label: String, #[serde(skip_serializing_if = "String::is_empty")] pub note: String, #[serde(skip_serializing_if = "is_false")] pub on: bool, #[serde(skip_serializing_if = "is_false")] pub faint: bool, #[serde(skip_serializing_if = "Option::is_none")] pub act: Option<Act> }
/// A piece of a step: `bold` is an ingredient, `act` a time that starts a timer.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Span { pub text: String, #[serde(skip_serializing_if = "is_false")] pub bold: bool, #[serde(skip_serializing_if = "Option::is_none")] pub act: Option<Act> }

macro_rules! names { ($($(#[$m:meta])* $n:ident { $first:ident $(, $v:ident)* $(,)? })*) => { $($(#[$m])* #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, VariantNames)] #[serde(rename_all = "camelCase")] #[strum(serialize_all = "camelCase")] pub enum $n { #[default] $first $(, $v)* })* } }
names! {
    /// `Strong` is the one thing to do here, `Bad` an error or something that cannot be undone, `Warn` something to know about.
    Tone { Plain, Quiet, Title, Big, Strong, Warn, Bad }
    /// How things stand: nothing to say, fine, running out, gone.
    Mark { None, Good, Warn, Bad, Accent }
    Set { Card, Bare, Lines, Grid }
    /// Chips: as many as you like can be on. Pill: one of a few, joined.
    Spread { Chips, Pill }
    Typing { Words, Title, Number, Address, Secret, Code }
    /// Lucide's names.
    Icon { BookOpen, Package, ShoppingCart, Settings, Plus, Trash2, PackageX, Undo2, Check, Pin, Pencil, SlidersHorizontal, Store, ListChecks, Clock, Users, ExternalLink, FolderPlus, Link2, ChefHat, Timer, Pause, Play, X, Ellipsis, PackagePlus, PackageMinus, Equal, ArrowUp, ArrowDown, Copy, ScanLine, Smartphone, Merge, Camera, Bell, Refrigerator, ClipboardList, Box, Map, RotateCw, ArrowUpDown, MapPin, House }
}

#[derive(Clone, Debug, Serialize, VariantNames)]
#[serde(tag = "part", rename_all = "camelCase")]
#[strum(serialize_all = "camelCase")]
pub enum Part {
    Text { text: String, tone: Tone },
    Switch { label: String, #[serde(skip_serializing_if = "String::is_empty")] note: String, on: bool, act: Act },
    Choices { options: Vec<Choice>, on: Vec<String>, act: Act, set: Spread },
    /// One of many: opens a menu.
    Pick { label: String, options: Vec<Choice>, on: String, act: Act },
    Number { label: String, #[serde(skip_serializing_if = "String::is_empty")] note: String, amount: Amount },
    Buttons { buttons: Vec<Button> },
    Field { field: Input },
    Line(Box<Line>),
    /// Something with a picture, beside others like it.
    Tile { id: String, title: String, note: String, picture: String, act: Act, #[serde(skip_serializing_if = "Vec::is_empty")] menu: Vec<MenuItem> },
    Picture { url: String },
    Step { number: usize, spans: Vec<Span>, #[serde(skip_serializing_if = "is_false")] done: bool, #[serde(skip_serializing_if = "is_false")] now: bool, #[serde(skip_serializing_if = "Option::is_none")] act: Option<Act> },
    /// Boxes on a floor, drawn in the order they are given; as large as fits. Tapping one sends its `act`. Seen from a corner, or, with a `path` (a line walked over
    /// the floor), from the front, where every name has room.
    Map { boxes: Vec<Solid>, path: Vec<(f64, f64)>, label: String },
    /// A square code for a camera.
    Code { text: String, label: String },
    Busy { text: String },
    /// There is nothing here, and why.
    Blank { icon: Icon, text: String },
    /// The kit's own panel of styles and colours; it sends `act` with `of` = style, palette or follow.
    Appearance { act: String, search: String, add: String, title: String, lines: Vec<(String, String)>, menu: Vec<String> },
}

// ---------- short ways to write them ----------
pub fn act(name: &str) -> Act { Act { act: name.into(), ..Act::default() } }
impl Act {
    pub fn of(mut self, v: impl Into<Value>) -> Act { self.of = v.into(); self }
    pub fn after(mut self, title: String, text: &str, yes: &str) -> Act { self.ask = Some(Ask { title, text: text.into(), yes: yes.into(), bad: true }); self }
}
pub fn button(label: impl Into<String>, a: Act) -> Button { Button { label: label.into(), tone: Tone::Plain, enabled: true, icon: None, act: Some(a) } }
impl Button {
    pub fn strong(mut self) -> Button { self.tone = Tone::Strong; self }
    pub fn bad(mut self) -> Button { self.tone = Tone::Bad; self }
    pub fn when(mut self, on: bool) -> Button { self.enabled = on; self }
    pub fn icon(mut self, i: Icon) -> Button { self.icon = Some(i); self }
    pub fn part(self) -> Part { Part::Buttons { buttons: vec![self] } }
}
pub fn key(icon: Icon, label: impl Into<String>, a: Act) -> Key { Key { icon, label: label.into(), word: String::new(), on: false, enabled: true, bad: false, act: Some(a), menu: vec![] } }
pub fn menu_key(icon: Icon, label: &str, menu: Vec<MenuItem>) -> Key { Key { icon, label: label.into(), word: String::new(), on: false, enabled: true, bad: false, act: None, menu } }
impl Key {
    pub fn word(mut self, w: &str) -> Key { self.word = w.into(); self }
    pub fn when(mut self, on: bool) -> Key { self.enabled = on; self }
    pub fn lit(mut self, on: bool) -> Key { self.on = on; self }
    pub fn bad(mut self) -> Key { self.bad = true; self }
}
pub fn item(icon: Icon, label: impl Into<String>, a: Act) -> MenuItem { MenuItem { label: label.into(), act: a, icon: Some(icon), on: false, bad: false, group: false } }
pub fn choice(label: impl Into<String>, on: bool, a: Act) -> MenuItem { MenuItem { label: label.into(), act: a, icon: None, on, bad: false, group: false } }
impl MenuItem {
    pub fn bad(mut self) -> MenuItem { self.bad = true; self }
    pub fn apart(mut self) -> MenuItem { self.group = true; self }
}
pub fn text(tone: Tone, t: impl Into<String>) -> Part { Part::Text { text: t.into(), tone } }
pub fn quiet(t: impl Into<String>) -> Part { text(Tone::Quiet, t) }
pub fn field(id: &str, label: &str, now: impl Into<String>, kind: Typing) -> Part { Part::Field { field: Input { id: id.into(), label: label.into(), text: now.into(), lines: 1, kind } } }
pub fn area(id: &str, label: &str, now: impl Into<String>, lines: u32) -> Part { Part::Field { field: Input { id: id.into(), label: label.into(), text: now.into(), lines, kind: Typing::Words } } }
pub fn pick(label: &str, options: Vec<Choice>, on: impl Into<String>, a: Act) -> Part { Part::Pick { label: label.into(), options, on: on.into(), act: a } }
pub fn options<'a>(all: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Choice> { all.into_iter().map(|(i, l)| Choice { id: i.into(), label: l.into(), group: String::new() }).collect() }
impl From<Line> for Part { fn from(l: Line) -> Part { Part::Line(Box::new(l)) } }
pub fn section(id: impl Into<String>, title: impl Into<String>, set: Set, parts: Vec<Part>) -> Section { Section { id: id.into(), title: title.into(), set, parts } }

/// A Kotlin enum of the names, for a painter whose `when` then has to know every one of them, or it does not compile.
pub fn kotlin(name: &str, names: &[&str]) -> String { let safe = |n: &&str| if matches!(*n, "package" | "open") { format!("`{n}`") } else { n.to_string() }; format!("enum class {name} {{ {} }}\n", names.iter().map(safe).collect::<Vec<_>>().join(", ")) }
