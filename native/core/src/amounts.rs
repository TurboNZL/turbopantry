//! Amounts: reading a line of a recipe, writing an amount the way a cook does, and turning one unit into another. From packages/shared/src/{ingredient,units}.ts.
use crate::text::{group, is_space, round, round_to, rx, squash, trim};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// One line of a recipe. `raw` is always what the source wrote, so nothing is lost when reading it went wrong.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ingredient {
    pub raw: String,
    pub quantity: Option<f64>,
    /// The upper end of a range ("2-3 tbsp").
    pub quantity_max: Option<f64>,
    pub unit: Option<String>,
    pub name: String,
    pub note: Option<String>,
    pub section: Option<String>,
    /// The pantry item this line is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<i64>,
}

const FRACTIONS: &[(char, f64)] = &[('¼', 0.25), ('½', 0.5), ('¾', 0.75), ('⅓', 1.0 / 3.0), ('⅔', 2.0 / 3.0), ('⅕', 0.2), ('⅖', 0.4), ('⅗', 0.6), ('⅘', 0.8), ('⅙', 1.0 / 6.0), ('⅚', 5.0 / 6.0), ('⅛', 0.125), ('⅜', 0.375), ('⅝', 0.625), ('⅞', 0.875)];
fn fraction(c: char) -> Option<f64> { FRACTIONS.iter().find(|f| f.0 == c).map(|f| f.1) }

fn alias(w: &str) -> Option<&'static str> {
    Some(match w {
        "cup" | "c" => "cup", "tablespoon" | "tbsp" | "tbs" | "tbl" | "tb" => "tbsp", "teaspoon" | "tsp" => "tsp", "ounce" | "oz" => "oz", "pound" | "lb" => "lb",
        "gram" | "g" | "gm" => "g", "kilogram" | "kg" => "kg", "milligram" | "mg" => "mg", "milliliter" | "millilitre" | "ml" => "ml", "liter" | "litre" | "l" => "l",
        "pint" | "pt" => "pint", "quart" | "qt" => "quart", "gallon" | "gal" => "gallon", "fl" => "fl oz", "can" | "tin" => "can", "jar" => "jar", "package" | "pkg" => "package",
        "packet" | "pkt" | "pack" | "pk" => "packet", "bag" => "bag", "box" => "box", "bottle" => "bottle", "clove" => "clove", "slice" => "slice", "piece" => "piece", "pinch" => "pinch",
        "dash" => "dash", "sprig" => "sprig", "bunch" => "bunch", "stick" => "stick", "head" => "head", "stalk" => "stalk", "handful" => "handful", "knob" => "knob", "sheet" => "sheet",
        "fillet" => "fillet", "rasher" => "rasher",
        _ => return None,
    })
}
/// "Tablespoons" is "tbsp"; None when it is no unit.
pub fn canonical_unit(word: &str) -> Option<&'static str> {
    let w = word.to_lowercase(); let w = w.strip_suffix('.').unwrap_or(&w);
    alias(w).or_else(|| w.strip_suffix("es").and_then(alias)).or_else(|| w.strip_suffix('s').and_then(alias))
}

/// "1 1/2", "½", "1½", "2.5", "1/4"; None when it is not an amount.
pub fn parse_quantity(text: &str) -> Option<f64> {
    let mut apart = String::new(); let mut last = ' ';
    for c in trim(text).chars() { if fraction(c).is_some() && last.is_ascii_digit() { apart.push(' '); } apart.push(c); last = c; }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mut total = None;
    for part in apart.split(is_space).filter(|p| !p.is_empty()) {
        let mut cs = part.chars();
        let n = if let (Some(f), None) = (cs.next().and_then(fraction), cs.next()) { f }
            else if let Some((a, b)) = part.split_once('/') { if !digits(a) || !digits(b) { return None; } let d: f64 = b.parse().ok()?; if d == 0.0 { return None; } a.parse::<f64>().ok()? / d }
            else { let p = part.replacen(',', ".", 1); let (a, b) = p.split_once('.').unwrap_or((&p, "0")); if !digits(a) || !digits(b) { return None; } p.parse().ok()? };
        total = Some(total.unwrap_or(0.0) + n);
    }
    total
}

const QTY: &str = r"(?:\d+\s+\d+/\d+|\d+\s*[¼½¾⅓⅔⅕⅖⅗⅘⅙⅚⅛⅜⅝⅞]|\d+/\d+|\d+(?:[.,]\d+)?|[¼½¾⅓⅔⅕⅖⅗⅘⅙⅚⅛⅜⅝⅞])";
static LEADING: LazyLock<regex_lite::Regex> = LazyLock::new(|| crate::text::re(&format!(r"^\s*({QTY})(?:\s*(?:-|–|—|to)\s*({QTY}))?\s*")));

/// The ways people write a leading amount, in the one form the rest reads: "1⁄2", "1 / 2", ".5", "1/2-cup", "half a cup", "one cup", "a quarter cup".
pub fn normalise_quantity_text(text: &str) -> String {
    let t = text.replace(['\u{2044}', '\u{2215}'], "/");
    let t = rx!(r"^(\s*\d+)\s*/\s*(\d+)").replace(&t, "$1/$2").into_owned();
    let t = rx!(r"^\s*\.(\d)").replace(&t, "0.$1").into_owned();
    let t = rx!(r"^(\s*(?:\d+\s+\d+/\d+|\d+/\d+|\d+(?:[.,]\d+)?))-([A-Za-z])").replace(&t, "$1 $2").into_owned();
    if let Some(c) = rx!(r"^\s*(?:(?:a|one)\s+half|half(?:\s+an?)?)\s+(\S)").captures(&t) { return format!("0.5 {}", &t[c.get(1).unwrap().start()..]); }
    if let Some(c) = rx!(r"^\s*(?:a|one)\s+(quarter|third)\s+(?:of\s+an?\s+|of\s+|an?\s+)?").captures(&t) { return format!("{} {}", if c[1].eq_ignore_ascii_case("third") { "1/3" } else { "1/4" }, &t[c.get(0).unwrap().end()..]); }
    if let Some(c) = rx!(r"^\s*(an?|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|dozen)\s+(\S)").captures(&t) {
        let rest = &t[c.get(2).unwrap().start()..];
        // "a pinch of salt" stays words, but "one cup milk" and "two eggs" are amounts
        let n = match c[1].to_ascii_lowercase().as_str() { "one" => "1", "two" => "2", "three" => "3", "four" => "4", "five" => "5", "six" => "6", "seven" => "7", "eight" => "8", "nine" => "9", "ten" => "10", "eleven" => "11", "twelve" | "dozen" => "12", _ => "" };
        if !n.is_empty() && !rx!(r"^of\b").is_match(rest) { return format!("{n} {rest}"); }
    }
    t
}

const ADJECTIVES: &[&str] = &["large", "small", "medium", "big", "fresh", "ripe", "frozen", "dried", "dry", "raw", "cooked", "whole", "lean", "thick", "thin", "hot", "cold", "warm", "soft", "firm", "organic", "free-range", "extra", "good", "quality", "plain", "light", "heavy", "mild", "sweet"];
/// A piece that only describes ("boneless", "finely chopped"), so it cannot be the ingredient itself.
fn describes_only(seg: &str) -> bool {
    let low = seg.to_lowercase(); let words: Vec<&str> = low.split(|c| is_space(c) || c == '-').filter(|w| !w.is_empty()).collect();
    !words.is_empty() && words.len() <= 3 && words.iter().all(|w| { let n = w.chars().count(); ADJECTIVES.contains(w) || (n >= 7 && w.ends_with("less")) || (n >= 4 && w.ends_with("ly")) || (n >= 6 && w.ends_with("ed")) })
}

/// "18.2g/1 tbs olive oil" and "40g (1/2 cup) cheese" are read by their kitchen measure, "3 x 350g potato mash" as three of them; the rest becomes the note.
fn kitchen_measure_first(text: &str) -> String {
    const KITCHEN: &str = "(?:cups?|tbsps?|tbs|tablespoons?|tsps?|teaspoons?)"; const METRIC: &str = "(?:kg|g|mg|ml|l|litres?|liters?)";
    let tight = |s: &str| s.split(is_space).collect::<String>();
    if let Some(c) = rx!(format!(r"^\s*({QTY}\s*{METRIC})\s*(?:/|\()\s*({QTY}\s*{KITCHEN})\b\.?\s*\)?\s*(?:of\s+)?(.*)$")).captures(text) { if !c[3].is_empty() { return format!("{} {} ({})", &c[2], &c[3], tight(&c[1])); } }
    if let Some(c) = rx!(format!(r"^\s*({QTY})\s*[x×]\s*({QTY}\s*{METRIC})\b\.?\s*(?:of\s+)?(.*)$")).captures(text) { if !c[3].is_empty() { return format!("{} {} ({} each)", &c[1], &c[3], tight(&c[2])); } }
    text.to_string()
}

/// The unit a text starts with, and how long it is written.
fn leading_unit(rest: &str) -> Option<(&'static str, usize)> {
    let w = rx!(r"^([A-Za-z.]+)\b\.?\s*").captures(rest)?; let word = &w[1]; let unit = canonical_unit(word);
    if unit == Some("fl oz") || (word.eq_ignore_ascii_case("fl") && rx!(r"^fl\.?\s*oz").is_match(rest)) { if let Some(f) = rx!(r"^fl\.?\s*(oz|ounces?)\b\.?\s*").find(rest) { return Some(("fl oz", f.end())); } }
    unit.map(|u| (u, w.get(0).unwrap().end()))
}

/// Splits a line into amount, unit, name and note. Without an amount the whole line is the name.
pub fn parse_ingredient(line: &str, section: Option<&str>) -> Ingredient {
    let raw = squash(line);
    let mut out = Ingredient { raw: raw.clone(), section: section.map(Into::into), ..Default::default() };
    let mut rest = kitchen_measure_first(&normalise_quantity_text(&raw));
    if let Some(m) = LEADING.captures(&rest) {
        out.quantity = parse_quantity(&m[1]); out.quantity_max = group(&m, 2).and_then(parse_quantity);
        if out.quantity.is_some() { let n = m.get(0).unwrap().end(); rest.drain(..n); }
    }
    // a container word with no number means one of them: "Packet of rice"
    if out.quantity.is_none() {
        let hit = rx!(r"^(pkt|pk|packet|pack|bag|bottle|jar|can|tin|box|bunch|head)\b\.?\s+(?:of\s+)?(\S)").captures(&rest).map(|b| (canonical_unit(&b[1]), b.get(2).unwrap().start()));
        if let Some((u, n)) = hit { out.quantity = Some(1.0); out.unit = u.map(Into::into); rest.drain(..n); }
    }
    let mut notes: Vec<String> = vec![];
    if out.quantity.is_some() {
        // a size in brackets right after the amount: "1 (14 oz) can tomatoes"
        let size = rx!(r"^\(([^)]*)\)\s*").captures(&rest).map(|s| (trim(&s[1]).to_string(), s.get(0).unwrap().end()));
        if let Some((s, n)) = size { notes.push(s); rest.drain(..n); }
        if let Some((u, n)) = leading_unit(&rest) { out.unit = Some(u.into()); rest.drain(..n); }
        rest = rx!(r"^of\s+").replace(&rest, "").into_owned();
        if out.unit.is_none() { rest = rx!(r"^[x×]\s+").replace(&rest, "").into_owned(); }
    }
    let parens: Vec<String> = rx!(r"\(([^)]*)\)").captures_iter(&rest).map(|c| trim(&c[1]).to_string()).filter(|s| !s.is_empty()).collect();
    if !parens.is_empty() { notes.extend(parens); rest = rx!(r"\s*\([^)]*\)").replace_all(&rest, "").into_owned(); }
    // "boneless, skinless, chicken breast": what only describes is a note, and the name is what follows
    let mut lead: Vec<String> = vec![];
    while let Some(c) = rest.find(',').filter(|c| *c > 0) {
        let (seg, after) = (trim(&rest[..c]).to_string(), trim(&rest[c + 1..]).to_string());
        if after.is_empty() || !describes_only(&seg) { break; }
        lead.push(seg); rest = after;
    }
    if !lead.is_empty() {
        loop {
            let n = rest.split(' ').count(); if !(n > 2 || (n == 2 && !rest.contains(','))) { break; }
            let (w, after) = rest.split_once(' ').unwrap();
            if !describes_only(w) || after.trim_start_matches(is_space).starts_with(',') { break; }
            lead.push(w.into()); rest = after.to_string();
        }
        notes.push(lead.join(", "));
    }
    if let Some(c) = rest.find(',').filter(|c| *c > 0) { notes.push(trim(&rest[c + 1..]).into()); rest.truncate(c); }
    let choice = rx!(r"\s+of (?:your|their) choice\b").find(&rest).or_else(|| rx!(r"\s+of choice\b").find(&rest)).map(|m| m.range()); // "pasta of your choice" is pasta
    if let Some(r) = choice { notes.push(trim(&rest[r.clone()]).into()); rest.replace_range(r, ""); }
    let name = squash(&rest); out.name = if name.is_empty() { raw } else { name };
    notes.retain(|n| !n.is_empty()); out.note = if notes.is_empty() { None } else { Some(notes.join("; ")) };
    out
}

/// A written line as the form's two boxes: how much, and of what. A line whose amount is in words stays whole.
pub fn split_amount(raw: &str) -> (String, String) {
    let text = squash(raw);
    let Some(m) = LEADING.captures(&text).filter(|m| normalise_quantity_text(&text) == text && parse_quantity(&m[1]).is_some()) else { return (String::new(), text) };
    let mut rest = &text[m.get(0).unwrap().end()..];
    if let Some(s) = rx!(r"^\([^)]*\)\s*").find(rest) { rest = &rest[s.end()..]; }
    if let Some((u, n)) = leading_unit(rest) { if u != "fl oz" || canonical_unit("fl").is_some() { rest = &rest[n..]; } }
    (trim(&text[..text.len() - rest.len()]).into(), rx!(r"^of\s+").replace(rest, "").into_owned())
}

/// The name of a group ("For the sauce:"), when the line is one.
pub fn section_heading(line: &str) -> Option<String> {
    let c = rx!(r"^(.{1,60}?):\s*$").captures(trim(line))?; if c[1].bytes().any(|b| b.is_ascii_digit()) { return None; }
    let s = rx!(r"^for (the )?").replace(&c[1], "").into_owned(); let s = trim(&s); (!s.is_empty()).then(|| s.into())
}
/// "Seasonings (1 tsp each): paprika, salt" is "1 tsp paprika" and "1 tsp salt".
fn expand_each_line(line: &str) -> Vec<String> {
    if let Some(m) = rx!(format!(r"^[^:]*?\(?\s*({QTY}\s*[A-Za-z.]*)\s+each\s*\)?\s*(?:of\s+)?[:：-]\s*(.+)$")).captures(trim(line)) {
        let parts: Vec<&str> = rx!(r"\s*(?:,|;|\band\b|&)\s*").split(&m[2]).map(|p| trim(p).trim_end_matches('.')).filter(|p| !p.is_empty()).collect();
        if parts.len() > 1 { return parts.iter().map(|p| format!("{} {p}", trim(&m[1]))).collect(); }
    }
    vec![line.into()]
}
/// One ingredient a line. A line ending in ":" or starting with "#" starts a group.
pub fn parse_ingredient_block(text: &str) -> Vec<Ingredient> {
    let (mut out, mut section): (Vec<Ingredient>, Option<String>) = (vec![], None);
    for line in text.split('\n') {
        let t = trim(line);
        if t.is_empty() { continue; }
        if t.starts_with('#') { let s = t.trim_start_matches('#').trim_start_matches(is_space); let s = trim(s.strip_suffix(':').unwrap_or(s)); section = (!s.is_empty()).then(|| s.into()); continue; }
        if let Some(h) = section_heading(t) { section = Some(h); continue; }
        out.extend(expand_each_line(t).iter().map(|l| parse_ingredient(l, section.as_deref())));
    }
    out
}
pub fn ingredients_to_block(items: &[Ingredient]) -> String {
    let (mut lines, mut section) = (vec![], &None);
    for i in items { if i.section != *section { section = &i.section; if let Some(s) = section { lines.push(format!("# {s}")); } } lines.push(i.raw.clone()); }
    lines.join("\n")
}

/// 1.5 is "1½", 0.333 is "⅓", 2.37 is "2.4".
pub fn format_quantity(n: f64) -> String {
    if !n.is_finite() { return String::new(); }
    const NICE: &[(f64, &str)] = &[(0.125, "⅛"), (0.25, "¼"), (1.0 / 3.0, "⅓"), (0.375, "⅜"), (0.5, "½"), (0.625, "⅝"), (2.0 / 3.0, "⅔"), (0.75, "¾"), (0.875, "⅞")];
    let whole = (n + 1e-9).floor(); let frac = n - whole;
    if frac < 0.02 { return whole.to_string(); }
    if frac > 0.98 { return (whole + 1.0).to_string(); }
    match NICE.iter().find(|(v, _)| (frac - v).abs() < 0.02) { Some((_, s)) if whole != 0.0 => format!("{whole}{s}"), Some((_, s)) => (*s).into(), None => round_to(n, 10.0).to_string() }
}
fn plural(unit: &str) -> Option<&'static str> {
    Some(match unit {
        "cup" => "cups", "clove" => "cloves", "can" => "cans", "jar" => "jars", "package" => "packages", "packet" => "packets", "bag" => "bags", "box" => "boxes", "bottle" => "bottles", "slice" => "slices", "piece" => "pieces", "sprig" => "sprigs",
        "bunch" => "bunches", "stick" => "sticks", "head" => "heads", "stalk" => "stalks", "handful" => "handfuls", "pinch" => "pinches", "dash" => "dashes", "pint" => "pints", "quart" => "quarts", "gallon" => "gallons", "sheet" => "sheets",
        "fillet" => "fillets", "rasher" => "rashers", "knob" => "knobs",
        _ => return None,
    })
}
/// "cloves" when there is more than one; "tsp", "g" and "oz" never change. Empty without a unit.
pub fn unit_label(unit: Option<&str>, quantity: Option<f64>) -> String {
    let u = unit.unwrap_or(""); let many = quantity.is_some_and(|q| q > 1.0);
    match u { "l" => if many { "litres" } else { "litre" }, _ if many => plural(u).unwrap_or(u), _ => u }.into()
}
fn words(a: &str, b: &str) -> String { if a.is_empty() || b.is_empty() { format!("{a}{b}") } else { format!("{a} {b}") } }
/// "2 kg", "6", "1½ cups".
pub fn format_stock(qty: f64, unit: Option<&str>) -> String { words(&format_quantity(qty), &unit_label(unit, Some(qty))) }
/// The same, with a quarter of a kilo as "250 g" and 1500 g as "1½ kg".
pub fn pretty_stock(qty: f64, unit: Option<&str>) -> String {
    match unit {
        Some("kg") if qty > 0.0 && qty < 1.0 => format_stock(round(qty * 1000.0), Some("g")),
        Some("l") if qty > 0.0 && qty < 1.0 => format_stock(round(qty * 1000.0), Some("ml")),
        Some("g") if qty >= 1000.0 => format_stock(round(qty) / 1000.0, Some("kg")),
        Some("ml") if qty >= 1000.0 => format_stock(round(qty) / 1000.0, Some("l")),
        _ => format_stock(qty, unit),
    }
}

/// Lines that start like an amount nobody could read: they stay as they are when the servings change, and the person is told.
pub fn unscalable_lines(items: &[Ingredient]) -> Vec<String> {
    let start = rx!(r"^\s*(?:\d|[¼½¾⅓⅔⅛]|(?:an?|one|two|three|four|five|six|half)\s+(?:cups?|tbsps?|tsps?|tablespoons?|teaspoons?|oz|lbs?|g|kg|ml|l)\b)");
    items.iter().filter(|i| i.quantity.is_none() && start.is_match(&i.raw)).map(|i| i.raw.clone()).collect()
}

// ---------- units ----------
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Dimension { Mass, Volume, Count }
fn grams(u: &str) -> Option<f64> { Some(match u { "mg" => 0.001, "g" => 1.0, "kg" => 1000.0, "oz" => 28.3495, "lb" => 453.592, _ => return None }) }
/// The metric cup (250 ml) and the 15 ml tablespoon of New Zealand, not the American ones.
fn millilitres(u: &str) -> Option<f64> { Some(match u { "ml" => 1.0, "l" => 1000.0, "tsp" => 5.0, "tbsp" => 15.0, "cup" => 250.0, "fl oz" => 29.5735, "pint" => 473.176, "quart" => 946.353, "gallon" => 3785.41, _ => return None }) }
pub fn dimension_of(unit: Option<&str>) -> Dimension { match unit { Some(u) if grams(u).is_some() => Dimension::Mass, Some(u) if millilitres(u).is_some() => Dimension::Volume, _ => Dimension::Count } }

/// What a cup of it weighs: only foods whose figure agrees across sources, or the item's own.
pub fn grams_per_cup(name: &str, own: Option<f64>) -> Option<f64> {
    if let Some(g) = own.filter(|g| *g > 0.0) { return Some(g); }
    let low = name.to_lowercase(); let w: Vec<&str> = low.split(|c: char| !c.is_ascii_lowercase()).collect(); let has = |x: &str| w.contains(&x);
    if has("flour") { Some(125.0) } else if has("sugar") { Some(220.0) } else if has("butter") { Some(250.0) } else if has("oats") { Some(90.0) } else { None }
}
/// Exact inside one kind. Weight and volume only when the weight of a cup is known. Otherwise None: cannot tell.
pub fn convert(qty: f64, from: Option<&str>, to: Option<&str>, cup: Option<f64>) -> Option<f64> {
    if from == to { return Some(qty); }
    let (f, t) = (from?, to?); let per_ml = cup.filter(|g| *g != 0.0).map(|g| g / 250.0);
    match (grams(f), millilitres(f), grams(t), millilitres(t)) {
        (Some(a), _, Some(b), _) | (_, Some(a), _, Some(b)) => Some(qty * a / b),
        (_, Some(a), Some(b), _) => Some(qty * a * per_ml? / b),
        (Some(a), _, _, Some(b)) => Some(qty * a / per_ml? / b),
        _ => None,
    }
}
/// As a kitchen scale is read: whole numbers under 20, steps of 5 under 200, then of 25.
pub fn round_nice(n: f64) -> f64 { if n < 20.0 { round(n) } else if n < 200.0 { round(n / 5.0) * 5.0 } else { round(n / 25.0) * 25.0 } }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UnitMode { #[default] Original, MetricCups, MetricGrams }
impl UnitMode {
    pub const ALL: [(UnitMode, &'static str, &'static str); 3] = [(UnitMode::Original, "original", "As written"), (UnitMode::MetricCups, "metric-cups", "Metric + cups"), (UnitMode::MetricGrams, "metric-grams", "Metric + grams")];
}
/// The amount of a line for so many times the recipe: as written, with ounces and pounds in metric, or with cups of flour, sugar, butter and oats in grams too.
/// The second answer says whether it was converted.
pub fn display_amount(i: &Ingredient, factor: f64, mode: UnitMode, cup: Option<f64>) -> (String, bool) {
    let Some(q) = i.quantity else { return (String::new(), false) };
    let (lo, hi, unit) = (q * factor, i.quantity_max.map(|m| m * factor), i.unit.as_deref());
    let range = |a: String, b: Option<String>| b.map(|b| format!("{a}–{b}")).unwrap_or(a);
    let as_written = || (words(&range(format_quantity(lo), hi.map(format_quantity)), &unit_label(unit, Some(hi.unwrap_or(lo)))), false);
    let Some(u) = unit.filter(|_| mode != UnitMode::Original) else { return as_written() };
    let weigh = if mode == UnitMode::MetricGrams && u == "cup" && lo >= 0.25 { grams_per_cup(&i.name, cup) } else { None };
    let mass = weigh.is_some() || matches!(u, "oz" | "lb");
    if !mass && !matches!(u, "fl oz" | "pint" | "quart" | "gallon") { return as_written(); }
    let to = |n: f64| {
        let v = match weigh { Some(g) => n * g, None => convert(n, unit, Some(if mass { "g" } else { "ml" }), None).unwrap_or(n) };
        if v >= 1000.0 { (round_to(v / 1000.0, 100.0).to_string(), if mass { "kg" } else { "l" }) } else { (round_nice(v).to_string(), if mass { "g" } else { "ml" }) }
    };
    let (a, au) = to(lo);
    (match hi.map(to) { None => format!("{a} {au}"), Some((b, bu)) if au == bu => format!("{a}–{b} {bu}"), Some((b, bu)) => format!("{a} {au}–{b} {bu}") }, true)
}
